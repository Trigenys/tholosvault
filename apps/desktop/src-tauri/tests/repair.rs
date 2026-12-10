//! « Réparer » : `repair::run_repair` appelé directement et `archive_repair`
//! à travers l'IPC simulé de Tauri, sur des archives réelles abîmées dans le test.

mod common;

use std::fs;
use std::path::Path;

use common::{damage_last_chunk, invoke, main_window, noise, packed, s};
use serde_json::json;
use vault_core::Archive;
use vault_desktop_lib::repair::{run_repair, RepairRequest, RepairStatus};

fn req(path: &Path, backup: bool) -> RepairRequest {
    RepairRequest {
        path: s(path),
        backup,
    }
}

fn backups(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains("avant-reparation"))
        .collect();
    v.sort();
    v
}

#[test]
fn healthy_archive_is_left_untouched_without_backup() {
    let (dir, path) = packed(true);
    let before = fs::read(&path).unwrap();
    let out = run_repair(&req(&path, true)).unwrap();
    assert_eq!(out.status, RepairStatus::NothingToDo);
    assert!(out.healthy_after && out.backup_path.is_none());
    assert_eq!(out.message, "Archive en bon état : rien à réparer.");
    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(backups(dir.path()).is_empty());
}

#[test]
fn damaged_chunk_is_rebuilt_from_parity_after_a_backup_copy() {
    let (dir, path) = packed(true);
    let bad = damage_last_chunk(&path);
    let damaged = fs::read(&path).unwrap();

    let out = run_repair(&req(&path, true)).unwrap();
    assert_eq!(out.status, RepairStatus::Repaired, "{}", out.message);
    assert_eq!(out.damaged_chunks, vec![bad]);
    assert_eq!(out.repaired_files, vec!["photos/gros.bin".to_string()]);
    assert!(out.unrecoverable_files.is_empty());
    assert!(out.patched_shards > 0 && out.healthy_after);
    assert!(out
        .message
        .starts_with("Réparation terminée : 1 fichier(s) réparé(s)"));

    // Copie de sécurité : l'archive telle qu'elle était, abîmée.
    let backup = out.backup_path.expect("copie de sécurité");
    assert!(
        backup.ends_with("photos.avant-reparation.vault"),
        "{backup}"
    );
    assert_eq!(fs::read(&backup).unwrap(), damaged);
    assert_eq!(backups(dir.path()).len(), 1);

    // L'archive réparée est saine et rend le contenu d'origine.
    let ar = Archive::open(&path).unwrap();
    assert!(ar.verify().is_ok());
    assert_eq!(ar.read_file("photos/gros.bin").unwrap(), noise());

    // Seconde passe : rien à faire, idempotent.
    let again = run_repair(&req(&path, true)).unwrap();
    assert_eq!(again.status, RepairStatus::NothingToDo);
}

#[test]
fn backup_copy_never_overwrites_an_older_one() {
    let (dir, path) = packed(true);
    let older = dir.path().join("photos.avant-reparation.vault");
    fs::write(&older, b"ancienne copie").unwrap();
    damage_last_chunk(&path);
    let out = run_repair(&req(&path, true)).unwrap();
    assert!(out
        .backup_path
        .unwrap()
        .ends_with("photos.avant-reparation-2.vault"));
    assert_eq!(fs::read(&older).unwrap(), b"ancienne copie");
}

#[test]
fn damaged_trailer_copy_is_restored_without_backup() {
    let (dir, path) = packed(true);
    let mut b = fs::read(&path).unwrap();
    let last = b.len() - 3;
    b[last] ^= 0xff;
    fs::write(&path, &b).unwrap();

    let out = run_repair(&req(&path, false)).unwrap();
    assert_eq!(out.status, RepairStatus::Repaired, "{}", out.message);
    assert!(out.trailer_copies_restored >= 1);
    assert!(out.damaged_chunks.is_empty() && out.repaired_files.is_empty());
    assert!(out.backup_path.is_none());
    assert!(backups(dir.path()).is_empty());
}

#[test]
fn archive_without_parity_is_reported_unrepairable_and_untouched() {
    let (dir, path) = packed(false);
    damage_last_chunk(&path);
    let damaged = fs::read(&path).unwrap();
    let out = run_repair(&req(&path, true)).unwrap();
    assert_eq!(out.status, RepairStatus::Unrepairable);
    assert_eq!(out.unrecoverable_files, vec!["photos/gros.bin".to_string()]);
    assert!(!out.healthy_after && out.backup_path.is_none());
    assert!(
        out.message.contains("pas de réserve de secours"),
        "{}",
        out.message
    );
    assert_eq!(fs::read(&path).unwrap(), damaged);
    assert!(backups(dir.path()).is_empty());
}

#[test]
fn damage_beyond_parity_is_reported_unrepairable_and_untouched() {
    let (_dir, path) = packed(true);
    // Un quart des données effacé d'un seul tenant : au-delà de toute réserve de 5 %.
    let (from, to) = {
        let ar = Archive::open(&path).unwrap();
        let mut offs: Vec<(u64, u64)> = ar
            .chunks()
            .iter()
            .map(|c| (c.offset, c.offset + c.compressed_len as u64))
            .collect();
        offs.sort();
        let q = offs.len() / 4;
        (offs[q].0, offs[2 * q].1)
    };
    let mut b = fs::read(&path).unwrap();
    for x in &mut b[from as usize..to as usize] {
        *x ^= 0xa5;
    }
    fs::write(&path, &b).unwrap();

    let out = run_repair(&req(&path, true)).unwrap();
    assert_eq!(out.status, RepairStatus::Unrepairable);
    assert!(out.message.contains("ne suffit pas"), "{}", out.message);
    assert!(out.message.contains("Rien n'a été modifié"));
    assert_eq!(out.unrecoverable_files, vec!["photos/gros.bin".to_string()]);
    assert!(out.backup_path.is_none());
    assert_eq!(fs::read(&path).unwrap(), b);
}

#[test]
fn missing_or_foreign_file_gives_an_actionable_error() {
    let dir = tempfile::tempdir().unwrap();
    let err = run_repair(&req(&dir.path().join("absente.vault"), false)).unwrap_err();
    assert!(err.contains("archive introuvable"), "{err}");
    let bogus = dir.path().join("notes.txt");
    fs::write(&bogus, b"pas une archive").unwrap();
    let err = run_repair(&req(&bogus, false)).unwrap_err();
    assert!(err.contains("autre copie"), "{err}");
}

#[test]
fn archive_repair_through_ipc_with_the_real_capabilities() {
    let (dir, path) = packed(true);
    damage_last_chunk(&path);
    let window = main_window(dir.path());
    let out = invoke(
        &window,
        "archive_repair",
        json!({ "request": { "path": s(&path), "backup": true } }),
    )
    .expect("archive_repair");
    assert_eq!(out["status"], "repaired");
    assert_eq!(out["repaired_files"], json!(["photos/gros.bin"]));
    assert_eq!(out["healthy_after"], true);
    assert!(out["backup_path"]
        .as_str()
        .unwrap()
        .contains("avant-reparation"));
}
