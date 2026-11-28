//! Archivage en flux : mêmes octets que le découpage du fichier entier
//! (L-001), fichiers plus grands que plusieurs morceaux maximaux, fichier vide.

mod common;

use std::fs;

use tempfile::tempdir;
use vault_core::reader::Archive;
use vault_core::{chunk, merkle, pack_dir, ChunkParams, PackOptions, ParityOptions};

/// Petits morceaux : de nombreuses coupes sur un arbre de quelques MiB.
fn small_chunks() -> PackOptions {
    PackOptions {
        chunk: ChunkParams {
            min: 4 * 1024,
            avg: 16 * 1024,
            max: 64 * 1024,
        },
        ..PackOptions::default()
    }
}

#[test]
fn streamed_file_roots_match_whole_buffer_chunking() {
    let tmp = tempdir().unwrap();
    let src = tmp.path().join("src");
    fs::create_dir_all(&src).unwrap();
    let mut files = common::fixture(&src);
    // Fichier de 40 morceaux maximaux au moins : la lecture en flux franchit
    // de nombreuses fois le tampon interne du découpeur.
    let big = common::pseudo_random(3 * 1024 * 1024 + 4097, 77);
    fs::write(src.join("gros.bin"), &big).unwrap();
    files.push(("gros.bin".to_string(), big));

    let opts = small_chunks();
    let dst = tmp.path().join("a.vault");
    let summary = pack_dir(&src, &dst, &opts).unwrap();
    let ar = Archive::open(&dst).unwrap();
    assert_eq!(
        summary.input_bytes,
        files.iter().map(|(_, d)| d.len() as u64).sum::<u64>()
    );

    for (rel, data) in &files {
        let entry = ar.find(rel).unwrap_or_else(|| panic!("{rel} absent"));
        let leaves: Vec<_> = chunk::split(data, opts.chunk)
            .into_iter()
            .map(|r| merkle::chunk_id(&data[r]))
            .collect();
        assert_eq!(entry.size, data.len() as u64, "{rel}");
        assert_eq!(
            entry.chunks.len(),
            leaves.len(),
            "{rel} : nombre de morceaux"
        );
        assert_eq!(entry.root, merkle::merkle_root(&leaves), "{rel} : racine");
        assert_eq!(&ar.read_file(rel).unwrap(), data, "{rel} : contenu");
    }
    assert!(ar.verify().is_ok());
}

/// Non-régression : l'archive de l'arbre de référence a la même racine et les
/// mêmes octets que celle produite avant l'archivage en flux (empreinte figée
/// depuis l'implémentation qui lisait chaque fichier en entier).
#[test]
fn archive_bytes_unchanged_by_streaming() {
    let tmp = tempdir().unwrap();
    let src = tmp.path().join("src");
    fs::create_dir_all(&src).unwrap();
    common::fixture(&src);
    fs::write(
        src.join("gros.bin"),
        common::pseudo_random(3 * 1024 * 1024 + 4097, 77),
    )
    .unwrap();

    let (mut got, mut want) = (Vec::new(), Vec::new());
    for (opts, root_hex, bytes_hex) in [
        (small_chunks(), ROOT_SMALL, BYTES_SMALL),
        (
            PackOptions {
                parity: ParityOptions::disabled(),
                ..PackOptions::default()
            },
            ROOT_DEFAULT_NO_PARITY,
            BYTES_DEFAULT_NO_PARITY,
        ),
    ] {
        let dst = tmp.path().join("ref.vault");
        let s = pack_dir(&src, &dst, &opts).unwrap();
        let bytes = fs::read(&dst).unwrap();
        got.push((
            merkle::to_hex(&s.archive_root),
            merkle::to_hex(blake3::hash(&bytes).as_bytes()),
        ));
        want.push((root_hex.to_string(), bytes_hex.to_string()));
    }
    assert_eq!(got, want, "racine et BLAKE3 des octets de l'archive");
}

// Empreintes relevées sur `main` (fa80cb1) avant le passage en flux. Les octets
// dépendent aussi de la version de zstd inscrite dans l'en-tête : une montée de
// version de zstd qui les change doit être traitée comme un changement de
// format (L-001), pas en recopiant les nouvelles valeurs.
const ROOT_SMALL: &str = "b69190935ecccd3d3a763e2a16b3bfc755a8d037d294f0c3ba254997d3682feb";
const BYTES_SMALL: &str = "28109ca19a359bf1e3418ba076d1587769935327eac658600fc2d1f2177b13ec";
const ROOT_DEFAULT_NO_PARITY: &str =
    "477192194e88dd309bb10b09e68017f547db78715cc04cae8f7f5962b74783f1";
const BYTES_DEFAULT_NO_PARITY: &str =
    "a25cf50f79738d2ad43216d6987568fcea48ece4b028c3c7dca2339ca5716c4e";
