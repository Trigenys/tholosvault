//! « Premier lancement » : marqueur d'accueil (absent, terminé, illisible,
//! bibliothèque déjà garnie d'une archive réelle) et page d'installation du
//! composant d'ouverture, directement puis à travers l'IPC simulé.

mod common;

use std::fs;

use common::{invoke, main_window, packed, s};
use serde_json::json;
use vault_desktop_lib::driver::{detect, install_page, status_from, DriverState, WINFSP_URL};
use vault_desktop_lib::first_run::{complete, marker_file, status, FIRST_RUN_FILE, SCHEMA};
use vault_desktop_lib::SETTINGS_FILE;
use vault_mount::{Backend, MountError};

#[test]
fn welcome_is_shown_until_completed_then_never_again() {
    let dir = tempfile::tempdir().unwrap();
    let marker = marker_file(&dir.path().join(SETTINGS_FILE));
    assert_eq!(marker, dir.path().join(FIRST_RUN_FILE));

    let before = status(&marker, Some(false));
    assert!(!before.completed);
    assert_eq!(before.completed_at, None);

    let done = complete(&marker).unwrap();
    assert!(done.completed);
    let body: serde_json::Value = serde_json::from_slice(&fs::read(&marker).unwrap()).unwrap();
    assert_eq!(body["schema"], SCHEMA);
    assert_eq!(status(&marker, Some(false)), done);

    // Idempotent : la date de la première fin est conservée.
    assert_eq!(complete(&marker).unwrap(), done);
}

#[test]
fn damaged_marker_shows_the_welcome_again_and_is_rewritten() {
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join(FIRST_RUN_FILE);
    fs::write(&marker, b"{pas du json").unwrap();
    assert!(!status(&marker, Some(false)).completed);
    assert!(complete(&marker).unwrap().completed);
    assert!(status(&marker, None).completed);
}

#[test]
fn a_library_with_a_real_archive_skips_the_welcome() {
    let (dir, archive) = packed(false);
    let window = main_window(dir.path());
    let st = invoke(&window, "first_run_status", json!({})).unwrap();
    assert_eq!(st, json!({ "completed": false, "completed_at": null }));

    invoke(&window, "library_add", json!({ "path": s(&archive) })).expect("ajout");
    let st = invoke(&window, "first_run_status", json!({})).unwrap();
    assert_eq!(st["completed"], true);
    assert_eq!(st["completed_at"], json!(null));
    assert!(!dir.path().join(FIRST_RUN_FILE).exists());
}

#[test]
fn completion_through_ipc_is_persisted_next_to_the_settings() {
    let dir = tempfile::tempdir().unwrap();
    let window = main_window(dir.path());
    let done = invoke(&window, "first_run_complete", json!({})).unwrap();
    assert_eq!(done["completed"], true);
    assert!(done["completed_at"].as_u64().unwrap() > 0);
    assert!(dir.path().join(FIRST_RUN_FILE).is_file());
    // « Rétablir les réglages par défaut » ne relance pas l'accueil.
    invoke(&window, "settings_reset", json!({})).unwrap();
    assert_eq!(
        invoke(&window, "first_run_status", json!({})).unwrap(),
        done
    );
}

fn unavailable(backend: Backend) -> MountError {
    MountError::DriverUnavailable {
        backend,
        detail: "absent pour le test".into(),
        hint: "conseil du cœur",
    }
}

#[test]
fn install_page_is_the_official_one_or_the_steps_to_follow() {
    let winfsp = status_from("windows", Err(unavailable(Backend::WinFsp)));
    assert_eq!(install_page(&winfsp).unwrap(), WINFSP_URL);

    let fuse = status_from("linux", Err(unavailable(Backend::Fuse)));
    let e = install_page(&fuse).unwrap_err();
    assert!(e.contains("apt install fuse3"), "{e}");

    let ready = status_from("linux", Ok(Backend::Fuse));
    assert!(install_page(&ready).unwrap_err().contains("déjà installé"));

    let mac = status_from(
        "macos",
        Err(MountError::NotCompiled {
            hint: "aucun adaptateur",
        }),
    );
    assert!(install_page(&mac).unwrap_err().contains("Extraire"));
}

#[test]
fn install_page_command_follows_this_computer() {
    let dir = tempfile::tempdir().unwrap();
    let window = main_window(dir.path());
    let local = detect();
    let got = invoke(&window, "driver_open_install_page", json!({}));
    match (&local.state, &local.install_url) {
        // Seul WinFsp absent a une page : elle s'ouvrirait réellement, non testé ici.
        (DriverState::Missing, Some(_)) => {}
        _ => {
            let e = got.unwrap_err();
            assert_eq!(e.as_str().unwrap(), install_page(&local).unwrap_err());
        }
    }
}
