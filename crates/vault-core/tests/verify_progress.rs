//! Vérification avec rappel par morceau (`verify_with`, `verify_quick_with`) :
//! même bilan que `verify` / `verify_quick`, un rappel par morceau contrôlé,
//! interruption possible.

mod common;

use std::fs;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use tempfile::tempdir;
use vault_core::reader::Archive;

fn packed() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempdir().unwrap();
    let src = tmp.path().join("src");
    fs::create_dir_all(&src).unwrap();
    common::fixture(&src);
    fs::write(
        src.join("gros.bin"),
        common::pseudo_random(3 * 1024 * 1024, 7),
    )
    .unwrap();
    let (archive, _) = common::pack(&src, "a.vault");
    (tmp, archive)
}

/// Abîme la frame du dernier morceau ; renvoie son indice.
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

#[test]
fn full_verify_reports_every_chunk_in_order_and_same_verdict() {
    let (_tmp, path) = packed();
    let bad = damage_last_chunk(&path);
    let ar = Archive::open(&path).unwrap();
    let mut seen = Vec::new();
    let report = ar
        .verify_with(|i, ok| {
            seen.push((i, ok));
            ControlFlow::Continue(())
        })
        .expect("non interrompue");
    assert_eq!(report, ar.verify());
    assert_eq!(seen.len(), ar.chunks().len());
    assert!(seen.iter().enumerate().all(|(n, &(i, _))| n as u32 == i));
    let failed: Vec<u32> = seen.iter().filter(|(_, ok)| !ok).map(|&(i, _)| i).collect();
    assert_eq!(failed, vec![bad]);
    assert_eq!(report.bad_chunks, failed);
}

#[test]
fn break_interrupts_without_partial_report() {
    let (_tmp, path) = packed();
    let ar = Archive::open(&path).unwrap();
    assert!(ar.chunks().len() > 3);
    let mut calls = 0;
    let out = ar.verify_with(|_, _| {
        calls += 1;
        if calls == 3 {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    });
    assert!(out.is_none());
    assert_eq!(calls, 3);
}

#[test]
fn quick_verify_calls_back_for_the_sample_only() {
    let (_tmp, path) = packed();
    let ar = Archive::open(&path).unwrap();
    let mut calls = 0usize;
    let report = ar
        .verify_quick_with(4, |_, ok| {
            assert!(ok);
            calls += 1;
            ControlFlow::Continue(())
        })
        .unwrap();
    assert_eq!(report, ar.verify_quick(4));
    assert_eq!(calls, 4);
    assert_eq!(ar.quick_sample_len(4), 4);
    assert_eq!(ar.quick_sample_len(usize::MAX), ar.chunks().len());
}

#[test]
fn quick_verify_escalation_calls_back_for_every_chunk() {
    let (_tmp, path) = packed();
    damage_last_chunk(&path);
    let ar = Archive::open(&path).unwrap();
    let mut calls = 0usize;
    let report = ar
        .verify_quick_with(0, |_, _| {
            calls += 1;
            ControlFlow::Continue(())
        })
        .unwrap();
    assert_eq!(calls, ar.chunks().len());
    assert!(!report.is_ok());
    assert!(report.repairable());
}
