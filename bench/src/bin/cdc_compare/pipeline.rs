//! Banc expérimental : segmentation séquentielle, traitement parallèle ordonné.
use super::{ranked_stream, read_entry, ChunkParams, Manifest};
use anyhow::{bail, Context, Result};
use serde::Serialize;
use serde_json::json;
use std::fs::{self, File};
use std::hint::black_box;
use std::io::Write;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Instant;

const WORKERS: [usize; 4] = [0, 1, 2, 4];
const REPEATS: usize = 3;
const FIXTURE_BYTES: usize = 16 << 20;
const LEVEL: i32 = 3;

#[derive(Clone, Copy)]
pub(super) enum Method {
    Fast,
    Ranked,
}

impl Method {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Fast => "fastcdc-production",
            Self::Ranked => "r4-optimized",
        }
    }
}

pub(super) fn scan(
    path: &Path,
    method: Method,
    mut emit: impl FnMut(u64, &[u8]) -> Result<()>,
) -> Result<()> {
    let source = File::open(path)?;
    let p = ChunkParams::default();
    match method {
        Method::Fast => {
            let mut offset = 0u64;
            for piece in vault_core::chunk::split_reader(source, p) {
                let piece = piece?;
                emit(offset, &piece)?;
                offset = offset.checked_add(piece.len() as u64).context("offset")?;
            }
        }
        Method::Ranked => {
            ranked_stream(source, p, true, emit)?;
        }
    }
    Ok(())
}

struct Job {
    offset: u64,
    data: Vec<u8>,
}

struct Frame {
    offset: u64,
    len: usize,
    hash: blake3::Hash,
    compressed: Vec<u8>,
}

fn encode(job: Job) -> Result<Frame> {
    Ok(Frame {
        offset: job.offset,
        len: job.data.len(),
        hash: blake3::hash(&job.data),
        compressed: zstd::bulk::compress(&job.data, LEVEL)?,
    })
}

#[derive(Default)]
struct State {
    bytes: u64,
    chunks: u64,
    compressed_bytes: u64,
    max_pending: usize,
    max_frame_bytes: usize,
    boundaries: blake3::Hasher,
    frames: blake3::Hasher,
    reconstructed: blake3::Hasher,
}

impl State {
    fn boundary(&mut self, offset: u64, len: usize) -> Result<()> {
        if offset != self.bytes || len == 0 {
            bail!("ordre ou longueur de chunk incorrect");
        }
        self.bytes = self.bytes.checked_add(len as u64).context("offset")?;
        self.chunks += 1;
        self.boundaries.update(&self.bytes.to_le_bytes());
        Ok(())
    }

    fn frame(&mut self, frame: Frame, verify: bool) -> Result<()> {
        self.boundary(frame.offset, frame.len)?;
        self.compressed_bytes += frame.compressed.len() as u64;
        self.max_frame_bytes = self.max_frame_bytes.max(frame.compressed.len());
        self.frames.update(&frame.offset.to_le_bytes());
        self.frames.update(&(frame.len as u64).to_le_bytes());
        self.frames.update(frame.hash.as_bytes());
        self.frames
            .update(&(frame.compressed.len() as u64).to_le_bytes());
        self.frames.update(&frame.compressed);
        if verify {
            let raw = zstd::bulk::decompress(&frame.compressed, frame.len)?;
            if raw.len() != frame.len || blake3::hash(&raw) != frame.hash {
                bail!("frame non conforme");
            }
            self.reconstructed.update(&raw);
        }
        Ok(())
    }

    fn finish(self, workers: usize, verify: bool) -> Outcome {
        Outcome {
            bytes: self.bytes,
            chunks: self.chunks,
            boundary_digest: self.boundaries.finalize().to_hex().to_string(),
            frame_digest: (workers != 0).then(|| self.frames.finalize().to_hex().to_string()),
            reconstructed: verify.then(|| self.reconstructed.finalize().to_hex().to_string()),
            compressed_bytes: self.compressed_bytes,
            max_pending: self.max_pending,
            max_frame_bytes: self.max_frame_bytes,
        }
    }
}

#[derive(Serialize, Debug, PartialEq, Eq)]
struct Outcome {
    bytes: u64,
    chunks: u64,
    boundary_digest: String,
    frame_digest: Option<String>,
    reconstructed: Option<String>,
    compressed_bytes: u64,
    max_pending: usize,
    max_frame_bytes: usize,
}

fn drain(
    receivers: &[Receiver<Result<Frame>>],
    pending: usize,
    state: &mut State,
    verify: bool,
) -> Result<()> {
    for i in 0..pending {
        let frame = receivers[i % receivers.len()].recv()??;
        state.frame(frame, verify)?;
    }
    Ok(())
}

fn execute(path: &Path, method: Method, workers: usize, verify: bool) -> Result<Outcome> {
    let mut state = State::default();
    if workers == 0 {
        scan(path, method, |offset, piece| {
            black_box(piece);
            state.boundary(offset, piece.len())
        })?;
        return Ok(state.finish(workers, false));
    }
    // Chaque worker reçoit au plus deux tâches par lot. Chaque file de
    // résultats peut contenir ces deux réponses : pas de cycle d'attente.
    thread::scope(|scope| -> Result<()> {
        let mut senders = Vec::new();
        let mut receivers = Vec::new();
        for _ in 0..workers {
            let (tx, rx) = mpsc::sync_channel::<Job>(2);
            let (result_tx, result_rx) = mpsc::sync_channel::<Result<Frame>>(2);
            scope.spawn(move || {
                while let Ok(job) = rx.recv() {
                    if result_tx.send(encode(job)).is_err() {
                        break;
                    }
                }
            });
            senders.push(tx);
            receivers.push(result_rx);
        }
        let mut pending = 0;
        scan(path, method, |offset, piece| {
            let job = Job {
                offset,
                data: piece.to_vec(),
            };
            senders[pending % workers]
                .send(job)
                .map_err(|_| anyhow::anyhow!("worker arrêté"))?;
            pending += 1;
            state.max_pending = state.max_pending.max(pending);
            if pending == 2 * workers {
                drain(&receivers, pending, &mut state, verify)?;
                pending = 0;
            }
            Ok(())
        })?;
        drain(&receivers, pending, &mut state, verify)?;
        Ok(())
    })?;
    Ok(state.finish(workers, verify))
}

fn same(a: &Outcome, b: &Outcome) -> bool {
    a.bytes == b.bytes
        && a.chunks == b.chunks
        && a.boundary_digest == b.boundary_digest
        && a.frame_digest == b.frame_digest
        && a.compressed_bytes == b.compressed_bytes
}

fn measure(path: &Path, source_digest: &str) -> Result<serde_json::Value> {
    let configurations: Vec<_> = [Method::Fast, Method::Ranked]
        .into_iter()
        .flat_map(|method| WORKERS.map(|workers| (method, workers)))
        .collect();
    let mut checked = Vec::new();
    for &(method, workers) in &configurations {
        let result = execute(path, method, workers, workers != 0)?;
        if result.bytes != FIXTURE_BYTES as u64 {
            bail!("taille de source incorrecte");
        }
        if workers != 0 && result.reconstructed.as_deref() != Some(source_digest) {
            bail!("reconstruction non conforme");
        }
        checked.push(result);
    }
    for group in checked.chunks_exact(4) {
        for result in &group[1..] {
            if result.boundary_digest != group[0].boundary_digest
                || result.chunks != group[0].chunks
                || !same(result, &group[1])
            {
                bail!("résultat dépendant du nombre de workers");
            }
        }
    }
    let mut samples = vec![Vec::new(); configurations.len()];
    for round in 0..REPEATS {
        for j in 0..configurations.len() {
            let k = (j + round) % configurations.len();
            let (method, workers) = configurations[k];
            let t = Instant::now();
            let result = execute(path, method, workers, false)?;
            let elapsed = t.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
            if !same(&result, &checked[k]) {
                bail!("résultat de mesure différent de la validation");
            }
            samples[k].push(elapsed);
        }
    }
    let rows: Vec<_> = configurations
        .iter()
        .zip(checked)
        .zip(samples)
        .map(|((&(method, workers), outcome), times)| {
            json!({
                "method": method.name(),
                "workers": workers,
                "outcome": outcome,
                "elapsed_ns_raw": times,
            })
        })
        .collect();
    Ok(json!(rows))
}

pub(super) fn run(manifest_path: &Path, out: &Path) -> Result<()> {
    let manifest_raw = fs::read(manifest_path)?;
    let manifest: Manifest = serde_json::from_slice(&manifest_raw)?;
    if manifest.schema != "tholos-cdc-corpus/1" || manifest.profile != "ci" {
        bail!("corpus CI attendu");
    }
    let root = manifest_path.parent().context("répertoire du manifeste")?;
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("pipeline.bin");
    let mut rows = Vec::new();
    for kind in [
        "zero",
        "constant",
        "period17",
        "period4096",
        "low4",
        "random",
        "mixed",
    ] {
        let case = manifest
            .cases
            .iter()
            .find(|c| c.kind == kind && c.seed == 11)
            .context("cas manquant")?;
        let entry = case
            .files
            .iter()
            .find(|f| f.path == "base.bin")
            .context("base manquante")?;
        let base = read_entry(&root.join(&case.directory), entry)?;
        if base.len() != 1 << 20 {
            bail!("taille de base inattendue");
        }
        let mut hash = blake3::Hasher::new();
        {
            let mut file = File::create(&path)?;
            for _ in 0..FIXTURE_BYTES / base.len() {
                file.write_all(&base)?;
                hash.update(&base);
            }
            file.flush()?;
        }
        let digest = hash.finalize().to_hex().to_string();
        rows.push(json!({
            "kind": kind,
            "source_blake3": digest,
            "base_blake3": entry.blake3,
            "methods": measure(&path, &digest)?,
        }));
    }
    let report = json!({
        "schema": "tholos-stream-pipeline/1",
        "manifest_blake3": blake3::hash(&manifest_raw).to_hex().to_string(),
        "commit": std::env::var("GITHUB_SHA").ok(),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "backend": super::ranked_backend(),
        "available_parallelism": thread::available_parallelism().ok().map(|n| n.get()),
        "fixture_bytes": FIXTURE_BYTES,
        "max_chunk_bytes": ChunkParams::default().max,
        "level": LEVEL,
        "repetitions": REPEATS,
        "cache_policy": "warm file; no cache flush; includes thread creation and joins",
        "cases": rows,
    });
    fs::write(out, serde_json::to_string_pretty(&report)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_pipeline_matches_across_worker_counts() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("input.bin");
        for data in [
            vec![],
            vec![0; 524289],
            (0..524289).map(|i| (i % 17) as u8).collect(),
        ] {
            fs::write(&path, &data).unwrap();
            let hash = blake3::hash(&data).to_hex().to_string();
            for method in [Method::Fast, Method::Ranked] {
                let reference = execute(&path, method, 1, true).unwrap();
                assert_eq!(reference.reconstructed.as_deref(), Some(hash.as_str()));
                for workers in [2, 4] {
                    let result = execute(&path, method, workers, true).unwrap();
                    assert!(same(&reference, &result));
                    assert_eq!(result.reconstructed, reference.reconstructed);
                    assert!(result.max_pending <= 2 * workers);
                }
            }
        }
    }
}
