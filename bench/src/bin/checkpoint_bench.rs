//! Mesure isolée des positions, sans modification de vault-core.
use std::fs;
use std::hint::black_box;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{bail, Context, Result};
use clap::Parser;
use serde_json::{json, Value};
use vault_core::reader::ChunkEntry;
use vault_core::{pack_dir, Archive, PackOptions};

const STEPS: [usize; 6] = [1, 16, 32, 64, 128, 256];
const REPEATS: usize = 3;
const QUERIES: usize = 4096;

#[derive(Parser)]
struct Args {
    #[arg(long)]
    source: PathBuf,
    #[arg(long)]
    out: PathBuf,
}

struct Index {
    step: usize,
    starts: Vec<u64>,
    size: u64,
}

impl Index {
    fn build(refs: &[u32], chunks: &[ChunkEntry], step: usize) -> Result<Self> {
        if step == 0 {
            bail!("pas nul");
        }
        let mut starts = Vec::with_capacity(refs.len().div_ceil(step));
        let mut size = 0u64;
        for (i, &id) in refs.iter().enumerate() {
            if i % step == 0 {
                starts.push(size);
            }
            let len = chunks.get(id as usize).context("indice invalide")?.len;
            if len == 0 {
                bail!("longueur nulle");
            }
            size = size
                .checked_add(u64::from(len))
                .context("taille excessive")?;
        }
        Ok(Self {
            step,
            starts,
            size,
        })
    }

    fn locate(&self, refs: &[u32], chunks: &[ChunkEntry], offset: u64) -> Option<(usize, u64)> {
        if offset >= self.size {
            return None;
        }
        let p = self.starts.partition_point(|&s| s <= offset) - 1;
        if self.step == 1 {
            return Some((p, self.starts[p]));
        }
        let begin = p * self.step;
        let mut pos = self.starts[p];
        for (i, &id) in refs.iter().enumerate().skip(begin).take(self.step) {
            let end = pos + u64::from(chunks[id as usize].len);
            if offset < end {
                return Some((i, pos));
            }
            pos = end;
        }
        unreachable!("index construit sur des références immuables")
    }

    fn span(&self, refs: &[u32], chunks: &[ChunkEntry], offset: u64, len: u64) -> Range<usize> {
        if len == 0 || offset >= self.size {
            return 0..0;
        }
        let end = offset.saturating_add(len).min(self.size);
        let first = self.locate(refs, chunks, offset).unwrap().0;
        let last = self.locate(refs, chunks, end - 1).unwrap().0;
        first..last + 1
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn percentile(samples: &[u64], numerator: usize) -> u64 {
    samples[(samples.len() * numerator).div_ceil(100) - 1]
}

fn ns(start: Instant) -> u64 {
    start.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64
}

fn trace(
    kind: &str,
    direct: &Index,
    refs: &[u32],
    chunks: &[ChunkEntry],
    rng: &mut Rng,
) -> Vec<u64> {
    (0..QUERIES)
        .map(|i| match kind {
            "bytes" => rng.below(direct.size),
            "indices" => {
                let j = rng.below(refs.len() as u64) as usize;
                direct.starts[j] + rng.below(u64::from(chunks[refs[j] as usize].len))
            }
            _ => ((u128::from(direct.size) * i as u128) / QUERIES as u128) as u64,
        })
        .collect()
}

fn validate(direct: &Index, idx: &Index, refs: &[u32], chunks: &[ChunkEntry]) -> Result<()> {
    // Exhaustif jusqu'à 64 K références ; échantillonnage régulier au-delà.
    let stride = direct.starts.len().div_ceil(65536).max(1);
    for (i, &pos) in direct.starts.iter().enumerate().step_by(stride) {
        let end = pos + u64::from(chunks[refs[i] as usize].len);
        for q in [pos, end - 1] {
            if idx.locate(refs, chunks, q) != Some((i, pos)) {
                bail!("localisation incorrecte");
            }
        }
        for len in [0, 1, 4096, u64::MAX] {
            if idx.span(refs, chunks, pos, len) != direct.span(refs, chunks, pos, len) {
                bail!("plage incorrecte");
            }
        }
    }
    if idx.locate(refs, chunks, direct.size).is_some() {
        bail!("EOF incorrect");
    }
    Ok(())
}

fn measure(name: &str, refs: &[u32], chunks: &[ChunkEntry], rng: &mut Rng) -> Result<Value> {
    let direct = Index::build(refs, chunks, 1)?;
    let mut indexes = Vec::new();
    let mut builds = Vec::new();
    for step in STEPS {
        let mut times = Vec::new();
        for _ in 0..REPEATS {
            let t = Instant::now();
            let index = Index::build(black_box(refs), black_box(chunks), step)?;
            black_box(&index);
            times.push(ns(t));
        }
        let idx = Index::build(refs, chunks, step)?;
        validate(&direct, &idx, refs, chunks)?;
        builds.push(json!({
            "step": step,
            "buffer_bytes": idx.starts.capacity() * std::mem::size_of::<u64>(),
            "build_ns_raw": times,
        }));
        indexes.push(idx);
    }

    let mut traces = Vec::new();
    for kind in ["bytes", "indices", "sequential"] {
        let queries = trace(kind, &direct, refs, chunks, rng);
        let expected: Vec<_> = queries
            .iter()
            .map(|&q| direct.locate(refs, chunks, q))
            .collect();
        let mut all_samples = vec![Vec::new(); indexes.len()];
        let mut batches = vec![Vec::new(); indexes.len()];
        for round in 0..REPEATS {
            for j in 0..indexes.len() {
                let k = (j + round) % indexes.len();
                let idx = &indexes[k];
                for (&q, &want) in queries.iter().zip(&expected) {
                    if black_box(idx.locate(refs, chunks, q)) != want {
                        bail!("trace incorrecte");
                    }
                }
                let mut samples = Vec::with_capacity(queries.len());
                for &q in &queries {
                    let t = Instant::now();
                    let _ = black_box(idx.locate(black_box(refs), black_box(chunks), black_box(q)));
                    samples.push(ns(t));
                }
                all_samples[k].extend(samples);
                let t = Instant::now();
                for &q in &queries {
                    let _ = black_box(idx.locate(black_box(refs), black_box(chunks), black_box(q)));
                }
                batches[k].push(ns(t));
            }
        }
        let mut methods = Vec::new();
        for (i, step) in STEPS.iter().enumerate() {
            let mut sorted = all_samples[i].clone();
            sorted.sort_unstable();
            methods.push(json!({
                "step": step,
                "p50_ns": percentile(&sorted, 50),
                "p95_ns": percentile(&sorted, 95),
                "p99_ns": percentile(&sorted, 99),
                "query_ns_raw": all_samples[i],
                "batch_ns_raw": batches[i],
            }));
        }
        traces.push(json!({"trace": kind, "queries": queries.len(), "methods": methods}));
    }
    Ok(json!({
        "name": name,
        "refs": refs.len(),
        "unique_table_entries": chunks.len(),
        "logical_bytes": direct.size,
        "builds": builds,
        "traces": traces,
    }))
}

fn fixture(kind: &str, n: usize, rng: &mut Rng) -> (Vec<u32>, Vec<ChunkEntry>) {
    let unique = 16384usize.min(n);
    let chunks = (0..unique)
        .map(|i| {
            let len = match kind {
                "constant" => 131072,
                "mixed" if i % 2 == 0 => 1024 + rng.below(7169) as u32,
                "outliers" if i % 1024 != 0 => 1,
                "outliers" => 262144,
                _ => 65536 + rng.below(196609) as u32,
            };
            ChunkEntry {
                offset: 0,
                compressed_len: 0,
                len,
                hash: [0; 32],
            }
        })
        .collect();
    let refs = (0..n).map(|_| rng.below(unique as u64) as u32).collect();
    (refs, chunks)
}

fn check_archive(source: &Path) -> Result<Value> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("position.tholos");
    pack_dir(source, &path, &PackOptions::default())?;
    let archive = Archive::open(&path)?;
    if !archive.verify().is_ok() {
        bail!("archive non conforme");
    }
    let mut checks = 0u64;
    for (file, f) in archive.files().iter().enumerate() {
        for step in STEPS {
            let idx = Index::build(&f.chunks, archive.chunks(), step)?;
            if idx.size != f.size {
                bail!("taille différente de l'archive");
            }
            let direct = Index::build(&f.chunks, archive.chunks(), 1)?;
            for offset in direct.starts.iter().copied().chain([f.size, u64::MAX]) {
                for len in [0, 1, 4096, usize::MAX] {
                    let span = idx.span(&f.chunks, archive.chunks(), offset, len as u64);
                    if span != archive.chunk_span(file, offset, len)? {
                        bail!("divergence avec Archive::chunk_span");
                    }
                    checks += 1;
                }
            }
        }
    }
    Ok(json!({"files": archive.files().len(), "checks": checks}))
}

fn main() -> Result<()> {
    let args = Args::parse();
    let actual = check_archive(&args.source)?;
    let mut rng = Rng(61103);
    let mut cases = Vec::new();
    for n in [65536, 1048576] {
        for kind in ["constant", "uniform", "mixed", "outliers"] {
            let (refs, chunks) = fixture(kind, n, &mut rng);
            cases.push(measure(kind, &refs, &chunks, &mut rng)?);
        }
    }
    let timer: Vec<_> = (0..QUERIES).map(|_| ns(Instant::now())).collect();
    let report = json!({
        "schema": "tholos-checkpoint-native/1",
        "seed": 61103,
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "commit": std::env::var("GITHUB_SHA").ok(),
        "repeats": REPEATS,
        "queries_per_trace": QUERIES,
        "archive_span_validation": actual,
        "timer_ns_raw": timer,
        "cache_policy": "warm; no explicit cache flush",
        "cases": cases,
    });
    fs::write(args.out, serde_json::to_string(&report)?)?;
    println!(
        "Native checkpoints: {} cases; archive validation {}",
        cases.len(),
        actual
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_boundaries_and_empty() {
        let mut rng = Rng(61103);
        let (refs, chunks) = fixture("mixed", 1025, &mut rng);
        let direct = Index::build(&refs, &chunks, 1).unwrap();
        for step in STEPS {
            let idx = Index::build(&refs, &chunks, step).unwrap();
            validate(&direct, &idx, &refs, &chunks).unwrap();
        }
        let empty = Index::build(&[], &[], 16).unwrap();
        assert_eq!(empty.locate(&[], &[], 0), None);
        assert_eq!(empty.span(&[], &[], 0, u64::MAX), 0..0);
        assert!(Index::build(&[0], &[], 16).is_err());
        assert!(Index::build(&[], &[], 0).is_err());
    }
}
