//! Mesure TV-RD-010 : nombre de requêtes d'une lecture distante selon la fusion de plages et le
//! placement des morceaux (docs/recherche/mesure-requetes.md).
//!
//! `cargo run --release -p vault-bench --no-default-features --example requetes`
//!
//! Corpus : un arbre réel (`THOLOS_REQUETES_ROOT`, défaut `~/.cargo/registry/src`), pris par groupes
//! entiers (les `THOLOS_REQUETES_DEPTH` premiers composants du chemin, défaut 2 : une crate) jusqu'à
//! `THOLOS_REQUETES_MIB` Mio (défaut 64).
//!
//! Charges : W1 lit chaque fichier seul ; W2 lit chaque groupe entier (ouvrir un projet) ; W3 lit le
//! manifeste de chaque groupe (`THOLOS_REQUETES_MANIFEST`, défaut `Cargo.toml`) (lecture transversale, comme une résolution de
//! dépendances). Placements : canonique (format v1, ordre de première occurrence) et « trace W3 »
//! (les morceaux lus par W3 d'abord, le reste dans l'ordre canonique ; une permutation, sans perte de
//! déduplication ni changement de `ChunkId`).
//!
//! Pour chaque coût de requête `g` (octets-équivalents, `RTT × débit`) : coût `requêtes × g + octets`,
//! comparé à la lecture fichier par fichier (une requête par plage contiguë d'un fichier) et au
//! plafond (une requête par opération, aucun octet en trop).
use std::collections::HashSet;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use vault_core::{Archive, PackOptions, ParityOptions};
use vault_fetch::coalesce::{coalesce, request_cost, requested_bytes, CoalesceParams};

const KIB: u64 = 1 << 10;
const MIB: u64 = 1 << 20;
/// Coûts de requête : disque ou HTTP/2 proche (γ du profil archive), réseau local
/// (0,5 ms × 1 Gbit/s), Internet (50 ms × 100 Mbit/s).
const COSTS: [(&str, u64); 3] = [
    ("4 Kio", 4 * KIB),
    ("64 Kio", 64 * KIB),
    ("640 Kio", 640 * KIB),
];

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

fn group_of(path: &str, depth: usize) -> String {
    path.split('/').take(depth).collect::<Vec<_>>().join("/")
}

/// Groupes entiers, dans l'ordre trié, tant qu'ils tiennent dans le budget.
fn load(root: &Path, depth: usize, budget: u64) -> Vec<(String, Vec<u8>)> {
    let mut all = Vec::new();
    walk(root, &mut all);
    let mut groups: Vec<(String, Vec<(String, u64)>)> = Vec::new();
    for p in all {
        let len = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        if len == 0 {
            continue;
        }
        let rel = p
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        // Fichiers hors groupe et dossiers cachés (caches d'outils) exclus.
        if rel.split('/').count() <= depth || rel.split('/').any(|c| c.starts_with('.')) {
            continue;
        }
        let g = group_of(&rel, depth);
        match groups.last_mut() {
            Some((name, v)) if *name == g => v.push((rel, len)),
            _ => groups.push((g, vec![(rel, len)])),
        }
    }
    let mut out = Vec::new();
    let mut total = 0;
    for (_, files) in groups {
        let size: u64 = files.iter().map(|f| f.1).sum();
        if total + size > budget {
            continue;
        }
        total += size;
        for (rel, _) in files {
            let data = fs::read(root.join(&rel)).unwrap();
            out.push((rel, data));
        }
    }
    out
}

/// Plages stockées des morceaux d'un ensemble de fichiers, sans doublon.
fn chunk_ranges(files: &[usize], a: &Archive, pos: &[Range<u64>]) -> Vec<Range<u64>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for &f in files {
        for &c in &a.files()[f].chunks {
            if seen.insert(c) {
                out.push(pos[c as usize].clone());
            }
        }
    }
    out
}

struct Tally {
    base_req: u64,
    base_bytes: u64,
    need_bytes: u64,
    exact_req: u64,
    merged: Vec<(u64, u64)>,
}

fn measure(ops: &[Vec<usize>], a: &Archive, pos: &[Range<u64>]) -> Tally {
    let mut t = Tally {
        base_req: 0,
        base_bytes: 0,
        need_bytes: 0,
        exact_req: 0,
        merged: vec![(0, 0); COSTS.len()],
    };
    for op in ops {
        for &f in op {
            let plan = coalesce(&chunk_ranges(&[f], a, pos), CoalesceParams::EXACT);
            t.base_req += plan.len() as u64;
            t.base_bytes += requested_bytes(&plan);
        }
        let need = chunk_ranges(op, a, pos);
        let exact = coalesce(&need, CoalesceParams::EXACT);
        t.need_bytes += requested_bytes(&exact);
        t.exact_req += exact.len() as u64;
        for (k, (_, g)) in COSTS.iter().enumerate() {
            let plan = coalesce(&need, CoalesceParams::for_request_cost(*g));
            t.merged[k].0 += plan.len() as u64;
            t.merged[k].1 += requested_bytes(&plan);
        }
    }
    t
}

fn pct(gain: f64, base: f64) -> f64 {
    100.0 * gain / base
}

fn report(layout: &str, wl: &str, ops: &[Vec<usize>], t: &Tally) {
    if t.need_bytes == 0 {
        println!("   {layout:<9} {wl}: aucun fichier concerné");
        return;
    }
    println!(
        "   {layout:<9} {wl}: {} op., {} req. fichier par fichier, {} req. après fusion exacte, {:.1} Mio utiles",
        ops.len(),
        t.base_req,
        t.exact_req,
        t.need_bytes as f64 / MIB as f64
    );
    for (k, (name, g)) in COSTS.iter().enumerate() {
        let (req, bytes) = t.merged[k];
        let base = (t.base_req * g + t.base_bytes) as f64;
        let got = (req * g + bytes) as f64;
        let ceil = (ops.len() as u64 * g + t.need_bytes) as f64;
        println!(
            "      g = {name:>7} : {req} req., {:.1} % d'octets en trop, coût −{:.1} % (plafond −{:.1} %)",
            pct(bytes as f64 - t.need_bytes as f64, t.need_bytes as f64),
            pct(base - got, base),
            pct(base - ceil, base),
        );
    }
}

fn main() {
    let home = PathBuf::from(
        std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .unwrap_or_default(),
    );
    let root = std::env::var("THOLOS_REQUETES_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.join(".cargo/registry/src"));
    let depth: usize = std::env::var("THOLOS_REQUETES_DEPTH")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2);
    let budget = std::env::var("THOLOS_REQUETES_MIB")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(64)
        * MIB;

    let manifest = format!(
        "/{}",
        std::env::var("THOLOS_REQUETES_MANIFEST").unwrap_or_else(|_| "Cargo.toml".into())
    );
    let files = load(&root, depth, budget);
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    for (p, d) in &files {
        let f = src.join(p);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, d).unwrap();
    }
    let dst = tmp.path().join("corpus.tholos");
    let opts = PackOptions {
        level: 3,
        parity: ParityOptions::disabled(),
        ..PackOptions::default()
    };
    vault_core::pack_dir(&src, &dst, &opts).unwrap();
    let a = Archive::open(&dst).unwrap();
    let logical: u64 = a.files().iter().map(|f| f.size).sum();
    let refs: usize = a.files().iter().map(|f| f.chunks.len()).sum();
    let stored: u64 = a.chunks().iter().map(|c| u64::from(c.compressed_len)).sum();

    // Charges.
    let w1: Vec<Vec<usize>> = (0..a.files().len()).map(|f| vec![f]).collect();
    let mut w2: Vec<Vec<usize>> = Vec::new();
    let mut last = String::new();
    for (i, f) in a.files().iter().enumerate() {
        let g = group_of(&f.path, depth);
        if g != last || w2.is_empty() {
            w2.push(Vec::new());
            last = g;
        }
        w2.last_mut().unwrap().push(i);
    }
    let manifests: Vec<usize> = a
        .files()
        .iter()
        .enumerate()
        .filter(|(_, f)| f.path.split('/').count() == depth + 1 && f.path.ends_with(&manifest))
        .map(|(i, _)| i)
        .collect();
    let w3 = vec![manifests.clone()];

    // Placements.
    let canonical: Vec<Range<u64>> = a
        .chunks()
        .iter()
        .map(|c| c.offset..c.offset + u64::from(c.compressed_len))
        .collect();
    let mut order: Vec<u32> = Vec::with_capacity(a.chunks().len());
    let mut placed = vec![false; a.chunks().len()];
    for &f in &manifests {
        for &c in &a.files()[f].chunks {
            if !placed[c as usize] {
                placed[c as usize] = true;
                order.push(c);
            }
        }
    }
    order.extend((0..a.chunks().len() as u32).filter(|&c| !placed[c as usize]));
    let mut trace = vec![0..0; a.chunks().len()];
    let mut at = canonical.first().map_or(0, |r| r.start);
    for c in order {
        let len = canonical[c as usize].end - canonical[c as usize].start;
        trace[c as usize] = at..at + len;
        at += len;
    }
    // Contrôle : la permutation conserve les octets stockés et l'unicité des morceaux.
    assert_eq!(at - canonical[0].start, stored);
    assert_eq!(
        request_cost(&coalesce(&trace, CoalesceParams::EXACT), 0),
        u128::from(stored)
    );

    println!(
        "== {} : {} groupes, {} fichiers, {:.1} Mio logiques, {} morceaux ({} références), {:.1} Mio stockés, zstd {}",
        root.display(),
        w2.len(),
        a.files().len(),
        logical as f64 / MIB as f64,
        a.chunks().len(),
        refs,
        stored as f64 / MIB as f64,
        zstd::zstd_safe::version_string()
    );
    for (layout, pos) in [("canonique", &canonical), ("trace W3", &trace)] {
        for (wl, ops) in [
            ("W1 fichier", &w1),
            ("W2 groupe", &w2),
            ("W3 manifestes", &w3),
        ] {
            report(layout, wl, ops, &measure(ops, &a, pos));
        }
    }
}
