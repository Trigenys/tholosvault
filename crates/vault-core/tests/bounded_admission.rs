//! Tests du profil borné avec les archives réelles du writer.
mod common;

use std::fs;
use vault_core::codec::DecodeLimits;
use vault_core::format::{Trailer, TRAILER_COPIES, TRAILER_LEN};
use vault_core::{AdmissionLimits, BoundedArchive};

fn limits() -> AdmissionLimits {
    AdmissionLimits {
        archive_bytes: 16 * 1024 * 1024,
        table_bytes: 1024 * 1024,
        parity_bytes: 2 * 1024 * 1024,
        files: 257,
        chunks: 4096,
        references: 8192,
        path_bytes: 256,
        file_bytes: 16 * 1024 * 1024,
        expanded_bytes: 64 * 1024 * 1024,
        decode: DecodeLimits {
            max_compressed: 2 * 1024 * 1024,
            max_output: 1024 * 1024,
            max_window_log: 20,
        },
    }
}

#[test]
fn writer_roundtrip_with_bounded_reader() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    let expected = common::fixture(&src);
    let (path, _) = common::pack(&src, "a.vault");
    let bytes = fs::read(path).unwrap();
    let archive = BoundedArchive::open(&bytes, limits()).unwrap();
    assert_eq!(archive.files().len(), expected.len());
    for (name, data) in expected {
        let index = archive.files().iter().position(|f| f.path == name).unwrap();
        let mut out = Vec::new();
        assert_eq!(
            archive.write_file_to(index, &mut out).unwrap(),
            data.len() as u64
        );
        assert_eq!(out, data);
    }
    assert!(archive.read_chunk(u32::MAX).is_err());
    assert!(archive.write_file_to(usize::MAX, &mut Vec::new()).is_err());
}

#[test]
fn writer_archive_respects_consumer_limits() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    common::fixture(&src);
    let (path, _) = common::pack(&src, "a.vault");
    let bytes = fs::read(path).unwrap();
    let baseline = limits();
    for policy in [
        AdmissionLimits {
            archive_bytes: 1,
            ..baseline
        },
        AdmissionLimits {
            table_bytes: 1,
            ..baseline
        },
        AdmissionLimits {
            parity_bytes: 0,
            ..baseline
        },
        AdmissionLimits {
            files: 1,
            ..baseline
        },
        AdmissionLimits {
            chunks: 1,
            ..baseline
        },
        AdmissionLimits {
            references: 1,
            ..baseline
        },
        AdmissionLimits {
            path_bytes: 1,
            ..baseline
        },
        AdmissionLimits {
            file_bytes: 1,
            ..baseline
        },
        AdmissionLimits {
            expanded_bytes: 1,
            ..baseline
        },
    ] {
        assert!(BoundedArchive::open(&bytes, policy).is_err());
    }
}

#[test]
fn bounded_reader_rejects_truncation_and_trailer_damage() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("one"), b"small fixture").unwrap();
    let (path, _) = common::pack(&src, "a.vault");
    let bytes = fs::read(path).unwrap();
    // Campagne déterministe de troncatures, pas de fuzzing guidé par couverture.
    for n in 0..bytes.len() {
        assert!(BoundedArchive::open(&bytes[..n], limits()).is_err());
    }
    let mut damaged = bytes;
    let last = damaged.len() - 1;
    damaged[last] ^= 1;
    assert!(BoundedArchive::open(&damaged, limits()).is_err());
}

#[test]
fn bounded_reader_validates_merkle_roots_before_read() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("one"), b"small fixture").unwrap();
    let (path, _) = common::pack(&src, "a.vault");
    let bytes = fs::read(path).unwrap();
    assert!(BoundedArchive::open(&bytes, limits()).is_ok());
    let tail = bytes.len() - TRAILER_LEN * TRAILER_COPIES;
    let trailer = Trailer::decode(&bytes[tail..tail + TRAILER_LEN]).unwrap();

    // Fixture locale : vérifier que les racines sont bien contrôlées,
    // indépendamment de la lecture effective des morceaux.
    let mut wrong_file = bytes.clone();
    let root = trailer.file_table_off as usize + 2 + "one".len() + 8;
    wrong_file[root] ^= 1;
    assert!(BoundedArchive::open(&wrong_file, limits()).is_err());

    let mut wrong_archive = bytes;
    let mut changed = trailer;
    changed.archive_root[0] ^= 1;
    for copy in wrong_archive[tail..].chunks_exact_mut(TRAILER_LEN) {
        copy.copy_from_slice(&changed.encode());
    }
    assert!(BoundedArchive::open(&wrong_archive, limits()).is_err());
}
