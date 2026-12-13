//! Historique en phrases simples : `History` appelé directement (ordre,
//! borne, persistance, fichier illisible) et commandes réelles par l'IPC
//! simulé (création, contrôle, réparation) sur des archives construites dans
//! le test.

mod common;

use std::fs;

use common::{damage_last_chunk, invoke, main_window, s};
use serde_json::json;
use tauri::Manager;
use vault_desktop_lib::history::{human_bytes, History, HistoryEntry, HistoryKind, MAX_ENTRIES};
use vault_desktop_lib::HISTORY_FILE;

#[test]
fn entries_are_listed_newest_first_bounded_and_persisted() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(HISTORY_FILE);
    let history = History::default();
    history.attach(file.clone()).unwrap();
    for i in 0..MAX_ENTRIES + 7 {
        history
            .record(
                HistoryKind::Checked,
                &format!("/archives/a{i}.vault"),
                true,
                format!("contrôle {i}"),
            )
            .unwrap();
    }
    let listed = history.list(None).unwrap();
    assert_eq!(listed.len(), MAX_ENTRIES, "borné");
    assert_eq!(listed[0].message, format!("contrôle {}", MAX_ENTRIES + 6));
    assert_eq!(listed[0].name, format!("a{}.vault", MAX_ENTRIES + 6));
    assert_eq!(
        listed.last().unwrap().message,
        "contrôle 7",
        "plus anciennes oubliées"
    );
    assert_eq!(history.list(Some(3)).unwrap().len(), 3);

    // Relu tel quel par une nouvelle instance (redémarrage de l'app).
    let reloaded = History::default();
    reloaded.attach(file.clone()).unwrap();
    assert_eq!(reloaded.list(None).unwrap(), listed);

    assert_eq!(reloaded.clear().unwrap(), MAX_ENTRIES);
    let again = History::default();
    again.attach(file).unwrap();
    assert!(again.list(None).unwrap().is_empty(), "effacement persisté");
}

#[test]
fn unreadable_file_is_set_aside_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(HISTORY_FILE);
    fs::write(&file, b"{ pas du json").unwrap();
    let history = History::default();
    history.attach(file.clone()).unwrap();
    assert!(history.list(None).unwrap().is_empty());
    assert_eq!(
        fs::read(dir.path().join("history.json.illisible")).unwrap(),
        b"{ pas du json"
    );
    history
        .record(HistoryKind::Opened, "/a.vault", true, "ouverte".into())
        .unwrap();
    assert!(file.exists());
}

#[test]
fn sizes_read_like_the_interface() {
    assert_eq!(human_bytes(0), "0 octet");
    assert_eq!(human_bytes(999), "999 octets");
    assert_eq!(human_bytes(4_194_324), "4,2 Mo");
    assert_eq!(human_bytes(1_500_000_000), "1,5 Go");
}

#[test]
fn real_actions_are_written_in_plain_sentences() {
    let (dir, archive) = common::packed(true);
    let window = main_window(dir.path());
    let file = dir.path().join(HISTORY_FILE);
    window.state::<History>().attach(file.clone()).unwrap();

    // Création d'une archive depuis un dossier réel.
    let src = dir.path().join("dossier");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("a.txt"), vec![b'a'; 3000]).unwrap();
    let created = dir.path().join("nouvelle.vault");
    invoke(
        &window,
        "archive_create",
        json!({ "request": {
            "source": s(&src), "dest": s(&created), "profile": "documents",
            "reservePercent": 5, "replace": false
        }}),
    )
    .unwrap();

    // Contrôle complet d'une archive abîmée, puis réparation.
    damage_last_chunk(&archive);
    invoke(
        &window,
        "archive_check",
        json!({ "path": s(&archive), "mode": "full", "onEvent": "__CHANNEL__:21" }),
    )
    .unwrap();
    invoke(
        &window,
        "archive_repair",
        json!({ "request": { "path": s(&archive), "backup": false } }),
    )
    .unwrap();

    let listed: Vec<HistoryEntry> =
        serde_json::from_value(invoke(&window, "history_list", json!({})).unwrap()).unwrap();
    let kinds: Vec<HistoryKind> = listed.iter().map(|e| e.kind).collect();
    assert_eq!(
        kinds,
        [
            HistoryKind::Repaired,
            HistoryKind::Checked,
            HistoryKind::Created
        ]
    );
    let [repaired, checked, created_entry] = &listed[..] else {
        unreachable!()
    };
    assert_eq!(created_entry.name, "nouvelle.vault");
    assert!(created_entry.ok);
    assert!(
        created_entry
            .message
            .starts_with("Archive créée : 1 fichier, 3,0 ko au départ"),
        "{}",
        created_entry.message
    );
    assert_eq!(checked.name, "photos.vault");
    assert!(!checked.ok, "dégât signalé");
    assert!(
        checked.message.starts_with("Contrôle complet : "),
        "{}",
        checked.message
    );
    assert!(checked.message.contains("Réparer"), "{}", checked.message);
    assert!(repaired.ok, "{}", repaired.message);
    assert!(
        repaired.message.starts_with("Réparation : "),
        "{}",
        repaired.message
    );
    assert!(listed.windows(2).all(|w| w[0].at >= w[1].at));

    // Vocabulaire de l'interface : aucun terme technique ni empreinte.
    for e in &listed {
        for word in ["parité", "Merkle", "chunk", "monter", "BLAKE3"] {
            assert!(!e.message.contains(word), "« {word} » dans {}", e.message);
        }
    }
    let on_disk = fs::read_to_string(&file).unwrap();
    let root = vault_core::merkle::to_hex(
        &vault_core::Archive::open(&archive)
            .unwrap()
            .summary()
            .archive_root,
    );
    assert!(!on_disk.contains(&root), "aucune racine dans l'historique");

    // Limite et effacement par l'IPC.
    assert_eq!(
        invoke(&window, "history_list", json!({ "limit": 1 }))
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        invoke(&window, "history_clear", json!({})).unwrap(),
        json!(3)
    );
    assert_eq!(
        invoke(&window, "history_list", json!({})).unwrap(),
        json!([])
    );
}
