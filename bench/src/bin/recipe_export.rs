//! Export des recettes de vraies archives, réservé au banc.
use std::fs;
use std::path::PathBuf;

use anyhow::{bail, Result};
use clap::Parser;
use serde_json::json;
use vault_core::{pack_dir, Archive, PackOptions};

#[derive(Parser)]
struct Args {
    #[arg(long)]
    source: PathBuf,
    #[arg(long)]
    out: PathBuf,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("recipes.tholos");
    let summary = pack_dir(&args.source, &path, &PackOptions::default())?;
    let archive = Archive::open(&path)?;
    if !archive.verify().is_ok() {
        bail!("archive non conforme");
    }
    let lengths: Vec<_> = archive.chunks().iter().map(|c| c.len).collect();
    let files: Vec<_> = archive
        .files()
        .iter()
        .map(|f| {
            json!({
                "path": f.path,
                "size": f.size,
                "refs": f.chunks,
                "root": blake3::Hash::from_bytes(f.root).to_hex().to_string(),
            })
        })
        .collect();
    let report = json!({
        "schema": "tholos-real-recipes/1",
        "archive_bytes": summary.archive_bytes,
        "archive_root": blake3::Hash::from_bytes(summary.archive_root).to_hex().to_string(),
        "lengths": lengths,
        "files": files,
        "total_refs": summary.total_chunk_refs,
        "chunk_profile": {
            "min": archive.header().chunk_min,
            "avg": archive.header().chunk_avg,
            "max": archive.header().chunk_max,
        }
    });
    fs::write(args.out, serde_json::to_string_pretty(&report)?)?;
    Ok(())
}
