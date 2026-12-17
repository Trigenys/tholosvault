//! « Extraire… » : `extract::run_extract` appelé directement (événements
//! collectés) et `archive_extract` à travers l'IPC simulé de Tauri, sur des
//! archives réelles construites par `vault_core::pack_dir`.

mod common;

use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use common::{damage_last_chunk, invoke, main_window, noise, packed, s};
use serde_json::json;
use vault_desktop_lib::extract::{
    run_extract, ExtractEvent, ExtractReport, MAX_PROGRESS_EVENTS, PART_SUFFIX,
};

const README: &[u8] = b"bonjour tholosvault\n";

fn extract(
    path: &Path,
    dest: &Path,
    selection: &[&str],
) -> (Result<Option<ExtractReport>, String>, Vec<ExtractEvent>) {
    let mut events = Vec::new();
    let sel: Vec<String> = selection.iter().map(|p| p.to_string()).collect();
    let out = run_extract(
        &s(path),
        &s(dest),
        &sel,
        &AtomicBool::new(false),
        &mut |e| events.push(e),
    );
    (out, events)
}

/// Aucun fichier temporaire `.tholos-part` sous `dir`.
fn no_part_left(dir: &Path) -> bool {
    fn walk(d: &Path) -> bool {
        fs::read_dir(d).unwrap().all(|e| {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p)
            } else {
                !p.to_string_lossy().ends_with(PART_SUFFIX)
            }
        })
    }
    !dir.exists() || walk(dir)
}

#[test]
fn extracts_the_whole_archive_with_bounded_progress() {
    let (dir, path) = packed(true);
    let out = dir.path().join("sortie/nouveau");
    let (report, events) = extract(&path, &out, &[]);
    let report = report.unwrap().expect("non annulé");

    assert_eq!(fs::read(out.join("photos/gros.bin")).unwrap(), noise());
    assert_eq!(fs::read(out.join("lisez-moi.txt")).unwrap(), README);
    assert!(no_part_left(&out));

    let total = (noise().len() + README.len()) as u64;
    assert!(matches!(
        events.first(),
        Some(ExtractEvent::Started { files_total: 2, bytes_total }) if *bytes_total == total
    ));
    let mut last = 0;
    let mut progress = 0u64;
    for e in &events {
        if let ExtractEvent::Progress { bytes_done, .. } = e {
            assert!(*bytes_done >= last, "progression croissante");
            last = *bytes_done;
            progress += 1;
        }
    }
    assert_eq!(last, total);
    assert!(progress <= MAX_PROGRESS_EVENTS + 2, "{progress} événements");
    assert!(matches!(events.last(), Some(ExtractEvent::Finished { report: r }) if *r == report));

    assert!(report.ok);
    assert_eq!(
        (report.files_total, report.extracted, report.up_to_date),
        (2, 2, 0)
    );
    assert_eq!(report.bytes_written, total);
    assert!(report.failed.is_empty());
    assert!(
        report.message.starts_with("2 fichiers extraits"),
        "{}",
        report.message
    );
}

#[test]
fn second_run_rewrites_nothing_and_repairs_a_changed_file() {
    let (dir, path) = packed(false);
    let out = dir.path().join("sortie");
    extract(&path, &out, &[]).0.unwrap().unwrap();

    let again = extract(&path, &out, &[]).0.unwrap().unwrap();
    assert_eq!(
        (again.extracted, again.up_to_date, again.bytes_written),
        (0, 2, 0)
    );
    assert!(
        again.message.contains("2 fichiers déjà à jour"),
        "{}",
        again.message
    );

    // Même taille, contenu différent : réécrit, le voisin reste intact.
    fs::write(out.join("lisez-moi.txt"), b"BONJOUR THOLOSVAULT\n").unwrap();
    let fixed = extract(&path, &out, &[]).0.unwrap().unwrap();
    assert_eq!((fixed.extracted, fixed.up_to_date), (1, 1));
    assert_eq!(fixed.bytes_written, README.len() as u64);
    assert_eq!(fs::read(out.join("lisez-moi.txt")).unwrap(), README);
}

#[test]
fn selection_extracts_only_the_chosen_folder() {
    let (dir, path) = packed(false);
    let out = dir.path().join("sortie");
    let report = extract(&path, &out, &["photos/"]).0.unwrap().unwrap();
    assert_eq!((report.files_total, report.extracted), (1, 1));
    assert_eq!(fs::read(out.join("photos/gros.bin")).unwrap(), noise());
    assert!(!out.join("lisez-moi.txt").exists());

    let err = extract(&path, &out, &["absent"]).0.unwrap_err();
    assert!(err.contains("sélection refusée"), "{err}");
    let err = extract(&path, &out, &["../evasion"]).0.unwrap_err();
    assert!(err.contains("sélection refusée"), "{err}");
}

#[test]
fn damaged_part_fails_one_file_without_leaving_a_truncated_copy() {
    let (dir, path) = packed(true);
    damage_last_chunk(&path);
    let out = dir.path().join("sortie");
    let report = extract(&path, &out, &[]).0.unwrap().unwrap();

    assert!(!report.ok);
    assert_eq!(report.extracted, 1);
    assert_eq!(report.failed.len(), 1);
    assert_eq!(report.failed[0].path, "photos/gros.bin");
    assert!(report.failed[0].reason.contains("abîmée"));
    assert!(report.message.contains("« Réparer »"), "{}", report.message);
    assert!(
        !out.join("photos/gros.bin").exists(),
        "aucune copie tronquée"
    );
    assert_eq!(fs::read(out.join("lisez-moi.txt")).unwrap(), README);
    assert!(no_part_left(&out));
}

#[test]
fn cancelling_keeps_finished_files_and_removes_the_partial_one() {
    let (dir, path) = packed(false);
    let out = dir.path().join("sortie");
    let cancel = AtomicBool::new(false);
    let mut events = Vec::new();
    // Arrêt demandé au premier événement de progression : en plein milieu
    // du premier fichier (`lisez-moi.txt` vient en premier, il est minuscule).
    let report = run_extract(&s(&path), &s(&out), &[], &cancel, &mut |e| {
        if matches!(e, ExtractEvent::Progress { bytes_done, .. } if bytes_done > 1024) {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        events.push(e);
    })
    .unwrap();
    assert!(report.is_none());
    assert!(matches!(
        events.last(),
        Some(ExtractEvent::Cancelled { files_done: 1, .. })
    ));
    assert_eq!(fs::read(out.join("lisez-moi.txt")).unwrap(), README);
    assert!(!out.join("photos/gros.bin").exists());
    assert!(no_part_left(&out));

    // Relancée, l'extraction ne refait que ce qui manque.
    let done = extract(&path, &out, &[]).0.unwrap().unwrap();
    assert_eq!((done.extracted, done.up_to_date), (1, 1));
    assert_eq!(fs::read(out.join("photos/gros.bin")).unwrap(), noise());
}

#[test]
fn destination_must_be_a_full_folder_path() {
    let (dir, path) = packed(false);
    let err = extract(&path, Path::new("relatif/sortie"), &[])
        .0
        .unwrap_err();
    assert!(err.contains("dossier complet"), "{err}");
    let file = dir.path().join("un-fichier");
    fs::write(&file, b"x").unwrap();
    let err = extract(&path, &file, &[]).0.unwrap_err();
    assert!(err.contains("est un fichier"), "{err}");
}

#[test]
fn command_through_ipc_extracts_and_records_history() {
    let (dir, path) = packed(false);
    let window = main_window(dir.path());
    let out = dir.path().join("sortie");
    let report = invoke(
        &window,
        "archive_extract",
        json!({ "path": s(&path), "dest": s(&out), "selection": ["lisez-moi.txt"], "onEvent": "__CHANNEL__:7" }),
    )
    .expect("archive_extract");
    assert_eq!(report["extracted"], 1);
    assert_eq!(report["ok"], true);
    assert_eq!(fs::read(out.join("lisez-moi.txt")).unwrap(), README);

    let history = invoke(&window, "history_list", json!({ "limit": 1 })).unwrap();
    assert_eq!(history[0]["kind"], "extracted");
    assert!(history[0]["message"]
        .as_str()
        .unwrap()
        .starts_with("Extraction vers"));

    // Rien ne tourne plus : l'arrêt répond faux.
    let cancelled = invoke(
        &window,
        "archive_extract_cancel",
        json!({ "path": s(&path) }),
    )
    .unwrap();
    assert_eq!(cancelled, false);

    let err = invoke(
        &window,
        "archive_extract",
        json!({ "path": s(&dir.path().join("absente.vault")), "dest": s(&out), "selection": [], "onEvent": "__CHANNEL__:8" }),
    )
    .unwrap_err();
    assert!(err.to_string().contains("archive introuvable"), "{err}");
}
