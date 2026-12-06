//! Banc isolé : identité de production, déduplication et payload ordonné.
use super::pipeline::{scan, Method};
use super::{read_entry, Manifest};
use anyhow::{bail, Context, Result};
use serde::Serialize;
use serde_json::json;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread;
use std::time::Instant;

const LEVEL: i32 = 3;
const WORKERS: [usize; 4] = [0, 1, 2, 4];

struct Input {
    path: PathBuf,
    bytes: u64,
    hash: String,
}

struct Job {
    id: u32,
    bytes: Vec<u8>,
}

struct Frame {
    id: u32,
    bytes: Vec<u8>,
}

fn compress(job: Job) -> Result<Frame> {
    Ok(Frame {
        id: job.id,
        bytes: zstd::bulk::compress(&job.bytes, LEVEL)?,
    })
}

struct Record {
    hash: [u8; 32],
    len: usize,
    offset: u64,
    compressed: usize,
}

struct Store {
    index: HashMap<[u8; 32], u32>,
    records: Vec<Record>,
    payload: BufWriter<File>,
    recipes: BufWriter<File>,
    payload_hash: blake3::Hasher,
    recipe_hash: blake3::Hasher,
    raw_bytes: u64,
    unique_bytes: u64,
    payload_bytes: u64,
    refs: u64,
    committed: usize,
    peak_pending: usize,
}

impl Store {
    fn new(dir: &Path) -> Result<Self> {
        Ok(Self {
            index: HashMap::new(),
            records: Vec::new(),
            payload: BufWriter::new(File::create(dir.join("payload"))?),
            recipes: BufWriter::new(File::create(dir.join("recipes"))?),
            payload_hash: blake3::Hasher::new(),
            recipe_hash: blake3::Hasher::new(),
            raw_bytes: 0,
            unique_bytes: 0,
            payload_bytes: 0,
            refs: 0,
            committed: 0,
            peak_pending: 0,
        })
    }

    fn reference(&mut self, bytes: &[u8]) -> Result<Option<Job>> {
        let hash = vault_core::merkle::chunk_id(bytes);
        let mut job = None;
        let id = if let Some(&id) = self.index.get(&hash) {
            if self.records[id as usize].len != bytes.len() {
                bail!("collision de longueur");
            }
            id
        } else {
            let id = u32::try_from(self.records.len())?;
            self.records.push(Record {
                hash,
                len: bytes.len(),
                offset: 0,
                compressed: 0,
            });
            self.index.insert(hash, id);
            self.unique_bytes += bytes.len() as u64;
            job = Some(Job {
                id,
                bytes: bytes.to_vec(),
            });
            id
        };
        self.recipes.write_all(&id.to_le_bytes())?;
        self.recipe_hash.update(&id.to_le_bytes());
        self.refs += 1;
        self.raw_bytes += bytes.len() as u64;
        Ok(job)
    }

    fn commit(&mut self, frame: Frame) -> Result<()> {
        if frame.id as usize != self.committed {
            bail!("frame hors ordre");
        }
        let r = &mut self.records[self.committed];
        r.offset = self.payload_bytes;
        r.compressed = frame.bytes.len();
        self.payload.write_all(&frame.bytes)?;
        self.payload_hash.update(&frame.bytes);
        self.payload_bytes += frame.bytes.len() as u64;
        self.committed += 1;
        Ok(())
    }
}

type Sender = SyncSender<Job>;
type Response = Receiver<Result<Frame>>;

fn drain(store: &mut Store, responses: &[Response], pending: usize) -> Result<()> {
    for i in 0..pending {
        store.commit(responses[i % responses.len()].recv()??)?;
    }
    Ok(())
}

#[derive(Serialize, Debug, PartialEq, Eq)]
struct Outcome {
    raw_bytes: u64,
    unique_bytes: u64,
    payload_bytes: u64,
    refs: u64,
    unique_chunks: usize,
    peak_pending: usize,
    payload_digest: String,
    recipe_digest: String,
    index_digest: String,
    reconstructed_files: usize,
}

fn equivalent(a: &Outcome, b: &Outcome) -> bool {
    a.raw_bytes == b.raw_bytes
        && a.unique_bytes == b.unique_bytes
        && a.payload_bytes == b.payload_bytes
        && a.refs == b.refs
        && a.unique_chunks == b.unique_chunks
        && a.payload_digest == b.payload_digest
        && a.recipe_digest == b.recipe_digest
        && a.index_digest == b.index_digest
}

fn replay(dir: &Path, records: &[Record], inputs: &[Input], counts: &[u64]) -> Result<usize> {
    let mut recipe = BufReader::new(File::open(dir.join("recipes"))?);
    let mut payload = File::open(dir.join("payload"))?;
    for (input, &count) in inputs.iter().zip(counts) {
        let mut hash = blake3::Hasher::new();
        let mut bytes = 0u64;
        for _ in 0..count {
            let mut id = [0u8; 4];
            recipe.read_exact(&mut id)?;
            let r = records
                .get(u32::from_le_bytes(id) as usize)
                .context("référence inconnue")?;
            payload.seek(SeekFrom::Start(r.offset))?;
            let mut frame = vec![0; r.compressed];
            payload.read_exact(&mut frame)?;
            let decoded = zstd::bulk::decompress(&frame, r.len)?;
            if decoded.len() != r.len || vault_core::merkle::chunk_id(&decoded) != r.hash {
                bail!("chunk reconstruit invalide");
            }
            hash.update(&decoded);
            bytes += decoded.len() as u64;
        }
        if bytes != input.bytes || hash.finalize().to_hex().as_str() != input.hash {
            bail!("fichier reconstruit invalide");
        }
    }
    let mut extra = [0; 1];
    if recipe.read(&mut extra)? != 0 {
        bail!("recette excédentaire");
    }
    Ok(inputs.len())
}

fn execute(inputs: &[Input], method: Method, workers: usize, verify: bool) -> Result<Outcome> {
    let tmp = tempfile::tempdir()?;
    let mut store = Store::new(tmp.path())?;
    let mut counts = Vec::new();
    if workers == 0 {
        for input in inputs {
            let before = store.refs;
            scan(&input.path, method, |_, bytes| {
                if let Some(job) = store.reference(bytes)? {
                    store.commit(compress(job)?)?;
                }
                Ok(())
            })?;
            counts.push(store.refs - before);
        }
    } else {
        thread::scope(|scope| -> Result<()> {
            let mut senders: Vec<Sender> = Vec::new();
            let mut responses: Vec<Response> = Vec::new();
            for _ in 0..workers {
                let (tx, rx) = mpsc::sync_channel::<Job>(2);
                let (rtx, rrx) = mpsc::sync_channel::<Result<Frame>>(2);
                scope.spawn(move || {
                    while let Ok(job) = rx.recv() {
                        if rtx.send(compress(job)).is_err() {
                            break;
                        }
                    }
                });
                senders.push(tx);
                responses.push(rrx);
            }
            let mut pending = 0;
            for input in inputs {
                let before = store.refs;
                scan(&input.path, method, |_, bytes| {
                    if let Some(job) = store.reference(bytes)? {
                        senders[pending % workers]
                            .send(job)
                            .map_err(|_| anyhow::anyhow!("worker arrêté"))?;
                        pending += 1;
                        store.peak_pending = store.peak_pending.max(pending);
                        if pending == 2 * workers {
                            drain(&mut store, &responses, pending)?;
                            pending = 0;
                        }
                    }
                    Ok(())
                })?;
                counts.push(store.refs - before);
            }
            drain(&mut store, &responses, pending)
        })?;
    }
    if store.committed != store.records.len() {
        bail!("frames manquantes");
    }
    store.payload.flush()?;
    store.recipes.flush()?;
    let mut index_hash = blake3::Hasher::new();
    for r in &store.records {
        index_hash.update(&r.hash);
        index_hash.update(&(r.len as u64).to_le_bytes());
        index_hash.update(&r.offset.to_le_bytes());
        index_hash.update(&(r.compressed as u64).to_le_bytes());
    }
    let reconstructed_files = if verify {
        replay(tmp.path(), &store.records, inputs, &counts)?
    } else {
        0
    };
    Ok(Outcome {
        raw_bytes: store.raw_bytes,
        unique_bytes: store.unique_bytes,
        payload_bytes: store.payload_bytes,
        refs: store.refs,
        unique_chunks: store.records.len(),
        peak_pending: store.peak_pending,
        payload_digest: store.payload_hash.finalize().to_hex().to_string(),
        recipe_digest: store.recipe_hash.finalize().to_hex().to_string(),
        index_digest: index_hash.finalize().to_hex().to_string(),
        reconstructed_files,
    })
}

pub(super) fn run(manifest_path: &Path, out: &Path) -> Result<()> {
    let raw = fs::read(manifest_path)?;
    let manifest: Manifest = serde_json::from_slice(&raw)?;
    if manifest.schema != "tholos-cdc-corpus/1" || manifest.profile != "ci" {
        bail!("corpus CI attendu");
    }
    let root = manifest_path.parent().context("répertoire du manifeste")?;
    let mut cases = Vec::new();
    for kind in [
        "zero",
        "constant",
        "period17",
        "period4096",
        "low4",
        "random",
        "mixed",
    ] {
        let mut inputs = Vec::new();
        for case in manifest.cases.iter().filter(|c| c.kind == kind) {
            for entry in &case.files {
                let dir = root.join(&case.directory);
                let bytes = read_entry(&dir, entry)?;
                inputs.push(Input {
                    path: dir.join(&entry.path),
                    bytes: bytes.len() as u64,
                    hash: entry.blake3.clone(),
                });
            }
        }
        inputs.sort_by(|a, b| a.path.cmp(&b.path));
        if inputs.len() != 8 {
            bail!("huit fichiers attendus par catégorie");
        }
        let input_bytes: u64 = inputs.iter().map(|f| f.bytes).sum();
        let mut rows = Vec::new();
        for method in [Method::Fast, Method::Ranked] {
            let baseline = execute(&inputs, method, 0, true)?;
            for workers in WORKERS {
                let checked = execute(&inputs, method, workers, true)?;
                if !equivalent(&baseline, &checked) || checked.raw_bytes != input_bytes {
                    bail!("divergence du pipeline");
                }
                let mut times = Vec::new();
                for _ in 0..3 {
                    let start = Instant::now();
                    let measured = execute(&inputs, method, workers, false)?;
                    times.push(start.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64);
                    if !equivalent(&checked, &measured) {
                        bail!("divergence de mesure");
                    }
                }
                rows.push(json!({
                    "method": method.name(),
                    "workers": workers,
                    "outcome": checked,
                    "elapsed_ns_raw": times,
                }));
            }
        }
        cases.push(json!({
            "kind": kind, "input_files": inputs.len(), "input_bytes": input_bytes,
            "methods": rows,
        }));
    }
    let report = json!({
        "schema": "tholos-dedup-pipeline/1",
        "manifest_blake3": blake3::hash(&raw).to_hex().to_string(),
        "commit": std::env::var("GITHUB_SHA").ok(),
        "os": std::env::consts::OS,
        "backend": super::ranked_backend(),
        "level": LEVEL, "repetitions": 3,
        "cases": cases,
    });
    fs::write(out, serde_json::to_string_pretty(&report)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_files_and_empty_file() {
        let tmp = tempfile::tempdir().unwrap();
        let mut inputs = Vec::new();
        for (i, data) in [vec![0; 524289], vec![0; 524289], vec![]]
            .into_iter()
            .enumerate()
        {
            let path = tmp.path().join(i.to_string());
            fs::write(&path, &data).unwrap();
            inputs.push(Input {
                path,
                bytes: data.len() as u64,
                hash: blake3::hash(&data).to_hex().to_string(),
            });
        }
        for method in [Method::Fast, Method::Ranked] {
            let base = execute(&inputs, method, 0, true).unwrap();
            assert!(base.unique_chunks < base.refs as usize);
            assert_eq!(base.reconstructed_files, 3);
            for workers in [1, 2, 4] {
                let result = execute(&inputs, method, workers, true).unwrap();
                assert!(equivalent(&base, &result));
                assert!(result.peak_pending <= 2 * workers);
            }
        }
    }
}
