//! « Nouvelle archive » avec progression et annulation : `create::run_create`
//! appelé directement (événements collectés) et `archive_create` à travers
//! l'IPC simulé de Tauri, sur des dossiers réels.

mod common;

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use common::{invoke, main_window, noise, s};
use serde_json::json;
use vault_core::writer::tmp_path;
use vault_core::Archive;
use vault_desktop_lib::commands::CreateRequest;
use vault_desktop_lib::create::{run_create, CreateEvent, CreateStep, MAX_PROGRESS_EVENTS};

/// Dossier source : un gros fichier (plusieurs centaines de morceaux) et deux petits.
fn source(root: &Path) -> (String, u64) {
    let src = root.join("src");
    fs::create_dir_all(src.join("photos")).unwrap();
    let big = noise();
    fs::write(src.join("photos/gros.bin"), &big).unwrap();
    fs::write(src.join("lisez-moi.txt"), b"bonjour tholosvault\n").unwrap();
    fs::write(src.join("vide.txt"), b"").unwrap();
    (s(&src), big.len() as u64 + 20)
}

fn request(src: &str, dest: &Path, reserve: u8, replace: bool) -> CreateRequest {
    CreateRequest {
        source: src.into(),
        dest: s(dest),
        profile: "mixed".into(),
        reserve_percent: reserve,
        replace,
    }
}

fn create(req: &CreateRequest, cancel: &AtomicBool) -> (bool, Vec<CreateEvent>) {
    let mut events = Vec::new();
    let done = run_create(req, cancel, &mut |e| events.push(e))
        .unwrap()
        .is_some();
    (done, events)
}

#[test]
fn creation_reports_every_step_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let (src, total) = source(dir.path());
    let dest = dir.path().join("photos.vault");
    let (done, events) = create(&request(&src, &dest, 5, false), &AtomicBool::new(false));
    assert!(done);

    assert_eq!(
        events[0],
        CreateEvent::Started {
            files: 3,
            bytes: total,
            steps: vec![
                CreateStep::Reading,
                CreateStep::Tables,
                CreateStep::Reserve,
                CreateStep::Finishing
            ],
        }
    );
    let progress: Vec<(u64, u64)> = events
        .iter()
        .filter_map(|e| match e {
            CreateEvent::Progress {
                files_done,
                bytes_done,
                files,
                bytes,
            } => {
                assert_eq!((*files, *bytes), (3, total));
                Some((*files_done, *bytes_done))
            }
            _ => None,
        })
        .collect();
    assert!(
        progress.len() as u64 <= MAX_PROGRESS_EVENTS + 4,
        "{}",
        progress.len()
    );
    assert!(
        progress.len() > 10,
        "progression visible : {}",
        progress.len()
    );
    assert!(
        progress.windows(2).all(|w| w[0].1 <= w[1].1),
        "cumul croissant"
    );
    assert_eq!(progress.last(), Some(&(3, total)));
    let steps: Vec<CreateStep> = events
        .iter()
        .filter_map(|e| match e {
            CreateEvent::Step { step } => Some(*step),
            _ => None,
        })
        .collect();
    assert_eq!(
        steps,
        [
            CreateStep::Tables,
            CreateStep::Reserve,
            CreateStep::Finishing
        ]
    );
    let Some(CreateEvent::Finished { summary }) = events.last() else {
        panic!("dernier événement : {:?}", events.last());
    };
    assert_eq!((summary.files, summary.input_bytes), (3, total));
    assert!(summary.parity_bytes > 0);

    let archive = Archive::open(&dest).unwrap();
    assert!(archive.verify().is_ok());
    assert_eq!(archive.summary().files, 3);
}

#[test]
fn no_reserve_means_no_reserve_step() {
    let dir = tempfile::tempdir().unwrap();
    let (src, _) = source(dir.path());
    let dest = dir.path().join("sans-reserve.vault");
    let (_, events) = create(&request(&src, &dest, 0, false), &AtomicBool::new(false));
    let CreateEvent::Started { steps, .. } = &events[0] else {
        panic!("{:?}", events[0]);
    };
    assert!(!steps.contains(&CreateStep::Reserve));
    assert!(!events.contains(&CreateEvent::Step {
        step: CreateStep::Reserve
    }));
}

#[test]
fn cancelling_during_reading_keeps_the_previous_archive() {
    let dir = tempfile::tempdir().unwrap();
    let (src, _) = source(dir.path());
    let dest = dir.path().join("photos.vault");
    create(&request(&src, &dest, 5, false), &AtomicBool::new(false));
    let before = fs::read(&dest).unwrap();
    fs::write(Path::new(&src).join("lisez-moi.txt"), b"changement\n").unwrap();

    // Annulation demandée au milieu de la lecture, comme le bouton « Annuler ».
    let cancel = AtomicBool::new(false);
    let mut events = Vec::new();
    let out = run_create(&request(&src, &dest, 5, true), &cancel, &mut |e| {
        if let CreateEvent::Progress {
            bytes_done, bytes, ..
        } = &e
        {
            if *bytes_done > bytes / 2 {
                cancel.store(true, Ordering::Relaxed);
            }
        }
        events.push(e);
    })
    .unwrap();

    assert!(out.is_none(), "annulée");
    let Some(CreateEvent::Cancelled { bytes_done }) = events.last() else {
        panic!("dernier événement : {:?}", events.last());
    };
    assert!(*bytes_done > 0);
    assert!(!events.iter().any(|e| matches!(e, CreateEvent::Step { .. })));
    assert_eq!(
        fs::read(&dest).unwrap(),
        before,
        "archive précédente intacte"
    );
    assert!(!tmp_path(&dest).exists(), "aucun fichier partiel");
}

#[test]
fn cancelling_at_a_later_step_creates_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (src, _) = source(dir.path());
    for stop in [
        CreateStep::Tables,
        CreateStep::Reserve,
        CreateStep::Finishing,
    ] {
        let dest = dir.path().join("neuve.vault");
        let cancel = AtomicBool::new(false);
        let out = run_create(&request(&src, &dest, 5, false), &cancel, &mut |e| {
            if e == (CreateEvent::Step { step: stop }) {
                cancel.store(true, Ordering::Relaxed);
            }
        })
        .unwrap();
        assert!(out.is_none(), "{stop:?}");
        assert!(!dest.exists() && !tmp_path(&dest).exists(), "{stop:?}");
    }
}

#[test]
fn ipc_create_streams_events_and_still_works_without_a_channel() {
    let dir = tempfile::tempdir().unwrap();
    let (src, total) = source(dir.path());
    let window = main_window(dir.path());
    let args = |dest: &Path| {
        json!({ "request": {
            "source": src, "dest": s(dest), "profile": "documents",
            "reservePercent": 3, "replace": false
        }})
    };

    let dest = dir.path().join("avec-canal.vault");
    let mut with_channel = args(&dest);
    with_channel["onEvent"] = json!("__CHANNEL__:11");
    let created = invoke(&window, "archive_create", with_channel).unwrap();
    assert_eq!(created["files"], 3);
    assert_eq!(created["input_bytes"], total);
    assert_eq!(created["item"]["name"], "avec-canal.vault");

    // Appel de l'écran actuel, sans canal : inchangé.
    let dest = dir.path().join("sans-canal.vault");
    let created = invoke(&window, "archive_create", args(&dest)).unwrap();
    assert_eq!(created["files"], 3);
    let listed = invoke(&window, "library_list", json!({})).unwrap();
    assert_eq!(listed.as_array().unwrap().len(), 2, "deux archives rangées");

    // Rien à annuler une fois la création terminée.
    let cancelled = invoke(
        &window,
        "archive_create_cancel",
        json!({ "dest": s(&dest) }),
    )
    .unwrap();
    assert_eq!(cancelled, json!(false));

    // Erreur actionnable, aucune archive laissée.
    let err = invoke(&window, "archive_create", args(&dir.path().join("src"))).unwrap_err();
    assert!(err.to_string().contains("est un dossier"), "{err}");
}
