//! Plafonds de compression et décomposition du coût J (docs/recherche/fondamentaux-compression-archivage.md, § 7).
//!
//! Compare, par corpus, la compression par morceau (format v1) à un flux solide (plafond), à des extents
//! fixes de 1 Mio et à un dictionnaire zstd entraîné (dictionnaire compté dans le total).
//!
//! `cargo run --release -p vault-bench --no-default-features --example plafonds -- [syn] [real]`
//!
//! Corpus réels : `THOLOS_PLAFONDS_CODE` (arbre de sources, `.rs` ; défaut `~/.cargo/registry/src`) et
//! `THOLOS_PLAFONDS_BIN` (dossier de binaires ; défaut : bibliothèques de la chaîne Rust stable Windows).
#![allow(dead_code)]
#[path = "../src/corpus.rs"]
mod corpus;
#[path = "../src/prng.rs"]
mod prng;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use vault_core::extent::{
    self, chunk_stats, BoundaryMode, CostWeights, DecodeModel, ExtentParams, ExtentPlan,
    ReadWorkload,
};
use vault_core::{Archive, PackOptions, ParityOptions};

const MIB: u64 = 1 << 20;

fn write_files(dir: &Path, files: &[(String, Vec<u8>)]) {
    for (p, d) in files {
        let f = dir.join(p);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, d).unwrap();
    }
}

fn walk(root: &Path, out: &mut Vec<PathBuf>) {
    let mut ents: Vec<_> = match fs::read_dir(root) {
        Ok(r) => r.flatten().map(|e| e.path()).collect(),
        Err(_) => return,
    };
    ents.sort();
    for p in ents {
        if p.is_dir() {
            walk(&p, out);
        } else {
            out.push(p);
        }
    }
}

fn real(root: &Path, budget: u64, filt: &dyn Fn(&Path, u64) -> bool) -> Vec<(String, Vec<u8>)> {
    let mut all = Vec::new();
    walk(root, &mut all);
    let mut out = Vec::new();
    let mut total = 0;
    for p in all {
        let len = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        if len == 0 || !filt(&p, len) {
            continue;
        }
        if total + len > budget {
            break;
        }
        let rel = p
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        out.push((rel, fs::read(&p).unwrap()));
        total += len;
    }
    out
}

fn zc(data: &[u8], level: i32, long: bool) -> usize {
    let mut e = zstd::stream::Encoder::new(Vec::new(), level).unwrap();
    if long {
        e.long_distance_matching(true).unwrap();
        e.window_log(27).unwrap();
    }
    e.write_all(data).unwrap();
    e.finish().unwrap().len()
}

fn params() -> ExtentParams {
    ExtentParams {
        min_clear: extent::EXTENT_MIN,
        max_clear: extent::EXTENT_MAX,
        weights: CostWeights {
            alpha: 1000,
            beta: 1,
            gamma: 4_096_000,
            delta: 1000,
        },
        workload: ReadWorkload {
            random_reads: 1,
            random_read_len: MIB as u32,
            file_passes: 1,
        },
        decode: DecodeModel::WholeExtent,
        boundary: BoundaryMode::Cost,
    }
}

fn probe(name: &str, files: &[(String, Vec<u8>)], tmp: &Path) {
    let src = tmp.join(format!("src-{name}"));
    write_files(&src, files);
    let dst = tmp.join(format!("{name}.tholos"));
    let opts = PackOptions {
        level: 3,
        parity: ParityOptions::disabled(),
        ..PackOptions::default()
    };
    vault_core::pack_dir(&src, &dst, &opts).unwrap();
    let a = Archive::open(&dst).unwrap();
    let n = a.chunks().len() as u32;
    let clears: Vec<Vec<u8>> = (0..n).map(|i| a.read_chunk(i).unwrap()).collect();
    let logical: u64 = clears.iter().map(|c| c.len() as u64).sum();
    let per_chunk: u64 = a.chunks().iter().map(|c| u64::from(c.compressed_len)).sum();
    let all: Vec<u8> = clears.concat();
    let solid3 = zc(&all, 3, true) as u64;
    let solid19 = zc(&all, 19, true) as u64;
    // Extents fixes de 1 MiB.
    let mut ext = 0u64;
    let mut cur = Vec::new();
    for c in &clears {
        if !cur.is_empty() && cur.len() + c.len() > MIB as usize {
            ext += zc(&cur, 3, false) as u64;
            cur.clear();
        }
        cur.extend_from_slice(c);
    }
    if !cur.is_empty() {
        ext += zc(&cur, 3, false) as u64;
    }
    // Dictionnaires : échantillons de 8 KiB, pas régulier, ~100× la taille.
    let mut dict_res = Vec::new();
    for dsize in [32 * 1024usize, 112 * 1024] {
        let pieces: Vec<&[u8]> = clears.iter().flat_map(|c| c.chunks(8192)).collect();
        let want = (dsize * 100 / 8192).max(1);
        let step = (pieces.len() / want).max(1);
        let samples: Vec<&[u8]> = pieces.iter().step_by(step).copied().collect();
        let t = Instant::now();
        let dict = match zstd::dict::from_samples(&samples, dsize) {
            Ok(d) => d,
            Err(e) => {
                println!("{name}: dict {dsize} échec {e}");
                continue;
            }
        };
        let train = t.elapsed();
        let mut comp = zstd::bulk::Compressor::with_dictionary(3, &dict).unwrap();
        let frames: Vec<Vec<u8>> = clears.iter().map(|c| comp.compress(c).unwrap()).collect();
        let sum: u64 = frames.iter().map(|f| f.len() as u64).sum::<u64>() + dict.len() as u64;
        // Décodage : sans dictionnaire (frames de l'archive) contre avec.
        let plain: Vec<Vec<u8>> = clears
            .iter()
            .map(|c| zstd::bulk::compress(c, 3).unwrap())
            .collect();
        // Latence par trame, sans puis avec dictionnaire, en alternance ; minimum sur 5 tours.
        let mut dec = zstd::bulk::Decompressor::with_dictionary(&dict).unwrap();
        let mut t0 = vec![u128::MAX; clears.len()];
        let mut t1 = vec![u128::MAX; clears.len()];
        for _ in 0..5 {
            for (i, c) in clears.iter().enumerate() {
                let t = Instant::now();
                std::hint::black_box(zstd::bulk::decompress(&plain[i], c.len()).unwrap());
                t0[i] = t0[i].min(t.elapsed().as_nanos());
                let t = Instant::now();
                std::hint::black_box(dec.decompress(&frames[i], c.len()).unwrap());
                t1[i] = t1[i].min(t.elapsed().as_nanos());
            }
        }
        let mean = |v: &[u128]| v.iter().sum::<u128>() as f64;
        let p95 = |v: &mut Vec<u128>| {
            v.sort_unstable();
            v[(v.len() * 95 / 100).min(v.len() - 1)] as f64
        };
        let ratio_mean = mean(&t1) / mean(&t0);
        let ratio_p95 = p95(&mut t1) / p95(&mut t0);
        dict_res.push((dsize, sum, train, ratio_mean, ratio_p95));
    }
    // Décomposition de J (profil archive) pour la ligne de base par morceau.
    let stats = chunk_stats(a.chunks(), a.files());
    let mut p = params();
    p.workload.random_reads = (logical / MIB).max(1);
    let base = ExtentPlan::per_chunk(&stats);
    let st: Vec<u64> = stats.iter().map(|s| u64::from(s.stored_len)).collect();
    let b = extent::evaluate(&base, &stats, a.files(), &st, &p).unwrap();
    let w = p.weights;
    let js = u128::from(w.alpha) * u128::from(b.stored);
    let jd = u128::from(w.beta) * b.decompressed;
    let jr = u128::from(w.gamma) * b.requests;
    let jm = u128::from(w.delta) * u128::from(b.metadata);
    let jt = (js + jd + jr + jm) as f64;
    let pct = |x: u64| 100.0 * (1.0 - x as f64 / per_chunk as f64);
    println!(
        "== {name}: logique {:.1} MiB, {} fichiers, {} morceaux (moy {:.1} KiB)",
        logical as f64 / MIB as f64,
        a.files().len(),
        n,
        logical as f64 / n as f64 / 1024.0
    );
    println!(
        "   ratio par morceau {:.3} ; gains vs par morceau : solide L3 {:.1} %, solide L19 {:.1} %, extents 1 MiB {:.1} %",
        logical as f64 / per_chunk as f64,
        pct(solid3),
        pct(solid19),
        pct(ext)
    );
    for (d, s, tr, r, r95) in dict_res {
        println!(
            "   dict {} KiB : gain {:.1} % (dict inclus), entraînement {:.2} s, décodage moyen ×{:.2}, p95 ×{:.2}",
            d / 1024,
            pct(s),
            tr.as_secs_f64(),
            r,
            r95
        );
    }
    println!(
        "   J archive : stocké {:.0} %, décompressé {:.0} %, requêtes {:.0} % ({} req), métadonnées {:.0} %",
        100.0 * js as f64 / jt,
        100.0 * jd as f64 / jt,
        100.0 * jr as f64 / jt,
        b.requests,
        100.0 * jm as f64 / jt
    );
}

fn main() {
    let tmp = tempfile::tempdir().unwrap();
    let which: Vec<String> = std::env::args().skip(1).collect();
    let on = |s: &str| which.is_empty() || which.iter().any(|w| w == s);
    if on("syn") {
        probe(
            "syn-code",
            &corpus::gen_code(0x5EED_C0DE, 16 * MIB),
            tmp.path(),
        );
        probe(
            "syn-binary",
            &corpus::gen_binary(0x005E_EDB1, 16 * MIB),
            tmp.path(),
        );
        probe(
            "syn-small",
            &corpus::gen_small(0x0005_EED5, 2000),
            tmp.path(),
        );
    }
    let home = PathBuf::from(
        std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .unwrap_or_default(),
    );
    let root =
        |var: &str, default: PathBuf| std::env::var(var).map(PathBuf::from).unwrap_or(default);
    let reg = root("THOLOS_PLAFONDS_CODE", home.join(".cargo/registry/src"));
    let lib = root(
        "THOLOS_PLAFONDS_BIN",
        home.join(".rustup/toolchains/stable-x86_64-pc-windows-msvc/lib/rustlib/x86_64-pc-windows-msvc/lib"),
    );
    if on("real") {
        let rs = |p: &Path, _l: u64| p.extension().is_some_and(|e| e == "rs");
        probe("real-code", &real(&reg, 32 * MIB, &rs), tmp.path());
        let small = |p: &Path, l: u64| l <= 4096 && p.extension().is_some_and(|e| e == "rs");
        probe("real-small", &real(&reg, 8 * MIB, &small), tmp.path());
        probe("real-bin", &real(&lib, 32 * MIB, &|_, _| true), tmp.path());
    }
}
