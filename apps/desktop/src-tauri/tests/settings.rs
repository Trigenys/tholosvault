//! Réglages persistants : valeurs par défaut, enregistrement relu par une
//! nouvelle instance, refus actionnables sans écriture, fichier abîmé, puis
//! les trois commandes par l'IPC simulé avec les vraies capacités.

mod common;

use std::fs;
use std::path::Path;

use common::{invoke, main_window, s};
use serde_json::{json, Value};
use vault_desktop_lib::settings::{Settings, SettingsStore, SCHEMA};
use vault_desktop_lib::SETTINGS_FILE;

fn store(dir: &Path) -> SettingsStore {
    SettingsStore::new(dir.join(SETTINGS_FILE))
}

#[test]
fn defaults_without_file_keep_statistics_off() {
    let dir = tempfile::tempdir().unwrap();
    let st = store(dir.path()).get().unwrap();
    assert_eq!(st, Settings::default());
    assert!(!st.usage_statistics, "statistiques désactivées par défaut");
    assert_eq!(st.default_profile, "mixed");
    assert_eq!(st.default_reserve_percent, 5);
    assert!(st.mount_dir.is_none());
    // Lire ne crée aucun fichier.
    assert!(!dir.path().join(SETTINGS_FILE).exists());
}

#[test]
fn update_is_persisted_and_reread_by_a_new_instance() {
    let dir = tempfile::tempdir().unwrap();
    let mounts = dir.path().join("lecteurs perso");
    let wanted = Settings {
        default_profile: "documents".into(),
        default_reserve_percent: 10,
        mount_dir: Some(s(&mounts)),
        usage_statistics: true,
    };
    assert_eq!(store(dir.path()).update(wanted.clone()).unwrap(), wanted);
    assert_eq!(store(dir.path()).get().unwrap(), wanted);
    let raw: Value =
        serde_json::from_slice(&fs::read(dir.path().join(SETTINGS_FILE)).unwrap()).unwrap();
    assert_eq!(raw["schema"], SCHEMA);
    assert_eq!(raw["default_reserve_percent"], 10);
    // Le réglage gouverne l'emplacement des lecteurs.
    assert_eq!(wanted.mount_root(Path::new("/cache/lecteurs")), mounts);
    assert_eq!(
        Settings::default().mount_root(Path::new("/cache/lecteurs")),
        Path::new("/cache/lecteurs")
    );
}

#[test]
fn invalid_values_are_refused_without_touching_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let st = store(dir.path());
    st.update(Settings::default()).unwrap();
    let before = fs::read(dir.path().join(SETTINGS_FILE)).unwrap();
    let file = dir.path().join("un-fichier");
    fs::write(&file, b"x").unwrap();
    let cases = [
        (
            Settings {
                default_reserve_percent: 7,
                ..Settings::default()
            },
            "3, 5 ou 10",
        ),
        (
            Settings {
                default_profile: "video".into(),
                ..Settings::default()
            },
            "video",
        ),
        (
            Settings {
                mount_dir: Some("relatif/lecteurs".into()),
                ..Settings::default()
            },
            "dossier complet",
        ),
        (
            Settings {
                mount_dir: Some(s(&file)),
                ..Settings::default()
            },
            "est un fichier",
        ),
    ];
    for (bad, hint) in cases {
        let e = st.update(bad).unwrap_err();
        assert!(e.contains(hint), "{e}");
    }
    assert_eq!(fs::read(dir.path().join(SETTINGS_FILE)).unwrap(), before);
}

#[test]
fn missing_keys_take_defaults_and_damaged_file_is_reported_then_reset() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(SETTINGS_FILE);
    // Fichier d'une version antérieure : clés absentes = valeurs par défaut.
    fs::write(
        &path,
        br#"{"schema":"tholos-desktop-settings/1","usage_statistics":true}"#,
    )
    .unwrap();
    let st = store(dir.path()).get().unwrap();
    assert!(st.usage_statistics);
    assert_eq!(st.default_reserve_percent, 5);

    fs::write(&path, b"{ abime").unwrap();
    let e = store(dir.path()).get().unwrap_err();
    assert!(
        e.contains("réglages illisibles") && e.contains("Rétablir"),
        "{e}"
    );
    // Le fichier abîmé n'est pas écrasé par une lecture.
    assert_eq!(fs::read(&path).unwrap(), b"{ abime");
    assert_eq!(store(dir.path()).reset().unwrap(), Settings::default());
    assert_eq!(store(dir.path()).get().unwrap(), Settings::default());
}

#[test]
fn settings_commands_through_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let window = main_window(dir.path());

    let got = invoke(&window, "settings_get", json!({})).unwrap();
    assert_eq!(got["usage_statistics"], false);
    assert_eq!(got["default_profile"], "mixed");

    let saved = invoke(
        &window,
        "settings_update",
        json!({"settings": {
            "default_profile": "compressed",
            "default_reserve_percent": 3,
            "mount_dir": null,
            "usage_statistics": false
        }}),
    )
    .unwrap();
    assert_eq!(saved["default_profile"], "compressed");
    assert_eq!(
        invoke(&window, "settings_get", json!({})).unwrap()["default_reserve_percent"],
        3
    );

    let refused = invoke(
        &window,
        "settings_update",
        json!({"settings": {"default_reserve_percent": 50}}),
    )
    .unwrap_err();
    assert!(
        refused.as_str().unwrap().contains("3, 5 ou 10"),
        "{refused}"
    );

    let reset = invoke(&window, "settings_reset", json!({})).unwrap();
    assert_eq!(reset["default_profile"], "mixed");
    assert_eq!(reset["default_reserve_percent"], 5);
}
