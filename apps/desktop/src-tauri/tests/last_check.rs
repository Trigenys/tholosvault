//! « Dernier contrôle » dans « Mes archives » : rangé par `archive_check` et
//! `archive_repair` (IPC simulé, archives réelles), relu par `library_list`,
//! périmé quand le fichier change, oublié au retrait ; fichiers antérieurs lus.

mod common;

use std::fs;
use std::time::{Duration, SystemTime};

use common::{damage_last_chunk, invoke, main_window, packed, s};
use serde_json::{json, Value};
use vault_desktop_lib::library::{ArchiveStatus, CheckSource, LastCheck, Library};
use vault_desktop_lib::LIBRARY_FILE;

/// Canal sans écouteur (IPC simulé) : seuls les bilans et la bibliothèque
/// intéressent ces tests ; même forme que dans `tests/check.rs`.
fn quiet() -> Value {
    json!("__CHANNEL__:9")
}

fn listed(window: &tauri::WebviewWindow<tauri::test::MockRuntime>) -> Value {
    invoke(window, "library_list", json!({})).unwrap()[0].clone()
}

#[test]
fn check_then_damage_then_repair_updates_the_library() {
    let (dir, archive) = packed(true);
    let window = main_window(dir.path());
    let added = invoke(&window, "library_add", json!({"path": s(&archive)})).unwrap();
    assert_eq!(added["status"], "unchecked");
    assert!(added["last_check"].is_null());

    // Contrôle complet sain → « En bon état ».
    invoke(
        &window,
        "archive_check",
        json!({"path": s(&archive), "mode": "full", "onEvent": quiet()}),
    )
    .unwrap();
    let item = listed(&window);
    assert_eq!(item["status"], "healthy", "{item}");
    assert_eq!(item["stale"], false);
    assert_eq!(item["last_check"]["source"], "full_check");
    assert_eq!(item["last_check"]["damaged_chunks"], 0);
    assert!(item["last_check"]["at"].as_u64().unwrap() > 0);

    // Dégât puis nouveau contrôle → « À réparer », réparable.
    damage_last_chunk(&archive);
    invoke(
        &window,
        "archive_check",
        json!({"path": s(&archive), "mode": "full", "onEvent": quiet()}),
    )
    .unwrap();
    let item = listed(&window);
    assert_eq!(item["status"], "needs_repair", "{item}");
    assert_eq!(item["last_check"]["damaged_chunks"], 1);
    assert_eq!(item["last_check"]["repairable"], true);
    assert!(item["last_check"]["affected_files"].as_u64().unwrap() >= 1);

    // Réparation → de nouveau « En bon état », source « repair ».
    let out = invoke(
        &window,
        "archive_repair",
        json!({"request": {"path": s(&archive), "backup": false}}),
    )
    .unwrap();
    assert_eq!(out["status"], "repaired", "{out}");
    let item = listed(&window);
    assert_eq!(item["status"], "healthy", "{item}");
    assert_eq!(item["last_check"]["source"], "repair");
    assert_eq!(item["stale"], false);

    // Le résultat survit à un redémarrage (nouvelle instance, même fichier).
    let again = Library::new(dir.path().join(LIBRARY_FILE)).list().unwrap();
    assert_eq!(again[0].status, ArchiveStatus::Healthy);
    assert_eq!(
        again[0].last_check.as_ref().unwrap().source,
        CheckSource::Repair
    );
}

#[test]
fn unrepairable_damage_is_recorded_as_needs_repair() {
    let (dir, archive) = packed(false);
    let window = main_window(dir.path());
    invoke(&window, "library_add", json!({"path": s(&archive)})).unwrap();
    damage_last_chunk(&archive);
    let out = invoke(
        &window,
        "archive_repair",
        json!({"request": {"path": s(&archive)}}),
    )
    .unwrap();
    assert_eq!(out["status"], "unrepairable");
    let item = listed(&window);
    assert_eq!(item["status"], "needs_repair", "{item}");
    assert_eq!(item["last_check"]["repairable"], false);
    assert_eq!(item["last_check"]["damaged_chunks"], 1);
}

#[test]
fn quick_check_outside_the_library_records_nothing() {
    let (dir, archive) = packed(true);
    let window = main_window(dir.path());
    let report = invoke(
        &window,
        "archive_check",
        json!({"path": s(&archive), "mode": "quick", "onEvent": quiet()}),
    )
    .unwrap();
    assert_eq!(report["healthy"], true);
    // Contrôler n'ajoute rien à « Mes archives » et n'écrit aucun fichier.
    assert!(!dir.path().join(LIBRARY_FILE).exists());
    let lib = Library::new(dir.path().join(LIBRARY_FILE));
    let check = LastCheck::now(&s(&archive), CheckSource::QuickCheck, true, true, 0, 0);
    assert!(!lib.record_check(&s(&archive), check).unwrap());
    assert!(lib.list().unwrap().is_empty());
}

#[test]
fn a_changed_file_makes_the_check_stale_and_removal_forgets_it() {
    let (dir, archive) = packed(true);
    let lib = Library::new(dir.path().join(LIBRARY_FILE));
    let path = lib.add(&s(&archive)).unwrap().path;
    let check = LastCheck::now(&path, CheckSource::FullCheck, true, true, 0, 0);
    assert!(lib.record_check(&s(&archive), check).unwrap());
    assert_eq!(lib.list().unwrap()[0].status, ArchiveStatus::Healthy);

    // Archive remplacée (date de modification changée) : contrôle périmé.
    let f = fs::OpenOptions::new().write(true).open(&archive).unwrap();
    f.set_modified(SystemTime::now() + Duration::from_secs(10))
        .unwrap();
    drop(f);
    let item = &lib.list().unwrap()[0];
    assert!(item.stale);
    assert_eq!(item.status, ArchiveStatus::Unchecked);
    assert!(
        item.last_check.is_some(),
        "le dernier résultat reste visible"
    );

    // Retirer l'archive oublie aussi son contrôle ; la rajouter repart de zéro.
    lib.remove(&path).unwrap();
    let raw: Value =
        serde_json::from_slice(&fs::read(dir.path().join(LIBRARY_FILE)).unwrap()).unwrap();
    assert!(raw.get("checks").is_none(), "{raw}");
    let back = lib.add(&s(&archive)).unwrap();
    assert!(back.last_check.is_none());
    assert_eq!(back.status, ArchiveStatus::Unchecked);
}

#[test]
fn library_files_without_checks_still_load() {
    let (dir, archive) = packed(false);
    let canonical = fs::canonicalize(&archive).unwrap();
    fs::write(
        dir.path().join(LIBRARY_FILE),
        serde_json::to_vec(&json!({
            "schema": "tholos-desktop-library/1",
            "archives": [s(&canonical), s(&dir.path().join("absente.vault"))]
        }))
        .unwrap(),
    )
    .unwrap();
    let items = Library::new(dir.path().join(LIBRARY_FILE)).list().unwrap();
    assert_eq!(items[0].status, ArchiveStatus::Unchecked);
    assert_eq!(items[1].status, ArchiveStatus::Unreadable);
    assert!(items.iter().all(|i| i.last_check.is_none() && !i.stale));
}
