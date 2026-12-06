//! Comparaison de deux segmentations dans le même writer d'archive.
use super::{ranked_stream, read_entry, Manifest};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::fs;
use std::io;
use std::path::Path;
use std::time::Instant;
use vault_core::{pack_dir, Archive, PackOptions, PackSummary, ParityOptions};

fn build(src: &Path, dst: &Path, opts: &PackOptions, ranked: bool) -> Result<PackSummary> {
    if !ranked {
        return Ok(pack_dir(src, dst, opts)?);
    }
    Ok(vault_core::writer::pack_dir_experimental(
        src,
        dst,
        opts,
        |path, params, emit| {
            let source = fs::File::open(path).map_err(|e| vault_core::Error::Io {
                path: path.to_path_buf(),
                source: e,
            })?;
            ranked_stream(source, params, true, |_, bytes| {
                emit(bytes)?;
                Ok(())
            })
            .map_err(|e| vault_core::Error::Output(io::Error::other(e.to_string())))?;
            Ok(())
        },
    )?)
}

fn inventory(src: &Path, dir: &Path, rows: &mut Vec<(String, String, u64)>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            inventory(src, &path, rows)?;
        } else if kind.is_file() {
            let name = path
                .strip_prefix(src)?
                .to_str()
                .context("chemin non UTF-8")?
                .replace('\\', "/");
            let bytes = fs::read(&path)?;
            rows.push((
                name,
                blake3::hash(&bytes).to_hex().to_string(),
                bytes.len() as u64,
            ));
        }
    }
    Ok(())
}

fn inspect(dst: &Path, expected: &[(String, String, u64)], summary: &PackSummary) -> Result<Value> {
    let archive = Archive::open(dst)?;
    if !archive.verify().is_ok() || archive.files().len() != expected.len() {
        bail!("archive invalide");
    }
    for (name, hash, len) in expected {
        let data = archive.read_file(name)?;
        if data.len() as u64 != *len || blake3::hash(&data).to_hex().as_str() != hash {
            bail!("reconstruction différente : {name}");
        }
    }
    let bytes = fs::read(dst)?;
    if summary.archive_bytes != bytes.len() as u64
        || summary.input_bytes != expected.iter().map(|r| r.2).sum::<u64>()
    {
        bail!("comptabilité d'archive différente");
    }
    Ok(json!({
        "archive_bytes": summary.archive_bytes,
        "input_bytes": summary.input_bytes,
        "payload_bytes": summary.compressed_bytes,
        "parity_bytes": summary.parity_bytes,
        "metadata_bytes": summary.archive_bytes - summary.compressed_bytes - summary.parity_bytes,
        "refs": summary.total_chunk_refs,
        "unique_chunks": summary.unique_chunks,
        "files": summary.files,
        "root": blake3::Hash::from_bytes(summary.archive_root).to_hex().to_string(),
        "archive_blake3": blake3::hash(&bytes).to_hex().to_string(),
    }))
}

fn measure(src: &Path, out: &Path, kind: &str) -> Result<Value> {
    let mut expected = Vec::new();
    inventory(src, src, &mut expected)?;
    expected.sort();
    if expected.is_empty() {
        bail!("corpus vide");
    }
    let mut digest = blake3::Hasher::new();
    for (name, hash, len) in &expected {
        digest.update(&(name.len() as u64).to_le_bytes());
        digest.update(name.as_bytes());
        digest.update(&len.to_le_bytes());
        digest.update(hash.as_bytes());
    }
    let mut rows = Vec::new();
    for parity in [0, 5] {
        let opts = PackOptions {
            level: 3,
            parity: ParityOptions {
                percent: parity,
                ..ParityOptions::default()
            },
            ..PackOptions::default()
        };
        let mut outcomes: [Option<Value>; 2] = [None, None];
        let mut times = [Vec::new(), Vec::new()];
        for round in 0..3 {
            for j in 0..2 {
                let k = (j + round) % 2;
                let dst = out.join(format!("{kind}-{parity}-{k}.tholos"));
                let start = Instant::now();
                let summary = build(src, &dst, &opts, k == 1)?;
                times[k].push(start.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64);
                let result = inspect(&dst, &expected, &summary)?;
                if let Some(previous) = &outcomes[k] {
                    if previous != &result {
                        bail!("archive non déterministe");
                    }
                } else {
                    outcomes[k] = Some(result);
                }
                fs::remove_file(dst)?;
            }
        }
        for (k, method) in ["fastcdc-production", "r4-optimized"].iter().enumerate() {
            rows.push(json!({
                "method": method,
                "parity_percent": parity,
                "outcome": outcomes[k],
                "elapsed_ns_raw": times[k],
            }));
        }
    }
    Ok(json!({
        "kind": kind,
        "source_digest": digest.finalize().to_hex().to_string(),
        "input_files": expected.len(),
        "input_bytes": expected.iter().map(|r| r.2).sum::<u64>(),
        "methods": rows,
    }))
}

pub(super) fn run(manifest_path: &Path, out: &Path, real_source: Option<&Path>) -> Result<()> {
    let raw = fs::read(manifest_path)?;
    let manifest: Manifest = serde_json::from_slice(&raw)?;
    if manifest.schema != "tholos-cdc-corpus/1" || manifest.profile != "ci" {
        bail!("corpus CI attendu");
    }
    let root = manifest_path.parent().context("répertoire du manifeste")?;
    let tmp = tempfile::tempdir()?;
    let output = tmp.path().join("archives");
    fs::create_dir(&output)?;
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
        let src = tmp.path().join(kind);
        fs::create_dir(&src)?;
        let mut count = 0;
        for case in manifest.cases.iter().filter(|c| c.kind == kind) {
            let dir = src.join(case.seed.to_string());
            fs::create_dir(&dir)?;
            for entry in &case.files {
                let bytes = read_entry(&root.join(&case.directory), entry)?;
                fs::write(dir.join(&entry.path), bytes)?;
                count += 1;
            }
        }
        if count != 8 {
            bail!("huit fichiers attendus");
        }
        cases.push(measure(&src, &output, kind)?);
    }
    if let Some(source) = real_source {
        cases.push(measure(source, &output, "real-core-sources")?);
    }
    let report = json!({
        "schema": "tholos-full-archive-probe/1",
        "manifest_blake3": blake3::hash(&raw).to_hex().to_string(),
        "commit": std::env::var("GITHUB_SHA").ok(),
        "os": std::env::consts::OS,
        "backend": super::ranked_backend(),
        "level": 3,
        "repetitions": 3,
        "cases": cases,
    });
    fs::write(out, serde_json::to_string_pretty(&report)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_scanner_preserves_previous_archive() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        fs::create_dir(&src).unwrap();
        fs::write(src.join("file"), vec![7; 524289]).unwrap();
        let dst = tmp.path().join("valid.tholos");
        let opts = PackOptions::default();
        pack_dir(&src, &dst, &opts).unwrap();
        let before = fs::read(&dst).unwrap();
        let result = vault_core::writer::pack_dir_experimental(&src, &dst, &opts, |_, _, _| Ok(()));
        assert!(result.is_err());
        assert_eq!(fs::read(&dst).unwrap(), before);
        assert!(!vault_core::writer::tmp_path(&dst).exists());
        let result = vault_core::writer::pack_dir_experimental(&src, &dst, &opts, |_, _, emit| {
            emit(&[])?;
            Ok(())
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&dst).unwrap(), before);
    }

    #[test]
    fn full_archive_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        fs::create_dir(&src).unwrap();
        fs::write(src.join("empty"), []).unwrap();
        fs::write(src.join("repeat"), vec![0; 524289]).unwrap();
        fs::write(src.join("duplicate"), vec![0; 524289]).unwrap();
        let report = measure(&src, tmp.path(), "test").unwrap();
        assert_eq!(report["methods"].as_array().unwrap().len(), 4);
    }
}
