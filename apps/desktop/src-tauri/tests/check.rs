//! « Contrôler l'archive » : `check::run_check` appelé directement (événements
//! collectés) et `archive_check` à travers l'IPC simulé de Tauri, sur des
//! archives réelles construites par `vault_core::pack_dir`.

mod common;

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use common::{damage_last_chunk, invoke, main_window, packed, s};
use serde_json::json;
use vault_core::Archive;
use vault_desktop_lib::check::{run_check, CheckEvent, CheckMode, CheckReport, QUICK_SAMPLE};

fn check(path: &Path, mode: CheckMode) -> (Option<CheckReport>, Vec<CheckEvent>) {
    let mut events = Vec::new();
    let out = run_check(&s(path), mode, &AtomicBool::new(false), &mut |e| {
        events.push(e)
    })
    .unwrap();
    (out, events)
}

/// Indices contrôlés et abîmés, recomposés depuis les événements `progress`.
fn replay(events: &[CheckEvent]) -> (Vec<u32>, Vec<u32>, u64) {
    let (mut checked, mut damaged, mut last_done) = (Vec::new(), Vec::new(), 0);
    for e in events {
        if let CheckEvent::Progress {
            done,
            checked: c,
            damaged: d,
            ..
        } = e
        {
            checked.extend(c);
            damaged.extend(d);
            assert!(*done > last_done, "progression croissante");
            last_done = *done;
        }
    }
    (checked, damaged, last_done)
}

#[test]
fn full_check_of_a_healthy_archive_reports_every_chunk() {
    let (_dir, path) = packed(true);
    let total = Archive::open(&path).unwrap().chunks().len();
    assert!(total > QUICK_SAMPLE, "{total} morceaux");
    let (report, events) = check(&path, CheckMode::Full);
    let report = report.expect("non annulé");

    assert!(matches!(
        events.first(),
        Some(CheckEvent::Started { mode: CheckMode::Full, chunk_count, planned })
            if *chunk_count == total as u64 && *planned == total as u64
    ));
    let (checked, damaged, done) = replay(&events);
    assert_eq!(checked, (0..total as u32).collect::<Vec<_>>());
    assert!(damaged.is_empty());
    assert_eq!(done, total as u64);
    let progress = events
        .iter()
        .filter(|e| matches!(e, CheckEvent::Progress { .. }))
        .count() as u64;
    assert!(progress <= vault_desktop_lib::check::MAX_PROGRESS_EVENTS + 1);
    assert!(matches!(events.last(), Some(CheckEvent::Finished { report: r }) if *r == report));

    assert!(report.healthy && report.repairable && report.has_parity);
    assert_eq!(report.chunks_checked, total as u64);
    assert!(report.affected_files.is_empty());
    assert!(report.message.starts_with("Archive en bon état"));
}

#[test]
fn quick_check_reads_only_the_sample() {
    let (_dir, path) = packed(true);
    let (report, events) = check(&path, CheckMode::Quick);
    let report = report.unwrap();
    let (checked, _, _) = replay(&events);
    assert_eq!(checked.len(), QUICK_SAMPLE);
    assert_eq!(report.chunks_checked, QUICK_SAMPLE as u64);
    assert!(report.healthy && !report.escalated);
    assert!(report.message.contains("contrôle rapide"));
}

#[test]
fn damaged_chunk_is_located_and_repairable_with_parity() {
    let (_dir, path) = packed(true);
    let bad = damage_last_chunk(&path);
    // Rapide : le CRC du shard voit le dégât et bascule en contrôle complet.
    let (report, events) = check(&path, CheckMode::Quick);
    let report = report.unwrap();
    assert!(report.escalated);
    let (checked, damaged, _) = replay(&events);
    assert_eq!(checked.len() as u64, report.chunk_count);
    assert_eq!(damaged, vec![bad]);
    assert_eq!(report.damaged_chunks, vec![bad]);
    assert_eq!(report.affected_files, vec!["photos/gros.bin".to_string()]);
    assert!(!report.healthy && report.repairable);
    assert!(
        report.message.contains("lancez « Réparer »"),
        "{}",
        report.message
    );
}

#[test]
fn damage_without_parity_is_not_repairable() {
    let (_dir, path) = packed(false);
    damage_last_chunk(&path);
    let report = check(&path, CheckMode::Full).0.unwrap();
    assert!(!report.has_parity && !report.healthy && !report.repairable);
    assert!(report.message.contains("autre copie"), "{}", report.message);
}

#[test]
fn cancel_stops_without_report() {
    let (_dir, path) = packed(true);
    let cancel = AtomicBool::new(false);
    let mut events = Vec::new();
    let out = run_check(&s(&path), CheckMode::Full, &cancel, &mut |e| {
        if matches!(e, CheckEvent::Progress { .. }) {
            cancel.store(true, Ordering::Relaxed);
        }
        events.push(e)
    })
    .unwrap();
    assert!(out.is_none());
    let Some(CheckEvent::Cancelled { done }) = events.last() else {
        panic!("dernier événement : {:?}", events.last());
    };
    let total = Archive::open(&path).unwrap().chunks().len() as u64;
    assert!(*done < total, "arrêté avant la fin ({done}/{total})");
}

#[test]
fn not_an_archive_gives_an_actionable_error() {
    let dir = tempfile::tempdir().unwrap();
    let bogus = dir.path().join("notes.txt");
    fs::write(&bogus, b"pas une archive").unwrap();
    let err = run_check(
        &s(&bogus),
        CheckMode::Quick,
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap_err();
    assert!(err.contains("impossible d'ouvrir"), "{err}");
}

#[test]
fn archive_check_through_ipc_with_the_real_capabilities() {
    let (dir, path) = packed(true);
    let bad = damage_last_chunk(&path);
    let window = main_window(dir.path());
    let report = invoke(
        &window,
        "archive_check",
        json!({ "path": s(&path), "mode": "full", "onEvent": "__CHANNEL__:7" }),
    )
    .expect("archive_check");
    assert_eq!(report["mode"], "full");
    assert_eq!(report["damaged_chunks"], json!([bad]));
    assert_eq!(report["repairable"], true);
    assert_eq!(report["affected_files"], json!(["photos/gros.bin"]));

    // Rien ne tourne plus : l'annulation répond faux.
    let cancelled = invoke(&window, "archive_check_cancel", json!({ "path": s(&path) })).unwrap();
    assert_eq!(cancelled, false);

    let err = invoke(
        &window,
        "archive_check",
        json!({ "path": s(&dir.path().join("absente.vault")), "mode": "quick", "onEvent": "__CHANNEL__:8" }),
    )
    .unwrap_err();
    assert!(err.to_string().contains("archive introuvable"), "{err}");
}
