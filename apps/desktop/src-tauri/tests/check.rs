//! « Contrôler l'archive » : `check::run_check` appelé directement (événements
//! collectés) et `archive_check` à travers l'IPC simulé de Tauri, sur des
//! archives réelles construites par `vault_core::pack_dir`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{json, Value};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{get_ipc_response, mock_builder, MockRuntime, INVOKE_KEY};
use tauri::webview::InvokeRequest;
use tauri::{Manager, WebviewWindow, WebviewWindowBuilder};
use tempfile::TempDir;
use vault_core::{pack_dir, Archive, ChunkParams, PackOptions, ParityOptions};
use vault_desktop_lib::check::{run_check, CheckEvent, CheckMode, CheckReport, QUICK_SAMPLE};
use vault_desktop_lib::{Library, LIBRARY_FILE};

#[cfg(windows)]
const LOCAL_ORIGIN: &str = "http://tauri.localhost";
#[cfg(not(windows))]
const LOCAL_ORIGIN: &str = "tauri://localhost";

/// Archive de plusieurs centaines de morceaux (plus que l'échantillon rapide).
fn packed(parity: bool) -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    fs::create_dir_all(src.join("photos")).unwrap();
    let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
    let noise: Vec<u8> = (0..4 * 1024 * 1024)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect();
    fs::write(src.join("photos/gros.bin"), &noise).unwrap();
    fs::write(src.join("lisez-moi.txt"), b"bonjour tholosvault\n").unwrap();
    // Morceaux de 32 Kio en moyenne : ~128 morceaux, plus que l'échantillon rapide.
    let opts = PackOptions {
        chunk: ChunkParams {
            min: 16 * 1024,
            avg: 32 * 1024,
            max: 64 * 1024,
        },
        parity: if parity {
            ParityOptions::default()
        } else {
            ParityOptions::disabled()
        },
        ..PackOptions::default()
    };
    let archive = dir.path().join("photos.vault");
    pack_dir(&src, &archive, &opts).unwrap();
    (dir, archive)
}

/// Abîme le milieu de la frame du dernier morceau ; renvoie son indice.
fn damage_last_chunk(path: &Path) -> u32 {
    let (idx, offset) = {
        let ar = Archive::open(path).unwrap();
        let (i, c) = ar
            .chunks()
            .iter()
            .enumerate()
            .max_by_key(|(_, c)| c.offset)
            .unwrap();
        (i as u32, c.offset + c.compressed_len as u64 / 2)
    };
    let mut b = fs::read(path).unwrap();
    b[offset as usize] ^= 0x5a;
    fs::write(path, b).unwrap();
    idx
}

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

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

fn main_window(dir: &Path) -> WebviewWindow<MockRuntime> {
    let app = vault_desktop_lib::register(mock_builder())
        .build(vault_desktop_lib::context())
        .expect("app de test");
    app.manage(Library::new(dir.join(LIBRARY_FILE)));
    WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("fenêtre de test")
}

fn invoke(window: &WebviewWindow<MockRuntime>, cmd: &str, args: Value) -> Result<Value, Value> {
    get_ipc_response(
        window,
        InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: LOCAL_ORIGIN.parse().unwrap(),
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )
    .map(|body| body.deserialize().expect("réponse JSON"))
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
