//! H-CDC-B : choix de transfert par chunk logique, sans mutation du format.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::Parser;
use serde::Deserialize;
use serde_json::{json, Value};
use vault_core::chunk::{split, ChunkParams};

const FINE_KIB: [u32; 3] = [8, 16, 32];
const WEIGHTS: [u64; 3] = [0, 1, 8];
const FRAME_BYTES: u64 = 48;
const CHILD_REF_BYTES: u64 = 36;
const INDEX_ENTRY_BYTES: u64 = 48;
type Key = ([u8; 32], usize);
type Index<'a> = BTreeMap<Key, Child<'a>>;

#[derive(Parser)]
struct Args {
    #[arg(long)]
    manifest: PathBuf,
    #[arg(long)]
    out: PathBuf,
}

#[derive(Deserialize)]
struct Manifest {
    schema: String,
    profile: String,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    directory: String,
    files: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    path: String,
    bytes: usize,
    blake3: String,
}

#[derive(Clone, Copy)]
struct Child<'a> {
    bytes: &'a [u8],
    parent: Key,
}

#[derive(Default, Clone, Copy)]
struct Cost {
    wire: u64,
    decode: u64,
    requests: u64,
    recipes: u64,
    reused: u64,
}

impl Cost {
    fn score(self, weight: u64) -> u64 {
        // J en huitièmes d'octet équivalent ; pas de flottants.
        8 * self.wire + weight * self.decode
    }

    fn add(&mut self, other: Self) {
        self.wire += other.wire;
        self.decode += other.decode;
        self.requests += other.requests;
        self.recipes += other.recipes;
        self.reused += other.reused;
    }

    fn report(self, weight: u64) -> Value {
        json!({
            "wire_bytes_model": self.wire,
            "base_decode_bytes_model": self.decode,
            "base_parent_reads_model": self.requests,
            "recipes": self.recipes,
            "fine_reused_bytes": self.reused,
            "score_eighths": self.score(weight)
        })
    }
}

fn key(data: &[u8]) -> Key {
    (*blake3::hash(data).as_bytes(), data.len())
}

fn fine_params(kib: u32) -> ChunkParams {
    let avg = kib * 1024;
    ChunkParams {
        min: avg / 2,
        avg,
        max: avg * 2,
    }
}

fn frame_cost(data: &[u8]) -> Result<u64> {
    Ok(zstd::bulk::compress(data, 3)?.len() as u64 + FRAME_BYTES)
}

fn index_base(base: &[u8], fine: ChunkParams) -> (BTreeSet<Key>, Index<'_>) {
    let mut coarse = BTreeSet::new();
    let mut index = BTreeMap::new();
    for r in split(base, ChunkParams::default()) {
        let parent = &base[r];
        let id = key(parent);
        if !coarse.insert(id) {
            continue;
        }
        for r in split(parent, fine) {
            let bytes = &parent[r];
            index
                .entry(key(bytes))
                .or_insert(Child { bytes, parent: id });
        }
    }
    (coarse, index)
}

fn recipe(data: &[u8], fine: ChunkParams, index: &Index<'_>) -> Result<Cost> {
    let mut cost = Cost {
        wire: FRAME_BYTES,
        recipes: 1,
        ..Cost::default()
    };
    let mut parents = BTreeSet::new();
    let mut position = 0;
    for r in split(data, fine) {
        let bytes = &data[r.clone()];
        if r.start != position {
            bail!("recette non contiguë");
        }
        position = r.end;
        cost.wire += CHILD_REF_BYTES;
        if let Some(child) = index.get(&key(bytes)) {
            if child.bytes != bytes {
                bail!("identité de sous-chunk incohérente");
            }
            cost.reused += bytes.len() as u64;
            parents.insert(child.parent);
        } else {
            // Le modèle facture chaque nouveau sous-chunk ; aucun cache implicite.
            cost.wire += frame_cost(bytes)?;
        }
    }
    if position != data.len() {
        bail!("recette incomplète");
    }
    cost.decode = parents.iter().map(|p| p.1 as u64).sum();
    cost.requests = parents.len() as u64;
    Ok(cost)
}

fn global_fine(base: &[u8], changed: &[u8], fine: ChunkParams) -> Result<Value> {
    let base_ids: BTreeSet<_> = split(base, fine)
        .into_iter()
        .map(|r| key(&base[r]))
        .collect();
    let mut seen = BTreeSet::new();
    let mut wire = 0u64;
    let mut missing = 0u64;
    let mut chunks = 0u64;
    for r in split(changed, fine) {
        let bytes = &changed[r];
        chunks += 1;
        let id = key(bytes);
        if !base_ids.contains(&id) && seen.insert(id) {
            wire += frame_cost(bytes)?;
            missing += bytes.len() as u64;
        }
    }
    Ok(json!({
        "wire_bytes_model": wire,
        "missing_unique_bytes": missing,
        "base_index_unique_entries": base_ids.len(),
        "base_index_bytes_model": base_ids.len() as u64 * INDEX_ENTRY_BYTES,
        "changed_chunk_occurrences": chunks,
        "changed_reference_bytes_model": chunks * CHILD_REF_BYTES,
        "preserves_coarse_identity": false
    }))
}

fn compare(base: &[u8], changed: &[u8], fine: ChunkParams) -> Result<Value> {
    let (coarse, index) = index_base(base, fine);
    let mut seen = BTreeSet::new();
    let mut baseline = Cost::default();
    let mut chosen = [Cost::default(); 3];
    let mut ids = Vec::new();
    let mut missing = 0u64;
    for r in split(changed, ChunkParams::default()) {
        let bytes = &changed[r];
        let id = key(bytes);
        ids.push(json!({"blake3": blake3::hash(bytes).to_hex().to_string(), "bytes": id.1}));
        if coarse.contains(&id) || !seen.insert(id) {
            continue;
        }
        missing += bytes.len() as u64;
        let whole = Cost {
            wire: frame_cost(bytes)?,
            ..Cost::default()
        };
        baseline.add(whole);
        let parts = recipe(bytes, fine, &index)?;
        for (i, weight) in WEIGHTS.iter().copied().enumerate() {
            chosen[i].add(if parts.score(weight) < whole.score(weight) {
                parts
            } else {
                whole
            });
        }
    }
    let overhead = index.len() as u64 * INDEX_ENTRY_BYTES;
    let mut policies = Vec::new();
    for (i, weight) in WEIGHTS.iter().copied().enumerate() {
        let c = chosen[i];
        if c.score(weight) > baseline.score(weight) {
            bail!("sélection dominée par le transfert entier");
        }
        policies.push(json!({
            "decode_weight_eighths": weight,
            "adaptive": c.report(weight),
            "baseline": baseline.report(weight),
            "index_overhead_bytes_model": overhead,
            "single_update_net_score_eighths":
                baseline.score(weight) as i64 - c.score(weight) as i64 - (8 * overhead) as i64
        }));
    }
    Ok(json!({
        "fine_avg": fine.avg,
        "global_fine_reference": global_fine(base, changed, fine)?,
        "base_index_unique_entries": index.len(),
        "base_index_build_scan_bytes": coarse.iter().map(|p| p.1 as u64).sum::<u64>(),
        "missing_unique_coarse_bytes": missing,
        "coarse_ids": ids,
        "policies": policies
    }))
}

fn read(root: &Path, case: &Case, name: &str) -> Result<Vec<u8>> {
    if !case
        .directory
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        || case.directory.is_empty()
    {
        bail!("répertoire invalide");
    }
    let mut entries = case.files.iter().filter(|e| e.path == name);
    let entry = entries.next().context("fichier manquant")?;
    if entries.next().is_some() || entry.bytes > 16 * 1024 * 1024 {
        bail!("entrée invalide");
    }
    let dir = root.join(&case.directory);
    let path = dir.join(name);
    if !fs::symlink_metadata(&dir)?.is_dir() || !fs::symlink_metadata(&path)?.is_file() {
        bail!("entrée non ordinaire");
    }
    let bytes = fs::read(path)?;
    if bytes.len() != entry.bytes || blake3::hash(&bytes).to_hex().as_str() != entry.blake3 {
        bail!("corpus non conforme");
    }
    Ok(bytes)
}

fn run(args: Args) -> Result<()> {
    let raw = fs::read(&args.manifest)?;
    let manifest: Manifest = serde_json::from_slice(&raw)?;
    if manifest.schema != "tholos-cdc-corpus/1" || manifest.cases.is_empty() {
        bail!("manifeste incompatible");
    }
    let root = args.manifest.parent().context("racine du corpus")?;
    let mut rows = Vec::new();
    let mut seen = BTreeSet::new();
    for case in &manifest.cases {
        if !seen.insert(&case.directory) {
            bail!("cas dupliqué");
        }
        let base = read(root, case, "base.bin")?;
        for name in ["insert.bin", "delete.bin", "move.bin"] {
            let changed = read(root, case, name)?;
            let mut candidates = Vec::new();
            for kib in FINE_KIB {
                candidates.push(compare(&base, &changed, fine_params(kib))?);
            }
            if !candidates
                .windows(2)
                .all(|w| w[0]["coarse_ids"] == w[1]["coarse_ids"])
            {
                bail!("identités grossières instables");
            }
            rows.push(json!({
                "case": case.directory,
                "variant": name,
                "candidates": candidates
            }));
        }
    }
    let report = json!({
        "schema": "tholos-cdc-hierarchy/1",
        "hypothesis": "H-CDC-B",
        "manifest_blake3": blake3::hash(&raw).to_hex().to_string(),
        "profile": manifest.profile,
        "model": {
            "frame_overhead_bytes": FRAME_BYTES,
            "child_reference_bytes": CHILD_REF_BYTES,
            "base_index_entry_bytes": INDEX_ENTRY_BYTES,
            "zstd_level": 3,
            "decode_weights_eighths": WEIGHTS,
            "cache": "none across recipes; parent deduplicated within recipe",
            "identity": "production FastCDC v2020 + BLAKE3"
        },
        "rows": rows
    });
    fs::write(&args.out, serde_json::to_string_pretty(&report)?)?;
    println!(
        "H-CDC-B: {} transitions; no production mutation",
        rows.len()
    );
    Ok(())
}

fn main() -> Result<()> {
    run(Args::parse())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_reuse_needs_no_recipe() {
        let data = vec![7; 256 * 1024];
        let result = compare(&data, &data, fine_params(8)).unwrap();
        assert_eq!(result["missing_unique_coarse_bytes"], 0);
        for p in result["policies"].as_array().unwrap() {
            assert_eq!(p["adaptive"]["wire_bytes_model"], 0);
            assert_eq!(p["adaptive"]["recipes"], 0);
        }
    }

    #[test]
    fn fine_reuse_checks_exact_content() {
        let data = vec![7; 256 * 1024];
        let (_, index) = index_base(&data, fine_params(8));
        let parent = split(&data, ChunkParams::default())
            .into_iter()
            .next()
            .unwrap();
        let cost = recipe(&data[parent.clone()], fine_params(8), &index).unwrap();
        assert_eq!(cost.reused, parent.len() as u64);
        assert!(cost.decode > 0);
    }

    #[test]
    fn selection_is_not_dominated_before_index_cost() {
        let base: Vec<u8> = (0..256 * 1024).map(|i| (i % 251) as u8).collect();
        let mut changed = base.clone();
        changed[100_000] ^= 1;
        let result = compare(&base, &changed, fine_params(16)).unwrap();
        for p in result["policies"].as_array().unwrap() {
            assert!(
                p["adaptive"]["score_eighths"].as_u64().unwrap()
                    <= p["baseline"]["score_eighths"].as_u64().unwrap()
            );
        }
    }
}
