//! Comparaison de deux segmentations dans le même writer d'archive.
use super::{ranked_accelerated, ranked_stream, read_entry, Manifest};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::fs;
use std::io;
use std::path::Path;
use std::time::Instant;
use vault_core::{pack_dir, Archive, ChunkParams, PackOptions, PackSummary, ParityOptions};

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
    measure_profiles(
        src,
        out,
        kind,
        &[
            ("fastcdc-production", ChunkParams::default(), false),
            ("r4-optimized", ChunkParams::default(), true),
        ],
    )
}

fn measure_profiles(
    src: &Path,
    out: &Path,
    kind: &str,
    profiles: &[(&str, ChunkParams, bool)],
) -> Result<Value> {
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
        let mut outcomes = vec![None; profiles.len()];
        let mut times = vec![Vec::new(); profiles.len()];
        for round in 0..3 {
            for j in 0..profiles.len() {
                let k = (j + round) % profiles.len();
                let (_, chunk, ranked) = profiles[k];
                let opts = PackOptions {
                    level: 3,
                    parity: ParityOptions {
                        percent: parity,
                        ..ParityOptions::default()
                    },
                    chunk,
                };
                let dst = out.join(format!("{kind}-{parity}-{k}.tholos"));
                let start = Instant::now();
                let summary = build(src, &dst, &opts, ranked)?;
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
        for (k, (method, chunk, _)) in profiles.iter().enumerate() {
            rows.push(json!({
                "method": method,
                "chunk_avg_parameter": chunk.avg,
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

const TRAIN: [u64; 2] = [61301, 61302];
const HOLDOUT: [u64; 2] = [61311, 61312];

fn choose_profile(samples: &[(u32, u64)], target: u64) -> Result<u32> {
    // Moyenne FastCDC / moyenne R4 = nombre R4 / nombre FastCDC.
    // Les deux algorithmes traitent exactement le même nombre d'octets.
    samples
        .iter()
        .filter(|(_, count)| *count != 0)
        .min_by(|(a, ac), (b, bc)| {
            let ea = (target as f64 / *ac as f64 - 1.0).abs();
            let eb = (target as f64 / *bc as f64 - 1.0).abs();
            ea.total_cmp(&eb).then_with(|| a.cmp(b))
        })
        .map(|(avg, _)| *avg)
        .context("calibration vide")
}

pub(super) fn matched(manifest_path: &Path, out: &Path) -> Result<()> {
    let raw = fs::read(manifest_path)?;
    let manifest: Manifest = serde_json::from_slice(&raw)?;
    if manifest.schema != "tholos-cdc-corpus/1"
        || manifest.profile != "matched"
        || manifest.cases.len() != 28
    {
        bail!("corpus matched attendu");
    }
    let root = manifest_path.parent().context("répertoire du manifeste")?;
    let tmp = tempfile::tempdir()?;
    let output = tmp.path().join("archives");
    fs::create_dir(&output)?;
    let mut results = Vec::new();
    for kind in [
        "zero",
        "constant",
        "period17",
        "period4096",
        "low4",
        "random",
        "mixed",
    ] {
        let p = ChunkParams::default();
        let mut training = Vec::new();
        let mut training_hashes = Vec::new();
        let mut target = 0u64;
        let mut train_bytes = 0u64;
        for seed in TRAIN {
            let case = manifest
                .cases
                .iter()
                .find(|c| c.kind == kind && c.seed == seed)
                .context("cas train absent")?;
            if case.files.len() != 4 {
                bail!("quatre fichiers train attendus");
            }
            for entry in &case.files {
                let bytes = read_entry(&root.join(&case.directory), entry)?;
                train_bytes += bytes.len() as u64;
                target += ranked_accelerated::<5>(&bytes, p).len() as u64;
                training_hashes.push(entry.blake3.clone());
                training.push(bytes);
            }
        }
        let mut candidates = Vec::new();
        for avg in (64..=256).step_by(8) {
            let params = ChunkParams {
                avg: avg * 1024,
                ..p
            };
            params.validate()?;
            let count = training
                .iter()
                .map(|b| vault_core::chunk::split(b, params).len() as u64)
                .sum();
            candidates.push((params.avg, count));
        }
        let selected = choose_profile(&candidates, target)?;
        drop(training);
        let src = tmp.path().join(kind);
        fs::create_dir(&src)?;
        let mut holdout_hashes = Vec::new();
        for seed in HOLDOUT {
            let case = manifest
                .cases
                .iter()
                .find(|c| c.kind == kind && c.seed == seed)
                .context("cas holdout absent")?;
            if case.files.len() != 4 {
                bail!("quatre fichiers holdout attendus");
            }
            let dir = src.join(seed.to_string());
            fs::create_dir(&dir)?;
            for entry in &case.files {
                let bytes = read_entry(&root.join(&case.directory), entry)?;
                holdout_hashes.push(entry.blake3.clone());
                fs::write(dir.join(&entry.path), bytes)?;
            }
        }
        let profiles = [
            ("fastcdc-production", p, false),
            (
                "fastcdc-calibrated",
                ChunkParams { avg: selected, ..p },
                false,
            ),
            ("r4-optimized", p, true),
        ];
        let result = measure_profiles(&src, &output, kind, &profiles)?;
        results.push(json!({
            "kind": kind,
            "train_bytes": train_bytes,
            "train_r4_refs": target,
            "train_hashes": training_hashes,
            "holdout_hashes": holdout_hashes,
            "candidates": candidates.iter().map(|(avg, count)| json!({
                "avg": avg, "refs": count
            })).collect::<Vec<_>>(),
            "selected_avg": selected,
            "holdout": result,
        }));
    }
    fs::write(
        out,
        serde_json::to_string_pretty(&json!({
            "schema": "tholos-matched-granularity/1",
            "manifest_blake3": blake3::hash(&raw).to_hex().to_string(),
            "commit": std::env::var("GITHUB_SHA").ok(),
            "os": std::env::consts::OS,
            "backend": super::ranked_backend(),
            "train_seeds": TRAIN,
            "holdout_seeds": HOLDOUT,
            "min": 65536,
            "max": 262144,
            "r4_avg": 131072,
            "tolerance": 0.05,
            "cases": results,
        }))?,
    )?;
    Ok(())
}

// Corpus externe matérialisé par prepare_real_versions.py. Le banc ne lance
// aucun code des versions étudiées et ne sélectionne que sur le train.
pub(super) fn real_versions(manifest_path: &Path, out: &Path) -> Result<()> {
    let raw = fs::read(manifest_path)?;
    let manifest: Value = serde_json::from_slice(&raw)?;
    if manifest["schema"] != "tholos-real-versions/1"
        || manifest["repository"] != "https://github.com/sqlite/sqlite.git"
    {
        bail!("manifest réel invalide");
    }
    let entries = manifest["versions"]
        .as_array()
        .context("versions absentes")?;
    let fixed = [
        (
            "train",
            "3.45.0",
            "f352e0a9cf3697c2bdb790705998121aa517fe36",
        ),
        (
            "train",
            "3.45.1",
            "189e44dfecdc7868bb860dfb5d98eab371318c37",
        ),
        (
            "holdout",
            "3.49.0",
            "659bafd05dee789298074283ce857e27e65ef675",
        ),
        (
            "holdout",
            "3.49.1",
            "3cd92ce875fd4e5601e535c35fef33494a6684e3",
        ),
    ];
    if entries.len() != fixed.len() {
        bail!("quatre versions attendues");
    }
    let root = manifest_path.parent().context("racine absente")?;
    let p = ChunkParams::default();
    let mut train_paths = Vec::new();
    let mut evidence = Vec::new();
    let mut target = 0u64;
    let mut train_bytes = 0u64;
    for (entry, (phase, version, commit)) in entries.iter().zip(fixed) {
        let name = format!("sqlite-{version}.tar");
        let relative = format!("{phase}/{name}");
        if entry["phase"] != phase
            || entry["version"] != version
            || entry["commit"] != commit
            || entry["path"] != relative
        {
            bail!("version ou chemin inattendu");
        }
        let path = root.join(&relative);
        let len = fs::metadata(&path)?.len();
        if !((8u64 << 20)..=(256u64 << 20)).contains(&len) || entry["bytes"].as_u64() != Some(len) {
            bail!("taille TAR inattendue");
        }
        let mut hash = blake3::Hasher::new();
        let stats = ranked_stream(fs::File::open(&path)?, p, true, |_, bytes| {
            hash.update(bytes);
            Ok(())
        })?;
        if stats.bytes != len {
            bail!("couverture de corpus invalide");
        }
        evidence.push(json!({
            "version": version,
            "phase": phase,
            "path": relative,
            "bytes": len,
            "blake3": hash.finalize().to_hex().to_string(),
            "r4_refs": stats.chunks,
        }));
        if phase == "train" {
            train_paths.push(path);
            train_bytes += len;
            target += stats.chunks;
        }
    }
    let mut candidates = Vec::new();
    for avg in (64..=256).step_by(8) {
        let params = ChunkParams {
            avg: avg * 1024,
            ..p
        };
        let mut count = 0u64;
        for path in &train_paths {
            for piece in vault_core::chunk::split_reader(fs::File::open(path)?, params) {
                piece?;
                count += 1;
            }
        }
        candidates.push((params.avg, count));
    }
    let selected = choose_profile(&candidates, target)?;
    let profiles = [
        ("fastcdc-production", p, false),
        (
            "fastcdc-calibrated",
            ChunkParams { avg: selected, ..p },
            false,
        ),
        ("r4-optimized", p, true),
    ];
    let holdout = root.join("holdout");
    if fs::read_dir(&holdout)?.count() != 2 {
        bail!("fichiers supplémentaires dans le holdout");
    }
    let tmp = tempfile::tempdir()?;
    let result = measure_profiles(&holdout, tmp.path(), "sqlite-source-history", &profiles)?;
    fs::write(
        out,
        serde_json::to_string_pretty(&json!({
            "schema": "tholos-real-archive-probe/1",
            "source_manifest_blake3": blake3::hash(&raw).to_hex().to_string(),
            "source_manifest": manifest,
            "files": evidence,
            "commit": std::env::var("GITHUB_SHA").ok(),
            "os": std::env::consts::OS,
            "backend": super::ranked_backend(),
            "min": p.min,
            "max": p.max,
            "r4_avg": p.avg,
            "tolerance": 0.05,
            "train_bytes": train_bytes,
            "train_r4_refs": target,
            "candidates": candidates.iter().map(|(avg, refs)| json!({
                "avg": avg, "refs": refs,
            })).collect::<Vec<_>>(),
            "selected_avg": selected,
            "holdout": result,
        }))?,
    )?;
    Ok(())
}

pub(super) fn database_snapshots(manifest_path: &Path, out: &Path) -> Result<()> {
    let raw = fs::read(manifest_path)?;
    let manifest: Value = serde_json::from_slice(&raw)?;
    if manifest["schema"] != "tholos-db-snapshots/1" {
        bail!("manifest DB invalide");
    }
    let entries = manifest["snapshots"]
        .as_array()
        .context("snapshots absents")?;
    let fixed = [
        "train/base.sqlite",
        "train/edited.sqlite",
        "holdout/base.sqlite",
        "holdout/edited.sqlite",
    ];
    if entries.len() != fixed.len() {
        bail!("quatre snapshots attendus");
    }
    let root = manifest_path.parent().context("racine absente")?;
    let p = ChunkParams::default();
    let mut train_paths = Vec::new();
    let mut evidence = Vec::new();
    let mut target = 0u64;
    let mut train_bytes = 0u64;
    for (entry, relative) in entries.iter().zip(fixed) {
        if entry["path"] != relative {
            bail!("chemin DB inattendu");
        }
        let path = root.join(relative);
        let len = fs::metadata(&path)?.len();
        if !((1u64 << 20)..=(512u64 << 20)).contains(&len) || entry["bytes"].as_u64() != Some(len) {
            bail!("taille DB inattendue");
        }
        let mut hash = blake3::Hasher::new();
        let stats = ranked_stream(fs::File::open(&path)?, p, true, |_, bytes| {
            hash.update(bytes);
            Ok(())
        })?;
        if stats.bytes != len {
            bail!("couverture de corpus invalide");
        }
        evidence.push(json!({
            "path": relative,
            "bytes": len,
            "blake3": hash.finalize().to_hex().to_string(),
            "r4_refs": stats.chunks,
        }));
        if relative.starts_with("train/") {
            train_paths.push(path);
            train_bytes += len;
            target += stats.chunks;
        }
    }
    let mut candidates = Vec::new();
    for avg in (64..=256).step_by(8) {
        let params = ChunkParams {
            avg: avg * 1024,
            ..p
        };
        let mut count = 0u64;
        for path in &train_paths {
            for piece in vault_core::chunk::split_reader(fs::File::open(path)?, params) {
                piece?;
                count += 1;
            }
        }
        candidates.push((params.avg, count));
    }
    let selected = choose_profile(&candidates, target)?;
    let profiles = [
        ("fastcdc-production", p, false),
        (
            "fastcdc-calibrated",
            ChunkParams { avg: selected, ..p },
            false,
        ),
        ("r4-optimized", p, true),
    ];
    let holdout = root.join("holdout");
    if fs::read_dir(&holdout)?.count() != 2 {
        bail!("fichiers supplémentaires dans le holdout");
    }
    let tmp = tempfile::tempdir()?;
    let result = measure_profiles(&holdout, tmp.path(), "sqlite-db-snapshots", &profiles)?;
    fs::write(
        out,
        serde_json::to_string_pretty(&json!({
            "schema": "tholos-db-archive-probe/1",
            "source_manifest_blake3": blake3::hash(&raw).to_hex().to_string(),
            "source_manifest": manifest,
            "files": evidence,
            "commit": std::env::var("GITHUB_SHA").ok(),
            "os": std::env::consts::OS,
            "backend": super::ranked_backend(),
            "min": p.min,
            "max": p.max,
            "r4_avg": p.avg,
            "tolerance": 0.05,
            "train_bytes": train_bytes,
            "train_r4_refs": target,
            "candidates": candidates.iter().map(|(avg, refs)| json!({
                "avg": avg, "refs": refs,
            })).collect::<Vec<_>>(),
            "selected_avg": selected,
            "holdout": result,
        }))?,
    )?;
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
    fn calibration_is_deterministic() {
        assert_eq!(choose_profile(&[(64, 20), (128, 10)], 10).unwrap(), 128);
        assert_eq!(choose_profile(&[(128, 10), (64, 10)], 10).unwrap(), 64);
        assert!(choose_profile(&[(64, 0)], 10).is_err());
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
