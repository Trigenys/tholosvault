//! « Afficher dans l'Explorateur » : refus actionnable pour une archive non
//! ouverte (toujours exécuté), puis emplacement d'un lecteur réel (ignoré par
//! défaut : exige fuse3, comme les tests de montage).

mod common;

use common::{invoke, main_window, packed, s};
use serde_json::json;
use vault_desktop_lib::mount::Mounts;
use vault_desktop_lib::reveal::{drive_location, explorer_target};

#[test]
fn a_drive_letter_opens_at_its_root() {
    assert_eq!(explorer_target("T:"), "T:\\");
    assert_eq!(explorer_target("z:"), "z:\\");
    assert_eq!(
        explorer_target("/home/a/lecteurs/photos"),
        "/home/a/lecteurs/photos"
    );
    assert_eq!(
        explorer_target("C:\\lecteurs\\photos"),
        "C:\\lecteurs\\photos"
    );
}

#[test]
fn an_archive_that_is_not_open_is_refused_with_advice() {
    let (_dir, archive) = packed(false);
    let e = drive_location(&Mounts::default(), &s(&archive)).unwrap_err();
    assert!(e.contains("n'est pas ouverte comme un lecteur"), "{e}");
    assert!(e.contains("Ouvrir comme lecteur"), "{e}");
}

#[test]
fn command_is_reachable_through_ipc_and_opens_nothing_unknown() {
    let (dir, archive) = packed(false);
    let window = main_window(dir.path());
    let e = invoke(&window, "mount_reveal", json!({ "path": s(&archive) })).unwrap_err();
    assert!(
        e.as_str()
            .unwrap()
            .contains("n'est pas ouverte comme un lecteur"),
        "{e}"
    );
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requiert fuse3"]
fn an_open_drive_is_located_at_its_mountpoint() {
    use vault_desktop_lib::mount::MountRequest;

    vault_mount::probe().expect("pilote FUSE requis pour ce test");
    let (dir, archive) = packed(false);
    let mounts = Mounts::default();
    let info = mounts
        .mount(
            &MountRequest {
                path: s(&archive),
                mountpoint: None,
            },
            &dir.path().join("lecteurs"),
        )
        .unwrap();
    let located = drive_location(&mounts, &s(&archive));
    mounts.unmount_all();
    let located = located.unwrap();
    assert_eq!(located, info.mountpoint);
    assert!(located.ends_with("photos"), "{located}");
}
