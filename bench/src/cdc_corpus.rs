//! Corpus CDC versionné, déterministe, indépendant du chunker testé.

use std::fs;
use std::path::Path;

use anyhow::{bail, Result};
use serde_json::{json, Value};

use crate::corpus::{self, Files};
use crate::prng::Xorshift;

const KINDS: [&str; 7] = [
    "zero",
    "constant",
    "period17",
    "period4096",
    "low4",
    "random",
    "mixed",
];
const SEEDS: [u64; 3] = [11, 23, 37];
const EDIT: usize = 127;
const MOVE: usize = 4096;

fn base(kind: &str, seed: u64, len: usize) -> Result<Vec<u8>> {
    let mut rng = Xorshift::new(seed);
    let mut data = vec![0; len];
    match kind {
        "zero" => {}
        "constant" => data.fill(0xaa),
        "period17" | "period4096" => {
            let period = if kind == "period17" { 17 } else { 4096 };
            let mut motif = vec![0; period];
            rng.fill(&mut motif);
            for (i, byte) in data.iter_mut().enumerate() {
                *byte = motif[i % period];
            }
        }
        "low4" => {
            for byte in &mut data {
                *byte = rng.below(4) as u8;
            }
        }
        "random" => rng.fill(&mut data),
        "mixed" => {
            for (i, region) in data.chunks_mut(64 * 1024).enumerate() {
                if i.is_multiple_of(2) {
                    region.fill(0);
                } else {
                    rng.fill(region);
                }
            }
        }
        _ => bail!("catégorie CDC inconnue : {kind}"),
    }
    Ok(data)
}

fn case(kind: &str, seed: u64, len: usize) -> Result<(Files, Value)> {
    if len < 64 * 1024 {
        bail!("corpus CDC trop petit");
    }
    let source = base(kind, seed, len)?;
    let at = len / 3 + (seed % 61) as usize;
    let from = len / 4 + 19;
    let to = len / 4 * 3 + 13;
    let target_after_removal = to - MOVE;

    let mut inserted = Vec::with_capacity(len + EDIT);
    let mut extra = [0; EDIT];
    Xorshift::new(seed ^ 0x4344_4301).fill(&mut extra);
    inserted.extend_from_slice(&source[..at]);
    inserted.extend_from_slice(&extra);
    inserted.extend_from_slice(&source[at..]);

    let mut deleted = Vec::with_capacity(len - EDIT);
    deleted.extend_from_slice(&source[..at]);
    deleted.extend_from_slice(&source[at + EDIT..]);

    let mut moved = Vec::with_capacity(len);
    moved.extend_from_slice(&source[..from]);
    moved.extend_from_slice(&source[from + MOVE..to]);
    moved.extend_from_slice(&source[from..from + MOVE]);
    moved.extend_from_slice(&source[to..]);

    let files = vec![
        ("base.bin".into(), source),
        ("insert.bin".into(), inserted),
        ("delete.bin".into(), deleted),
        ("move.bin".into(), moved),
    ];
    let manifest = json!({
        "kind": kind,
        "seed": seed,
        "base_bytes": len,
        "coordinate_system": "zero-based byte offsets in base",
        "edits": {
            "insert.bin": {"at": at, "bytes": EDIT},
            "delete.bin": {"at": at, "bytes": EDIT},
            "move.bin": {
                "from": from,
                "to_base": to,
                "to_after_removal": target_after_removal,
                "bytes": MOVE
            }
        },
        "files": files.iter().map(|(name, data)| {
            json!({
                "path": name,
                "bytes": data.len(),
                "blake3": blake3::hash(data).to_hex().to_string()
            })
        }).collect::<Vec<_>>()
    });
    Ok((files, manifest))
}

pub fn generate(root: &Path, profile: &str) -> Result<()> {
    let (len, seeds) = match profile {
        "ci" => (1 << 20, &SEEDS[..2]),
        "full" => (8 << 20, &SEEDS[..]),
        "matched" => (2 << 20, &[61301u64, 61302, 61311, 61312][..]),
        _ => bail!("profil CDC inconnu : {profile}"),
    };
    let root = root.join("cdc-v1").join(profile);
    fs::create_dir_all(&root)?;
    let mut cases = Vec::new();
    for kind in KINDS {
        for &seed in seeds {
            let id = format!("{kind}-{seed}");
            let (files, mut metadata) = case(kind, seed, len)?;
            let (_, digest) = corpus::materialize(&root, &id, &files)?;
            metadata["directory"] = json!(id);
            metadata["corpus_digest"] = json!(digest);
            cases.push(metadata);
        }
    }
    let manifest = json!({
        "schema": "tholos-cdc-corpus/1",
        "profile": profile,
        "cases": cases
    });
    let mut temp = tempfile::NamedTempFile::new_in(&root)?;
    serde_json::to_writer_pretty(temp.as_file_mut(), &manifest)?;
    temp.as_file_mut().sync_all()?;
    temp.persist(root.join("manifest.json"))?;
    println!("Corpus CDC : {}", root.join("manifest.json").display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_seeded() {
        for kind in KINDS {
            let (a, am) = case(kind, 11, 65536).unwrap();
            let (b, bm) = case(kind, 11, 65536).unwrap();
            assert_eq!(a, b);
            assert_eq!(am, bm);
        }
        assert_ne!(
            base("random", 11, 65536).unwrap(),
            base("random", 23, 65536).unwrap()
        );
    }

    #[test]
    fn categories_have_declared_structure() {
        assert!(base("zero", 11, 65536).unwrap().iter().all(|&b| b == 0));
        let low = base("low4", 11, 65536).unwrap();
        assert!(low.iter().all(|&b| b < 4));
        for (kind, period) in [("period17", 17), ("period4096", 4096)] {
            let data = base(kind, 11, 65536).unwrap();
            assert_eq!(data[period..], data[..data.len() - period]);
        }
    }

    #[test]
    fn edits_are_independent_and_reversible() {
        let (files, m) = case("random", 11, 65536).unwrap();
        let base = &files[0].1;
        let at = m["edits"]["insert.bin"]["at"].as_u64().unwrap() as usize;
        let mut inserted = files[1].1.clone();
        drop(inserted.drain(at..at + EDIT));
        assert_eq!(&inserted, base);
        let mut deleted = files[2].1.clone();
        drop(deleted.splice(at..at, base[at..at + EDIT].iter().copied()));
        assert_eq!(&deleted, base);
        let from = m["edits"]["move.bin"]["from"].as_u64().unwrap() as usize;
        let to = m["edits"]["move.bin"]["to_after_removal"].as_u64().unwrap() as usize;
        let mut moved = files[3].1.clone();
        let block: Vec<_> = moved.drain(to..to + MOVE).collect();
        drop(moved.splice(from..from, block));
        assert_eq!(&moved, base);
    }
}
