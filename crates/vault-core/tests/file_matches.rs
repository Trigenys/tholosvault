//! Comparaison d'un fichier local au contenu d'une entrée d'archive, depuis
//! les seules empreintes des tables (aucune décompression).

mod common;

use std::fs;

use tempfile::tempdir;
use vault_core::merkle::file_content_matches;
use vault_core::reader::Archive;
use vault_core::{pack_dir, PackOptions};

#[test]
fn local_copies_match_their_entries_and_edits_do_not() {
    let tmp = tempdir().unwrap();
    let src = tmp.path().join("src");
    fs::create_dir_all(&src).unwrap();
    let files = common::fixture(&src);
    let dst = tmp.path().join("a.vault");
    pack_dir(&src, &dst, &PackOptions::default()).unwrap();
    let ar = Archive::open(&dst).unwrap();

    for (rel, data) in &files {
        let idx = ar.find_index(rel).unwrap();
        assert!(
            file_content_matches(&ar, idx, fs::File::open(src.join(rel)).unwrap()).unwrap(),
            "{rel} : copie identique"
        );
        let mut edited = data.clone();
        match edited.last_mut() {
            Some(b) => *b ^= 0x5a,
            None => edited.push(0),
        }
        assert!(
            !file_content_matches(&ar, idx, edited.as_slice()).unwrap(),
            "{rel} : un octet changé"
        );
        let mut longer = data.clone();
        longer.push(b'\n');
        assert!(!file_content_matches(&ar, idx, longer.as_slice()).unwrap());
    }

    // Deux fichiers différents de même taille ne se confondent pas.
    let a = ar.find_index("binaire.bin").unwrap();
    let notes = fs::read(src.join("docs/notes.txt")).unwrap();
    assert!(!file_content_matches(&ar, a, notes.as_slice()).unwrap());
    // Indice hors table.
    assert!(!file_content_matches(&ar, ar.files().len(), &b""[..]).unwrap());
}
