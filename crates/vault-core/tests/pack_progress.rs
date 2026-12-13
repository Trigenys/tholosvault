//! Construction avec progression et interruption (`writer::pack_dir_progress`) :
//! mêmes octets que `pack_dir`, événements ordonnés et cohérents, et une
//! interruption à n'importe quel point ne laisse ni temporaire ni archive
//! modifiée.

use std::fs;
use std::ops::ControlFlow;
use std::path::Path;

use tempfile::tempdir;
use vault_core::reader::Archive;
use vault_core::writer::{pack_dir_progress, tmp_path, PackEvent, PackStep};
use vault_core::{pack_dir, ChunkParams, PackOptions, PackSummary, ParityOptions};

/// Trois fichiers dont un vide et un de plusieurs morceaux.
fn tree(src: &Path) -> u64 {
    fs::create_dir_all(src.join("sous")).unwrap();
    let mut x: u64 = 0x2545_f491_4f6c_dd1d;
    let big: Vec<u8> = (0..600 * 1024)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect();
    fs::write(src.join("sous/gros.bin"), &big).unwrap();
    fs::write(src.join("vide.txt"), b"").unwrap();
    fs::write(src.join("note.txt"), b"bonjour\n").unwrap();
    big.len() as u64 + 8
}

fn opts(parity: bool) -> PackOptions {
    PackOptions {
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
    }
}

fn collect(src: &Path, dst: &Path, o: &PackOptions) -> (Vec<PackEvent>, PackSummary) {
    let mut events = Vec::new();
    let summary = pack_dir_progress(src, dst, o, |e| {
        events.push(e);
        ControlFlow::Continue(())
    })
    .unwrap()
    .expect("non interrompu");
    (events, summary)
}

#[test]
fn progress_build_writes_the_same_bytes_as_pack_dir() {
    for parity in [true, false] {
        let tmp = tempdir().unwrap();
        let src = tmp.path().join("src");
        tree(&src);
        let a = tmp.path().join("a.vault");
        let b = tmp.path().join("b.vault");
        let o = opts(parity);
        let plain = pack_dir(&src, &a, &o).unwrap();
        let with = pack_dir_progress(&src, &b, &o, |_| ControlFlow::Continue(()))
            .unwrap()
            .unwrap();
        assert_eq!(plain, with);
        assert_eq!(
            fs::read(&a).unwrap(),
            fs::read(&b).unwrap(),
            "parité {parity}"
        );
    }
}

#[test]
fn events_are_ordered_and_add_up() {
    let tmp = tempdir().unwrap();
    let src = tmp.path().join("src");
    let total = tree(&src);
    let dst = tmp.path().join("sortie.vault");
    let (events, summary) = collect(&src, &dst, &opts(true));

    assert_eq!(
        events[0],
        PackEvent::Scanned {
            files: 3,
            bytes: total
        }
    );
    let mut last = (0, 0);
    let mut chunk_events = 0;
    for e in &events[1..events.len() - 3] {
        let PackEvent::Progress {
            files_done,
            bytes_done,
        } = *e
        else {
            panic!("progression attendue avant les étapes : {e:?}");
        };
        assert!(
            files_done >= last.0 && bytes_done >= last.1,
            "cumul croissant"
        );
        last = (files_done, bytes_done);
        chunk_events += 1;
    }
    assert_eq!(last, (3, total));
    assert_eq!(summary.input_bytes, total);
    let chunks = summary.total_chunk_refs;
    assert!(chunks > 3, "plusieurs morceaux : {chunks}");
    assert!(Archive::open(&dst).unwrap().verify().is_ok());
    // Un événement par morceau lu et un par fichier terminé.
    assert_eq!(chunk_events, chunks + 3);
    assert_eq!(
        events[events.len() - 3..],
        [
            PackEvent::Step(PackStep::Tables),
            PackEvent::Step(PackStep::Parity),
            PackEvent::Step(PackStep::Finishing),
        ]
    );
}

#[test]
fn parity_step_is_skipped_without_a_reserve() {
    let tmp = tempdir().unwrap();
    let src = tmp.path().join("src");
    tree(&src);
    let (events, _) = collect(&src, &tmp.path().join("s.vault"), &opts(false));
    assert!(!events.contains(&PackEvent::Step(PackStep::Parity)));
    assert_eq!(events.last(), Some(&PackEvent::Step(PackStep::Finishing)));
}

#[test]
fn interrupting_at_any_event_leaves_no_trace_and_keeps_the_old_archive() {
    let tmp = tempdir().unwrap();
    let src = tmp.path().join("src");
    tree(&src);
    let dst = tmp.path().join("sortie.vault");
    let (events, _) = collect(&src, &dst, &opts(true));
    let previous = fs::read(&dst).unwrap();
    // Source modifiée : une construction menée à terme changerait l'archive.
    fs::write(src.join("note.txt"), b"au revoir\n").unwrap();

    for stop_at in 0..events.len() {
        let mut seen = 0;
        let out = pack_dir_progress(&src, &dst, &opts(true), |_| {
            seen += 1;
            if seen > stop_at {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })
        .unwrap();
        assert!(out.is_none(), "interruption à l'événement {stop_at}");
        assert_eq!(seen, stop_at + 1, "aucun rappel après l'interruption");
        assert!(!tmp_path(&dst).exists(), "temporaire retiré ({stop_at})");
        assert_eq!(
            fs::read(&dst).unwrap(),
            previous,
            "archive précédente intacte"
        );
    }
}

#[test]
fn interrupting_before_writing_creates_nothing() {
    let tmp = tempdir().unwrap();
    let src = tmp.path().join("src");
    tree(&src);
    let dst = tmp.path().join("neuve.vault");
    let out = pack_dir_progress(&src, &dst, &opts(true), |_| ControlFlow::Break(())).unwrap();
    assert!(out.is_none());
    assert!(!dst.exists() && !tmp_path(&dst).exists());
}
