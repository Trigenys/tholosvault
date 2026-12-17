//! Réglages persistants : valeurs par défaut, enregistrement relu par une
//! nouvelle instance, refus actionnables sans écriture, fichier abîmé, puis
//! les trois commandes par l'IPC simulé avec les vraies capacités.

mod common;

use std::fs;
use std::path::Path;

use common::{invoke, main_window, s};
use serde_json::{json, Value};
use vault_desktop_lib::mount::pick_letter;
use vault_desktop_lib::settings::{normalize_letter, Settings, SettingsStore, Speed, SCHEMA};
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
    // Maquette, écran 8 : « La première libre », « Automatique », mises à jour cochées.
    assert!(st.preferred_drive_letter.is_none());
    assert_eq!(st.speed, Speed::Auto);
    assert!(st.check_updates_at_startup);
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
        preferred_drive_letter: Some("e".into()),
        speed: Speed::Economy,
        check_updates_at_startup: false,
    };
    // La lettre est enregistrée sous sa forme unique « E: ».
    let expected = Settings {
        preferred_drive_letter: Some("E:".into()),
        ..wanted.clone()
    };
    assert_eq!(store(dir.path()).update(wanted.clone()).unwrap(), expected);
    assert_eq!(store(dir.path()).get().unwrap(), expected);
    let raw: Value =
        serde_json::from_slice(&fs::read(dir.path().join(SETTINGS_FILE)).unwrap()).unwrap();
    assert_eq!(raw["schema"], SCHEMA);
    assert_eq!(raw["default_reserve_percent"], 10);
    assert_eq!(raw["preferred_drive_letter"], "E:");
    assert_eq!(raw["speed"], "economy");
    assert_eq!(raw["check_updates_at_startup"], false);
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
        (
            Settings {
                preferred_drive_letter: Some("C:".into()),
                ..Settings::default()
            },
            "de E: à Z:",
        ),
        (
            Settings {
                preferred_drive_letter: Some("EF".into()),
                ..Settings::default()
            },
            "de E: à Z:",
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
    assert_eq!(st.speed, Speed::Auto);
    assert!(st.check_updates_at_startup);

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

    // Réglages de la maquette (écran 8), noms d'échange en `snake_case`.
    let saved = invoke(
        &window,
        "settings_update",
        json!({"settings": {
            "preferred_drive_letter": "g:",
            "speed": "fastest",
            "check_updates_at_startup": false
        }}),
    )
    .unwrap();
    assert_eq!(saved["preferred_drive_letter"], "G:");
    assert_eq!(saved["speed"], "fastest");
    assert_eq!(saved["check_updates_at_startup"], false);
    let refused = invoke(
        &window,
        "settings_update",
        json!({"settings": {"speed": "turbo"}}),
    )
    .unwrap_err();
    assert!(refused.to_string().contains("turbo"), "{refused}");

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
    assert_eq!(reset["speed"], "auto");
    assert_eq!(reset["preferred_drive_letter"], Value::Null);
}

#[test]
fn speed_sets_the_number_of_worker_threads() {
    // Tableau du réglage : (cœurs, automatique, économie, le plus vite).
    for (cores, auto, eco, max) in [(1, 1, 1, 1), (2, 1, 1, 2), (4, 3, 2, 4), (16, 15, 8, 16)] {
        assert_eq!(Speed::Auto.worker_threads(cores), auto, "{cores} cœurs");
        assert_eq!(Speed::Economy.worker_threads(cores), eco, "{cores} cœurs");
        assert_eq!(Speed::Fastest.worker_threads(cores), max, "{cores} cœurs");
    }
    assert_eq!(Speed::Fastest.worker_threads(0), 1);
    // Le pool dédié est bien celui dans lequel tourne le travail.
    let available = std::thread::available_parallelism().map_or(1, |n| n.get());
    for speed in [Speed::Auto, Speed::Economy, Speed::Fastest] {
        assert_eq!(
            speed.run(rayon::current_num_threads),
            speed.worker_threads(available)
        );
    }
}

#[test]
fn preferred_letter_is_normalized_and_skipped_when_taken() {
    assert_eq!(normalize_letter("e").as_deref(), Some("E:"));
    assert_eq!(normalize_letter(" Z:\\ ").as_deref(), Some("Z:"));
    for bad in ["", "C:", "D", "é", "EF", "1:"] {
        assert_eq!(normalize_letter(bad), None, "{bad:?}");
    }
    assert_eq!(pick_letter(Some("e:"), |_| false).as_deref(), Some("E:"));
    assert_eq!(pick_letter(Some("E:"), |l| l == "E:"), None, "lettre prise");
    assert_eq!(pick_letter(None, |_| false), None, "« La première libre »");
}

#[test]
fn creation_honours_the_speed_setting() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("a.txt"), vec![7u8; 300_000]).unwrap();
    let window = main_window(dir.path());
    invoke(
        &window,
        "settings_update",
        json!({"settings": {"speed": "economy"}}),
    )
    .unwrap();
    let dest = dir.path().join("eco.vault");
    let created = invoke(
        &window,
        "archive_create",
        json!({"request": {"source": s(&src), "dest": s(&dest), "profile": "mixed", "reservePercent": 5}}),
    )
    .unwrap();
    assert_eq!(created["files"], 1);
    assert!(
        created["parity_bytes"].as_u64().unwrap() > 0,
        "réserve calculée"
    );
    assert!(vault_core::Archive::open(&dest).unwrap().verify().is_ok());
}
