//! Vecteurs de test multi-plateformes (TV-RD-001 à 003).
//!
//! `tests/vectors/identity-v1.txt` fige les identités de morceau v1 et v2, les
//! frontières FastCDC, les profils de découpage, la racine d'une archive et un
//! manifeste sidecar canonique. Le même fichier doit passer sous Linux et
//! Windows (matrice CI). Toute différence est une rupture de format, pas un
//! test à « mettre à jour » : la régénération
//! (`VAULT_BLESS_VECTORS=1 cargo test -p vault-core --test identity_vectors`)
//! exige une décision explicite (ADR ou nouvelle révision de profil).
//!
//! Les entrées viennent d'un générateur SplitMix64 spécifié dans
//! `docs/format/identite-et-manifeste.md`, réimplémentable dans tout langage.

mod common;

use std::fs;
use std::path::PathBuf;

use tempfile::tempdir;
use vault_core::chunk::{split, split_reader};
use vault_core::manifest::{
    frame_hash, sidecar_path, ArchiveInfo, ChunkRef, ExtentRef, UnknownSection,
};
use vault_core::merkle::{merkle_root, to_hex};
use vault_core::reader::Archive;
use vault_core::{ChunkId, ChunkParams, ChunkProfile, IdentityScheme, Manifest, PackOptions};

const BLESS_ENV: &str = "VAULT_BLESS_VECTORS";

/// SplitMix64 (Steele, Lea, Flood 2014), sortie en little-endian.
fn splitmix_bytes(len: usize, seed: u64) -> Vec<u8> {
    let mut state = seed;
    let mut out = Vec::with_capacity(len + 8);
    while out.len() < len {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        out.extend_from_slice(&z.to_le_bytes());
    }
    out.truncate(len);
    out
}

/// Entrées nommées : vide, courte, longue aléatoire, et une entrée mixte dont
/// la plage de zéros force des coupes au maximum.
fn inputs() -> Vec<(&'static str, Vec<u8>)> {
    let mut mixed = splitmix_bytes(1 << 20, 3);
    mixed.extend(std::iter::repeat_n(0u8, 512 * 1024));
    mixed.extend(splitmix_bytes(1 << 20, 4));
    vec![
        ("empty", Vec::new()),
        ("abc", b"abc".to_vec()),
        ("sm1-1000", splitmix_bytes(1000, 1)),
        ("sm2-3MiB", splitmix_bytes(3 << 20, 2)),
        ("mixed", mixed),
    ]
}

fn profiles() -> Vec<(&'static str, ChunkParams)> {
    vec![
        ("default", ChunkParams::default()),
        (
            "small",
            ChunkParams {
                min: 4096,
                avg: 16384,
                max: 65536,
            },
        ),
        (
            "tiny",
            ChunkParams {
                min: 64,
                avg: 256,
                max: 1024,
            },
        ),
    ]
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn sample_manifest() -> Manifest {
    let chunks: Vec<ChunkRef> = (0..4u32)
        .map(|i| ChunkRef {
            id: ChunkId::of(&splitmix_bytes(100 + i as usize, u64::from(i))),
            clear_len: 100 + i,
        })
        .collect();
    Manifest {
        archive: ArchiveInfo {
            root: *ChunkId::of(b"racine").as_bytes(),
            format_version: 1,
            chunk_count: 4,
            file_count: 1,
            data_len: 406,
        },
        profile: ChunkProfile::fastcdc2020(ChunkParams::default()),
        frame_hashes: Some(chunks.iter().map(|c| frame_hash(c.id.as_bytes())).collect()),
        chunks,
        parents: vec![*ChunkId::of(b"parent").as_bytes()],
        extents: vec![ExtentRef {
            first_chunk: 0,
            chunk_count: 4,
            stored_offset: 64,
            stored_len: 300,
            codec: 1,
        }],
        // Sans section CODEC : le vecteur `manifest.sample` reste celui de TV-RD-003.
        codec: None,
        signature: Some(b"reserve".to_vec()),
        unknown: vec![UnknownSection {
            kind: 0x0100,
            flags: 0,
            payload: b"extension".to_vec(),
        }],
    }
}

/// Calcule tous les vecteurs, dans un ordre stable.
fn compute() -> Vec<String> {
    let mut lines = Vec::new();
    let inputs = inputs();
    for (name, data) in &inputs {
        lines.push(format!(
            "id.v1.{name} {}",
            IdentityScheme::Blake3Clear.chunk_id(data)
        ));
        lines.push(format!(
            "id.v2.{name} {}",
            IdentityScheme::Blake3DerivedV2.chunk_id(data)
        ));
    }
    for (pname, params) in profiles() {
        for (name, data) in &inputs {
            if *name == "empty" || *name == "abc" {
                continue;
            }
            let cuts = split(data, params);
            // Flux et tampon doivent couper au même endroit (L-001).
            let streamed: Vec<usize> = split_reader(&data[..], params)
                .map(|c| c.unwrap().len())
                .collect();
            let lens: Vec<usize> = cuts.iter().map(|r| r.len()).collect();
            assert_eq!(streamed, lens, "flux ≠ tampon pour {pname}/{name}");
            let mut packed = Vec::with_capacity(lens.len() * 4);
            for l in &lens {
                packed.extend_from_slice(&(*l as u32).to_le_bytes());
            }
            let ids: Vec<_> = cuts
                .iter()
                .map(|r| *ChunkId::of(&data[r.clone()]).as_bytes())
                .collect();
            let first: Vec<String> = lens.iter().take(4).map(|l| l.to_string()).collect();
            lines.push(format!(
                "cdc.{pname}.{name} n={} first={} lens={} root={}",
                lens.len(),
                first.join(","),
                &blake3::hash(&packed).to_hex()[..32],
                to_hex(&merkle_root(&ids)),
            ));
        }
    }
    for (pname, params) in profiles() {
        let p = ChunkProfile::fastcdc2020(params);
        lines.push(format!(
            "profile.{pname} enc={} id={}",
            hex(&p.encode()),
            p.id()
        ));
    }
    let bytes = sample_manifest().encode().unwrap();
    lines.push(format!(
        "manifest.sample len={} blake3={}",
        bytes.len(),
        blake3::hash(&bytes).to_hex()
    ));
    lines.push(format!(
        "archive.fixture root={}",
        to_hex(&packed_fixture_root())
    ));
    lines
}

/// Racine d'une petite archive empaquetée : indépendante du codec, elle ne
/// dépend que des contenus clairs et des chemins normalisés.
fn packed_fixture_root() -> [u8; 32] {
    let tmp = tempdir().unwrap();
    let src = tmp.path().join("src");
    for (rel, data) in [
        ("a.bin", splitmix_bytes(300_000, 7)),
        ("dossier/b.txt", b"ligne\n".repeat(20_000)),
        ("vide", Vec::new()),
    ] {
        let p = src.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, data).unwrap();
    }
    let (path, _) = common::pack_with(&src, "f.tholos", &PackOptions::default());
    *Archive::open(&path).unwrap().archive_root()
}

fn vectors_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/vectors/identity-v1.txt")
}

#[test]
fn identity_vectors_are_stable_across_platforms() {
    let computed = compute();
    let path = vectors_path();
    if std::env::var_os(BLESS_ENV).is_some_and(|v| v == "1") {
        let mut out = String::from(
            "# Vecteurs tholosvault : identités v1/v2, FastCDC 2020, profils, manifeste.\n\
             # Générés par tests/identity_vectors.rs ; spécification :\n\
             # docs/format/identite-et-manifeste.md. Ne pas modifier à la main.\n",
        );
        for l in &computed {
            out.push_str(l);
            out.push('\n');
        }
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, out).unwrap();
        return;
    }
    let stored = fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "{} illisible ({e}) ; régénérer avec {BLESS_ENV}=1",
            path.display()
        )
    });
    let expected: Vec<&str> = stored
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    let diffs: Vec<String> = expected
        .iter()
        .zip(&computed)
        .filter(|(e, c)| **e != c.as_str())
        .map(|(e, c)| format!("  attendu : {e}\n  calculé : {c}"))
        .collect();
    assert!(
        diffs.is_empty() && expected.len() == computed.len(),
        "vecteurs divergents ({} attendus, {} calculés) :\n{}",
        expected.len(),
        computed.len(),
        diffs.join("\n")
    );
}

#[test]
fn chunk_index_holds_v1_identities() {
    let tmp = tempdir().unwrap();
    let src = tmp.path().join("src");
    common::fixture(&src);
    let (path, _) = common::pack(&src, "x.tholos");
    let a = Archive::open(&path).unwrap();
    for (i, c) in a.chunks().iter().enumerate() {
        let clear = a.read_chunk(i as u32).unwrap();
        assert_eq!(ChunkId::of(&clear).as_bytes(), &c.hash, "morceau {i}");
    }
}

#[test]
fn sidecar_round_trip_on_real_archive() {
    let tmp = tempdir().unwrap();
    let src = tmp.path().join("src");
    common::fixture(&src);
    let (path, _) = common::pack(&src, "x.tholos");
    let a = Archive::open(&path).unwrap();
    let m = Manifest::from_archive(&a).unwrap();
    assert_eq!(m.profile, ChunkProfile::fastcdc2020(ChunkParams::default()));
    let side = sidecar_path(&path);
    fs::write(&side, m.encode().unwrap()).unwrap();
    let back = Manifest::decode(&fs::read(&side).unwrap()).unwrap();
    assert_eq!(back, m);
    back.check_against(&a).unwrap();

    // Un manifeste d'une autre archive est refusé.
    let other_src = tmp.path().join("autre");
    fs::create_dir_all(&other_src).unwrap();
    fs::write(other_src.join("f"), b"autre contenu").unwrap();
    let (other, _) = common::pack(&other_src, "y.tholos");
    let b = Archive::open(&other).unwrap();
    assert!(back.check_against(&b).is_err());

    // Un hachage de frame altéré est détecté.
    let mut bad = m.clone();
    bad.frame_hashes.as_mut().unwrap()[0][0] ^= 1;
    assert!(bad.check_against(&a).is_err());
}
