//! « Ouvrir comme un lecteur » : refus actionnables sans pilote (toujours
//! exécutés), puis montage réel par l'IPC simulé (ignorés par défaut : exigent
//! fuse3 ou WinFsp, comme les tests de montage de `vault-mount`).

mod common;

use std::fs;
use std::path::Path;

use common::{invoke, main_window, noise, packed, s};
use serde_json::json;
use tauri::Manager;
use vault_desktop_lib::mount::{MountRequest, Mounts};

/// Ferme les lecteurs de la fenêtre de test même si une assertion échoue :
/// sans cela, un montage FUSE survivrait au test.
struct CloseOnDrop<'a>(&'a tauri::WebviewWindow<tauri::test::MockRuntime>);

impl Drop for CloseOnDrop<'_> {
    fn drop(&mut self) {
        let _ = self.0.state::<Mounts>().unmount_all();
    }
}

/// Même garantie pour un `Mounts` utilisé directement (tests Linux seulement).
#[cfg(target_os = "linux")]
struct Closing(Mounts);

#[cfg(target_os = "linux")]
impl Drop for Closing {
    fn drop(&mut self) {
        let _ = self.0.unmount_all();
    }
}

fn req(path: &Path, mountpoint: Option<&Path>) -> MountRequest {
    MountRequest {
        path: s(path),
        mountpoint: mountpoint.map(s),
    }
}

#[test]
fn missing_archive_is_refused_before_anything_else() {
    let dir = tempfile::tempdir().unwrap();
    let mounts = Mounts::default();
    let e = mounts
        .mount(&req(&dir.path().join("absente.vault"), None), dir.path())
        .unwrap_err();
    assert!(e.starts_with("archive introuvable"), "{e}");
    assert!(mounts.list().is_empty());
}

#[test]
fn unreadable_archive_is_refused_with_advice() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("faux.vault");
    fs::write(&bad, b"pas une archive").unwrap();
    let e = Mounts::default()
        .mount(&req(&bad, None), dir.path())
        .unwrap_err();
    assert!(e.contains("n'est pas lisible comme archive"), "{e}");
    assert!(e.contains("contrôlez-la"), "{e}");
}

#[test]
fn unmounting_an_archive_that_is_not_open_says_so() {
    let e = Mounts::default().unmount("/nulle/part.vault").unwrap_err();
    assert!(e.contains("n'est pas ouverte comme lecteur"), "{e}");
}

#[test]
fn non_empty_mountpoint_or_missing_driver_is_refused_without_side_effect() {
    let (dir, archive) = packed(false);
    let target = dir.path().join("occupé");
    fs::create_dir(&target).unwrap();
    fs::write(target.join("déjà là.txt"), b"x").unwrap();
    let before = fs::read(&archive).unwrap();
    let e = Mounts::default()
        .mount(&req(&archive, Some(&target)), dir.path())
        .unwrap_err();
    // Avec pilote : refus du dossier non vide ; sans pilote : conseil d'installation.
    match vault_mount::probe() {
        Ok(_) => assert!(e.contains("n'est pas vide"), "{e}"),
        Err(_) => assert!(e.contains("Extraire"), "{e}"),
    }
    assert_eq!(fs::read(&archive).unwrap(), before);
    assert_eq!(fs::read_dir(&target).unwrap().count(), 1);
}

#[test]
fn commands_are_reachable_through_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let window = main_window(dir.path());
    assert_eq!(
        invoke(&window, "mounts_list", json!({})).unwrap(),
        json!([])
    );
    let e = invoke(
        &window,
        "archive_unmount",
        json!({ "path": s(&dir.path().join("x.vault")) }),
    )
    .unwrap_err();
    assert!(e.as_str().unwrap().contains("rien à fermer"), "{e}");
    let e = invoke(
        &window,
        "archive_mount",
        json!({ "request": { "path": s(&dir.path().join("x.vault")) } }),
    )
    .unwrap_err();
    assert!(
        e.as_str().unwrap().starts_with("archive introuvable"),
        "{e}"
    );
}

#[test]
#[ignore = "requiert le pilote de montage (fuse3 ou WinFsp)"]
fn mount_reads_through_the_kernel_then_unmounts_through_ipc() {
    vault_mount::probe().expect("pilote de montage requis pour ce test");
    let (dir, archive) = packed(true);
    let window = main_window(dir.path());
    let _close = CloseOnDrop(&window);
    let target = dir.path().join("lecteur");
    fs::create_dir(&target).unwrap();

    let info = invoke(
        &window,
        "archive_mount",
        json!({ "request": { "path": s(&archive), "mountpoint": s(&target) } }),
    )
    .expect("ouverture comme lecteur");
    assert_eq!(info["read_only"], true);
    assert_eq!(info["files"], 2);
    assert_eq!(info["mountpoint"], s(&target));

    // Lecture par le noyau : contenu identique à la source.
    assert_eq!(
        fs::read(target.join("lisez-moi.txt")).unwrap(),
        b"bonjour tholosvault\n"
    );
    assert_eq!(fs::read(target.join("photos/gros.bin")).unwrap(), noise());
    // Lecture seule.
    assert!(fs::write(target.join("nouveau.txt"), b"x").is_err());

    // Une seconde ouverture de la même archive est refusée.
    let e = invoke(
        &window,
        "archive_mount",
        json!({ "request": { "path": s(&archive) } }),
    )
    .unwrap_err();
    assert!(e.as_str().unwrap().contains("déjà ouverte"), "{e}");

    let listed = invoke(&window, "mounts_list", json!({})).unwrap();
    assert_eq!(listed.as_array().unwrap().len(), 1);

    let out =
        invoke(&window, "archive_unmount", json!({ "path": s(&archive) })).expect("fermeture");
    assert_eq!(out["removed_mountpoint"], false);
    assert!(out["message"].as_str().unwrap().contains("fermé"));
    assert_eq!(
        invoke(&window, "mounts_list", json!({})).unwrap(),
        json!([])
    );
    assert_eq!(fs::read_dir(&target).unwrap().count(), 0);

    // Historique : ouverture puis fermeture, la plus récente d'abord ; le
    // refus de la seconde ouverture n'y figure pas.
    let history = invoke(&window, "history_list", json!({})).unwrap();
    let kinds: Vec<&str> = history
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["closed", "opened"]);
    assert_eq!(history[1]["name"], "photos.vault");
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requiert fuse3"]
fn default_mountpoint_is_created_then_removed() {
    vault_mount::probe().expect("pilote FUSE requis pour ce test");
    let (dir, archive) = packed(false);
    let root = dir.path().join("cache").join("lecteurs");
    let mounts = Closing(Mounts::default());
    let mounts = &mounts.0;
    let info = mounts.mount(&req(&archive, None), &root).unwrap();
    assert_eq!(Path::new(&info.mountpoint), root.join("photos"));
    assert!(root.join("photos/lisez-moi.txt").is_file());
    let out = mounts.unmount(&s(&archive)).unwrap();
    assert!(out.removed_mountpoint);
    assert!(!root.join("photos").exists());
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requiert fuse3"]
fn busy_drive_stays_listed_and_can_be_closed_later() {
    vault_mount::probe().expect("pilote FUSE requis pour ce test");
    let (dir, archive) = packed(false);
    let target = dir.path().join("lecteur");
    fs::create_dir(&target).unwrap();
    let mounts = Mounts::default();
    mounts
        .mount(&req(&archive, Some(&target)), dir.path())
        .unwrap();

    // Un fichier ouvert dans le lecteur empêche le démontage.
    let held = fs::File::open(target.join("lisez-moi.txt")).unwrap();
    let e = mounts.unmount(&s(&archive)).unwrap_err();
    assert!(e.starts_with("Impossible de fermer le lecteur"), "{e}");
    assert!(e.contains("Fermez les fenêtres et programmes"), "{e}");
    assert_eq!(mounts.list().len(), 1, "le lecteur reste suivi");

    drop(held);
    let out = mounts.unmount(&s(&archive)).unwrap();
    assert!(out.message.contains("fermé"));
    assert!(mounts.list().is_empty());
    assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requiert fuse3"]
fn unmount_all_closes_every_drive() {
    vault_mount::probe().expect("pilote FUSE requis pour ce test");
    let (dir, a) = packed(false);
    let b = dir.path().join("copie.vault");
    fs::copy(&a, &b).unwrap();
    let root = dir.path().join("lecteurs");
    let mounts = Closing(Mounts::default());
    let mounts = &mounts.0;
    let ma = mounts.mount(&req(&a, None), &root).unwrap();
    let mb = mounts.mount(&req(&b, None), &root).unwrap();
    assert_ne!(ma.mountpoint, mb.mountpoint);
    assert_eq!(mounts.list().len(), 2);
    assert!(mounts.unmount_all().is_empty());
    assert!(mounts.list().is_empty());
    assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
}
