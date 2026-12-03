//! Profils de contenu et parcours préalable : ce que l'assistant « Nouvelle
//! archive » annonce correspond à ce que `pack_dir` construit.

use std::fs;

use tempfile::tempdir;
use vault_core::reader::Archive;
use vault_core::{pack_dir, scan_dir, ContentProfile, DirStats};

#[test]
fn scan_dir_counts_what_pack_dir_archives() {
    let tmp = tempdir().unwrap();
    let src = tmp.path().join("src");
    fs::create_dir_all(src.join("a/b")).unwrap();
    fs::create_dir_all(src.join("vide")).unwrap();
    fs::write(src.join("un.txt"), b"bonjour").unwrap();
    fs::write(src.join("a/b/deux.bin"), vec![7u8; 10_000]).unwrap();

    let stats = scan_dir(&src).unwrap();
    assert_eq!(
        stats,
        DirStats {
            files: 2,
            bytes: 10_007
        }
    );

    for profile in ContentProfile::ALL {
        let dst = tmp.path().join(format!("{profile}.vault"));
        let summary = pack_dir(&src, &dst, &profile.pack_options(3)).unwrap();
        assert_eq!(summary.files, stats.files);
        assert_eq!(summary.input_bytes, stats.bytes);
        let archive = Archive::open(&dst).unwrap();
        assert_eq!(archive.summary().logical_bytes, stats.bytes);
        assert!(summary.parity_bytes > 0, "réserve de secours écrite");
    }
}

#[test]
fn scan_dir_reports_a_missing_folder() {
    let tmp = tempdir().unwrap();
    assert!(scan_dir(&tmp.path().join("absent")).is_err());
}
