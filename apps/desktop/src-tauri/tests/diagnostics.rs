//! Fichier de diagnostic sur une bibliothèque réelle (une archive saine, une
//! archive disparue) : contenu attendu, aucun chemin personnel, aucun nom de
//! fichier interne ni racine, export par l'IPC simulé puis relecture.

mod common;

use std::fs;

use common::{invoke, main_window, packed, s};
use serde_json::{json, Value};
use tauri::Manager;
use vault_core::{merkle, Archive};
use vault_desktop_lib::diagnostics::{build_report, export_report, Redactor, SCHEMA};
use vault_desktop_lib::settings::Settings;
use vault_desktop_lib::{Library, Mounts, SettingsStore, LIBRARY_FILE, SETTINGS_FILE};

#[test]
fn redactor_masks_home_everywhere_and_ignores_root() {
    let r = Redactor::new(Some(std::path::Path::new("/home/alice/")));
    assert_eq!(
        r.apply("impossible d'ouvrir « /home/alice/a.vault » (/home/alice/b)"),
        "impossible d'ouvrir « ~/a.vault » (~/b)"
    );
    let root = Redactor::new(Some(std::path::Path::new("/")));
    assert_eq!(root.apply("/etc/x"), "/etc/x");
    assert_eq!(Redactor::new(None).apply("/home/alice"), "/home/alice");
}

#[test]
fn report_describes_the_library_without_private_data() {
    // Le dossier temporaire joue le dossier personnel : il ne doit apparaître nulle part.
    let (home, archive) = packed(true);
    let library = Library::new(home.path().join(LIBRARY_FILE));
    library.add(&s(&archive)).unwrap();
    let gone = home.path().join("disparue.vault");
    fs::copy(&archive, &gone).unwrap();
    library.add(&s(&gone)).unwrap();
    fs::remove_file(&gone).unwrap();
    // Chemins canoniques, comme ceux que range la bibliothèque.
    let canonical_home = fs::canonicalize(home.path()).unwrap();
    let settings = SettingsStore::new(home.path().join(SETTINGS_FILE));
    settings
        .update(Settings {
            mount_dir: Some(s(&canonical_home.join("lecteurs"))),
            ..Settings::default()
        })
        .unwrap();

    let report = build_report(
        &library,
        &Mounts::default(),
        &settings,
        Some(&canonical_home),
    );
    assert_eq!(report.schema, SCHEMA);
    assert_eq!(report.app.app_version, env!("CARGO_PKG_VERSION"));
    assert_eq!(report.system.os, std::env::consts::OS);
    assert!(report.mounts.is_empty());
    assert!(report.library_error.is_none() && report.settings_error.is_none());
    let mount_dir = report
        .settings
        .as_ref()
        .unwrap()
        .mount_dir
        .as_deref()
        .unwrap();
    assert!(
        mount_dir.starts_with("~") && mount_dir.ends_with("lecteurs"),
        "{mount_dir}"
    );
    // Le fichier des réglages garde le vrai chemin : seul le rapport est masqué.
    assert!(settings
        .get()
        .unwrap()
        .mount_dir
        .unwrap()
        .starts_with(&*canonical_home.to_string_lossy()));

    assert_eq!(report.archives.len(), 2);
    let ok = &report.archives[0];
    assert_eq!(ok.name, "photos.vault");
    assert!(ok.readable && ok.error.is_none());
    assert_eq!(ok.files, Some(2));
    assert!(ok.parity_percent.unwrap() > 0.0);
    let ko = &report.archives[1];
    assert_eq!(ko.name, "disparue.vault");
    assert!(!ko.readable && ko.files.is_none());
    let err = ko.error.as_deref().unwrap();
    assert!(err.contains("~"), "{err}");

    let text = serde_json::to_string(&report).unwrap();
    assert!(
        !text.contains(&*canonical_home.to_string_lossy()),
        "dossier personnel présent : {text}"
    );
    // Ni noms de fichiers internes ni racine Merkle.
    let root = merkle::to_hex(&Archive::open(&archive).unwrap().summary().archive_root);
    assert!(!text.contains("gros.bin") && !text.contains("lisez-moi.txt"));
    assert!(!text.contains(&root));
}

#[test]
fn damaged_settings_do_not_prevent_the_report() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(SETTINGS_FILE), b"pas du json").unwrap();
    let report = build_report(
        &Library::new(dir.path().join(LIBRARY_FILE)),
        &Mounts::default(),
        &SettingsStore::new(dir.path().join(SETTINGS_FILE)),
        None,
    );
    assert!(report.settings.is_none());
    assert!(report
        .settings_error
        .unwrap()
        .contains("réglages illisibles"));
    assert!(report.archives.is_empty());
}

#[test]
fn export_refuses_a_folder_and_an_empty_destination() {
    let dir = tempfile::tempdir().unwrap();
    let report = build_report(
        &Library::new(dir.path().join(LIBRARY_FILE)),
        &Mounts::default(),
        &SettingsStore::new(dir.path().join(SETTINGS_FILE)),
        None,
    );
    let e = export_report(&report, &s(dir.path())).unwrap_err();
    assert!(e.contains("est un dossier"), "{e}");
    assert!(export_report(&report, " ")
        .unwrap_err()
        .contains("choisissez"));
}

#[test]
fn export_through_ipc_writes_readable_json() {
    let (dir, archive) = packed(false);
    let window = main_window(dir.path());
    invoke(&window, "library_add", json!({"path": s(&archive)})).unwrap();

    let preview = invoke(&window, "diagnostics_report", json!({})).unwrap();
    assert_eq!(preview["schema"], SCHEMA);
    assert_eq!(preview["archives"][0]["name"], "photos.vault");
    assert_eq!(preview["archives"][0]["parity_percent"], 0.0);
    assert_eq!(preview["settings"]["usage_statistics"], false);

    let dest = dir.path().join("support/tholosvault-diagnostic.json");
    let out = invoke(&window, "diagnostics_export", json!({"dest": s(&dest)})).unwrap();
    assert_eq!(out["path"], s(&dest));
    let bytes = fs::read(&dest).unwrap();
    assert_eq!(out["bytes"], bytes.len() as u64);
    let written: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(written["archives"], preview["archives"]);
    assert_eq!(written["app"], preview["app"]);
    // Idempotent : un second export remplace le fichier.
    invoke(&window, "diagnostics_export", json!({"dest": s(&dest)})).unwrap();
    assert!(window.state::<Mounts>().list().is_empty());
}
