//! CDC-A — Packing en extents (TV-RD-007, ADR-0010) : regrouper des morceaux
//! consécutifs de l'ordre canonique en frames plus grandes réduit le coût
//! pondéré J d'au moins 10 % sans perte de rappel de déduplication.
//!
//! Mesure seulement : le format v1 n'est pas modifié. Chaque archive est
//! empaquetée normalement, puis `vault_core::extent` planifie les extents,
//! les compresse et vérifie, morceau par morceau, que chaque frame restitue
//! les `ChunkId` de la table. J est calculé exactement par
//! `extent::evaluate` sur les frames réelles, pour trois profils de poids ;
//! la ligne de base est l'archive v1 (une frame par morceau). Cinq modes
//! ([`MODES`]) séparent les deux leviers : décodage arrêté au morceau lu
//! (`prefix`), frontières ancrées sur le contenu (`anchor`, `anchor_cost`),
//! et leur combinaison (`combined`). Seuil de gain
//! non bloquant jusqu'à trois exécutions de référence (ADR-0009, ADR-0010).

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use anyhow::{ensure, Context as _, Result};
use vault_core::extent::{
    self, chunk_stats, BoundaryMode, ChunkStat, CostWeights, DecodeModel, ExtentParams, ExtentPlan,
    ReadWorkload, ZstdPrefixSizer,
};
use vault_core::{codec, merkle, Archive, Hash, ParityOptions};

use super::{h1, h3, h6, pack_opts, Ctx, Produced};
use crate::corpus;
use crate::prng::Xorshift;
use crate::report::Measured;

/// Même niveau que H6 : les deltas entre versions se comparent au même niveau.
pub const LEVEL: i32 = h6::LEVEL;
const SAMPLE_SEED: u64 = 71;
const MIB: u64 = 1 << 20;

/// Profils de poids (millièmes d'octet-équivalent), justifiés dans l'ADR-0010.
pub const PROFILES: [&str; 3] = ["archive", "montage", "fetch"];

/// Paramètres d'un profil pour un corpus de `logical` octets lus.
pub fn profile_params(profile: &str, logical: u64) -> ExtentParams {
    let base = CostWeights {
        alpha: 1000,
        beta: 1,
        gamma: 4_096_000,
        delta: 1000,
    };
    let (weights, workload) = match profile {
        // Lectures de 1 MiB, en moyenne une par MiB stocké, et une passe
        // complète : restauration et consultation ponctuelle.
        "archive" => (
            base,
            ReadWorkload {
                random_reads: (logical / MIB).max(1),
                random_read_len: MIB as u32,
                file_passes: 1,
            },
        ),
        // Montage : lectures de 4 KiB, une par bloc de 4 KiB, sans passe.
        "montage" => (
            base,
            ReadWorkload {
                random_reads: (logical / 4096).max(1),
                random_read_len: 4096,
                file_passes: 0,
            },
        ),
        // Récupération distante : une passe, requête chère (64 KiB-équivalent).
        _ => (
            CostWeights {
                gamma: 65_536_000,
                ..base
            },
            ReadWorkload {
                random_reads: 0,
                random_read_len: 1,
                file_passes: 1,
            },
        ),
    };
    ExtentParams {
        min_clear: extent::EXTENT_MIN,
        max_clear: extent::EXTENT_MAX,
        weights,
        workload,
        decode: DecodeModel::WholeExtent,
        boundary: BoundaryMode::Cost,
    }
}

/// Modes comparés : (nom, modèle de décodage, frontières). `cost` est le
/// glouton v0 (ids de métriques historiques, sans préfixe de mode).
pub const MODES: [(&str, DecodeModel, BoundaryMode); 5] = [
    ("cost", DecodeModel::WholeExtent, BoundaryMode::Cost),
    ("prefix", DecodeModel::Prefix, BoundaryMode::Cost),
    (
        "anchor",
        DecodeModel::WholeExtent,
        BoundaryMode::Anchor { bits: ANCHOR_BITS },
    ),
    (
        "anchor_cost",
        DecodeModel::WholeExtent,
        BoundaryMode::AnchorCost { bits: ANCHOR_BITS },
    ),
    (
        "combined",
        DecodeModel::Prefix,
        BoundaryMode::AnchorCost { bits: ANCHOR_BITS },
    ),
];

/// Une ancre pour 8 morceaux en moyenne : avec des morceaux de 64 à
/// 256 KiB, un extent ancré mesure le minimum plus environ 1 MiB.
pub const ANCHOR_BITS: u8 = 3;

/// Identifiant de métrique : historique pour `cost`, préfixé sinon.
fn metric_id(mode: &str, rest: &str) -> String {
    if mode == "cost" {
        format!("cdca.{rest}")
    } else {
        format!("cdca.{mode}.{rest}")
    }
}

fn with_mode(mut p: ExtentParams, decode: DecodeModel, boundary: BoundaryMode) -> ExtentParams {
    p.decode = decode;
    p.boundary = boundary;
    p
}

/// Frames déjà compressées et vérifiées d'une archive, par plage de morceaux
/// (partagées entre modes et profils).
type FrameCache = HashMap<Range<u32>, Vec<u8>>;

/// Plan matérialisé : frames réelles, vérifiées.
struct Packed {
    plan: ExtentPlan,
    frames: Vec<Vec<u8>>,
}

impl Packed {
    fn stored(&self) -> Vec<u64> {
        self.frames.iter().map(|f| f.len() as u64).collect()
    }
}

fn pack_plan(
    archive: &Archive,
    stats: &[ChunkStat],
    p: &ExtentParams,
    cache: &mut FrameCache,
) -> Result<Packed> {
    let mut sizer = ZstdPrefixSizer::new(LEVEL, |i| archive.read_chunk(i));
    let plan = extent::plan_extents(stats, p, &mut sizer)?;
    plan.check(stats, p)?;
    let mut frames = Vec::with_capacity(plan.extents.len());
    for e in &plan.extents {
        if !cache.contains_key(&e.chunks) {
            let frame = extent::compress_extent(archive, e, LEVEL)?;
            extent::verify_extent(&frame, e, archive.chunks())
                .with_context(|| format!("extent {:?}", e.chunks))?;
            cache.insert(e.chunks.clone(), frame);
        }
        frames.push(cache[&e.chunks].clone());
    }
    Ok(Packed { plan, frames })
}

/// Lectures arrêtées sur un échantillon de morceaux : la sortie décodée doit
/// valoir la fin du morceau dans l'extent, et le contenu son `ChunkId`.
fn check_prefix_reads(archive: &Archive, packed: &Packed) -> Result<()> {
    let step = (packed.plan.extents.len() / 32).max(1);
    for (e, frame) in packed.plan.extents.iter().zip(&packed.frames).step_by(step) {
        let mut end = 0u64;
        for i in e.chunks.clone() {
            end += u64::from(archive.chunks()[i as usize].len);
            let r = extent::read_chunk_from_extent(frame, e, i, archive.chunks())?;
            ensure!(
                r.decoded == end,
                "morceau {i} : {} octets décodés pour une fin à {end}",
                r.decoded
            );
        }
    }
    Ok(())
}

fn logical_bytes(archive: &Archive) -> u64 {
    archive.files().iter().map(|f| f.size).sum()
}

fn gain_pct(candidate: u128, reference: u128) -> f64 {
    (1.0 - candidate as f64 / reference.max(1) as f64) * 100.0
}

/// Frames décodées par une lecture aléatoire, tirées par échantillonnage
/// (fichier au prorata de sa taille, départ uniforme) : contrôle croisé de
/// l'espérance exacte de `evaluate`.
fn sampled_requests_per_read(
    archive: &Archive,
    plan: &ExtentPlan,
    read_len: u64,
    samples: usize,
) -> f64 {
    // Par fichier : (taille, bornes de fin de morceau, extent de chaque morceau).
    let files: Vec<(u64, Vec<u64>, Vec<usize>)> = archive
        .files()
        .iter()
        .filter(|f| f.size > 0)
        .map(|f| {
            let mut end = 0;
            let mut ends = Vec::with_capacity(f.chunks.len());
            let mut ext = Vec::with_capacity(f.chunks.len());
            for &i in &f.chunks {
                end += u64::from(archive.chunks()[i as usize].len);
                ends.push(end);
                ext.push(plan.extent_for_chunk(i).unwrap_or(usize::MAX));
            }
            (f.size, ends, ext)
        })
        .collect();
    let mut cumulative = Vec::with_capacity(files.len());
    let mut total = 0u64;
    for (size, _, _) in &files {
        total += size;
        cumulative.push(total);
    }
    if total == 0 {
        return 0.0;
    }
    let mut rng = Xorshift::new(SAMPLE_SEED);
    let mut frames = 0u64;
    for _ in 0..samples {
        let x = rng.below(total);
        let k = cumulative.partition_point(|&c| c <= x);
        let (size, ends, ext) = &files[k];
        let start = x - (cumulative[k] - size);
        let end = (start + read_len).min(*size);
        let first = ends.partition_point(|&e| e <= start);
        let last = ends.partition_point(|&e| e < end);
        let mut prev = usize::MAX;
        for &e in &ext[first..=last.min(ext.len() - 1)] {
            if e != prev {
                frames += 1;
                prev = e;
            }
        }
    }
    frames as f64 / samples as f64
}

/// Identifiants recalculés depuis le contenu décodé des frames d'un plan.
fn decoded_ids(archive: &Archive, packed: &Packed) -> Result<HashSet<Hash>> {
    let mut ids = HashSet::new();
    for (e, frame) in packed.plan.extents.iter().zip(&packed.frames) {
        let clear = codec::decompress(frame, e.clear_len as usize, e.chunks.start)?;
        let mut pos = 0usize;
        for i in e.chunks.clone() {
            let len = archive.chunks()[i as usize].len as usize;
            ids.insert(merkle::chunk_id(&clear[pos..pos + len]));
            pos += len;
        }
        ensure!(
            pos == clear.len(),
            "extent {:?} : longueur décodée",
            e.chunks
        );
    }
    Ok(ids)
}

/// Clé d'un extent pour la réutilisation entre versions : sa suite de
/// `ChunkId` (même suite = même contenu clair = même frame).
fn extent_keys(archive: &Archive, plan: &ExtentPlan) -> Vec<Vec<Hash>> {
    plan.extents
        .iter()
        .map(|e| {
            e.chunks
                .clone()
                .map(|i| archive.chunks()[i as usize].hash)
                .collect()
        })
        .collect()
}

fn file_digest(path: &std::path::Path) -> Result<blake3::Hash> {
    let bytes = std::fs::read(path).with_context(|| format!("lecture de {}", path.display()))?;
    Ok(blake3::hash(&bytes))
}

pub fn run(ctx: &mut Ctx) -> Result<Produced> {
    eprintln!(
        "CDC-A : zstd {} niveau {LEVEL}, extents {}–{} KiB, ancre {ANCHOR_BITS} bits",
        codec::zstd_version(),
        extent::EXTENT_MIN >> 10,
        extent::EXTENT_MAX >> 10
    );
    let opts = pack_opts(LEVEL, ParityOptions::disabled());
    let corpora = [
        (
            "code",
            h1::SEED_CODE,
            corpus::gen_code(h1::SEED_CODE, ctx.profile.code_bytes),
        ),
        (
            "binary",
            h1::SEED_BINARY,
            corpus::gen_binary(h1::SEED_BINARY, ctx.profile.binary_bytes),
        ),
        (
            "small",
            h3::SEED_SMALL,
            corpus::gen_small(h3::SEED_SMALL, ctx.profile.small_counts[0]),
        ),
    ];
    let mut out = Vec::new();
    let mut unchanged = true;
    for (cat, seed, files) in &corpora {
        let id = if *cat == "small" { "small1" } else { cat };
        let dir = ctx.materialize(id, *seed, files)?;
        let (path, _) = ctx.archive(&format!("cdca-{cat}"), &dir, &opts)?;
        let before = file_digest(&path)?;
        let archive = Archive::open(&path).with_context(|| format!("ouverture de cdca-{cat}"))?;
        let hashes: Vec<Hash> = archive.chunks().iter().map(|c| c.hash).collect();
        let root = *archive.archive_root();
        let stats = chunk_stats(archive.chunks(), archive.files());
        let logical = logical_bytes(&archive);
        let base = ExtentPlan::per_chunk(&stats);
        let base_stored: Vec<u64> = stats.iter().map(|s| u64::from(s.stored_len)).collect();
        let mut cache = FrameCache::new();

        for (mode, decode, boundary) in MODES {
            for profile in PROFILES {
                let p = with_mode(profile_params(profile, logical), decode, boundary);
                let packed = pack_plan(&archive, &stats, &p, &mut cache)?;
                let stored = packed.stored();
                let j_base = extent::evaluate(&base, &stats, archive.files(), &base_stored, &p)?;
                let j_plan = extent::evaluate(&packed.plan, &stats, archive.files(), &stored, &p)?;
                out.push(Measured::scalar(
                    &metric_id(mode, &format!("j_gain_pct.{profile}.{cat}")),
                    gain_pct(j_plan.j, j_base.j),
                ));
                if profile == "archive" {
                    out.push(Measured::scalar(
                        &metric_id(mode, &format!("stored_gain_pct.{cat}")),
                        gain_pct(u128::from(j_plan.stored), u128::from(j_base.stored)),
                    ));
                    let n = packed.plan.extents.len().max(1) as f64;
                    let clear: u64 = packed.plan.extents.iter().map(|e| e.clear_len).sum();
                    out.push(Measured::scalar(
                        &metric_id(mode, &format!("extent_mean_kib.{cat}")),
                        clear as f64 / n / 1024.0,
                    ));
                    if decode == DecodeModel::Prefix {
                        check_prefix_reads(&archive, &packed)
                            .with_context(|| format!("CDC-A {mode} {cat} : lecture arrêtée"))?;
                    }
                }
                if profile == "montage" {
                    let samples = ctx.profile.lookup_samples;
                    let sampled = sampled_requests_per_read(
                        &archive,
                        &packed.plan,
                        u64::from(p.workload.random_read_len),
                        samples,
                    );
                    let exact = j_plan.requests as f64 / p.workload.random_reads as f64;
                    let gap = (sampled - exact).abs() / exact.max(f64::MIN_POSITIVE);
                    ensure!(
                        gap <= 0.01,
                        "CDC-A {mode} {cat} : requêtes par lecture échantillonnées {sampled:.4} \
                         contre {exact:.4} attendues (écart {:.2} %)",
                        gap * 100.0
                    );
                }
            }
        }
        let hashes_after: Vec<Hash> = archive.chunks().iter().map(|c| c.hash).collect();
        unchanged &= hashes == hashes_after && root == *archive.archive_root();
        drop(archive);
        unchanged &= before == file_digest(&path)?;
    }

    // Versions (corpus H6) : rappel de déduplication et réutilisation des
    // extents entre v1 et v2, par mode.
    let v = h6::gen_versions(h6::SEED, ctx.profile.delta_bytes);
    let dir1 = ctx.materialize("delta-v1", h6::SEED, &v.v1)?;
    let dir2 = ctx.materialize("delta-v2", h6::SEED, &v.v2)?;
    let (a1, _) = ctx.archive("delta-v1", &dir1, &opts)?;
    let (a2, _) = ctx.archive("delta-v2", &dir2, &opts)?;
    let old = Archive::open(&a1).context("ouverture de delta-v1")?;
    let new = Archive::open(&a2).context("ouverture de delta-v2")?;
    let table = h6::table_delta(&old, &new);
    let mut caches = [FrameCache::new(), FrameCache::new()];
    let mut recall_delta = 0usize;
    for (mode, decode, boundary) in MODES {
        let mut packed = Vec::new();
        for (a, cache) in [&old, &new].into_iter().zip(caches.iter_mut()) {
            let stats = chunk_stats(a.chunks(), a.files());
            let p = with_mode(
                profile_params("archive", logical_bytes(a)),
                decode,
                boundary,
            );
            packed.push(pack_plan(a, &stats, &p, cache)?);
        }
        let ids_old = decoded_ids(&old, &packed[0])?;
        let ids_new = decoded_ids(&new, &packed[1])?;
        let from_extents: HashSet<Hash> = ids_new.difference(&ids_old).copied().collect();
        recall_delta += table.ids.symmetric_difference(&from_extents).count();
        let known: HashSet<Vec<Hash>> = extent_keys(&old, &packed[0].plan).into_iter().collect();
        let keys_new = extent_keys(&new, &packed[1].plan);
        let mut reused = 0usize;
        let mut fresh_stored = 0u64;
        for (k, frame) in keys_new.iter().zip(&packed[1].frames) {
            if known.contains(k) {
                reused += 1;
            } else {
                fresh_stored += frame.len() as u64;
            }
        }
        out.push(Measured::scalar(
            &metric_id(mode, "extent_reuse.versions"),
            reused as f64 / keys_new.len().max(1) as f64,
        ));
        out.push(Measured::scalar(
            &metric_id(mode, "transfer_amplification.versions"),
            fresh_stored as f64 / table.compressed_bytes.max(1) as f64,
        ));
    }

    out.push(Measured::scalar(
        "cdca.chunkid_unchanged",
        f64::from(u8::from(unchanged)),
    ));
    out.push(Measured::scalar(
        "cdca.dedup_recall_delta",
        recall_delta as f64,
    ));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_are_valid_and_distinct() {
        let all: Vec<_> = PROFILES
            .iter()
            .map(|p| profile_params(p, 32 << 20))
            .collect();
        for p in &all {
            p.validate().unwrap();
        }
        assert_ne!(all[0], all[1]);
        assert_ne!(all[0], all[2]);
        assert_eq!(all[2].workload.random_reads, 0);
        assert_eq!(profile_params("archive", 0).workload.random_reads, 1);
    }

    #[test]
    fn small_corpus_end_to_end() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        for (p, d) in corpus::gen_code(h1::SEED_CODE, 2 << 20) {
            let path = src.join(p);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, d).unwrap();
        }
        let dst = tmp.path().join("x.vault");
        vault_core::pack_dir(&src, &dst, &pack_opts(LEVEL, ParityOptions::disabled())).unwrap();
        let archive = Archive::open(&dst).unwrap();
        let stats = chunk_stats(archive.chunks(), archive.files());
        let p = profile_params("montage", logical_bytes(&archive));
        let packed = pack_plan(&archive, &stats, &p, &mut FrameCache::new()).unwrap();
        check_prefix_reads(&archive, &packed).unwrap();
        assert!(packed.plan.extents.len() < stats.len());
        let exact = extent::evaluate(&packed.plan, &stats, archive.files(), &packed.stored(), &p)
            .unwrap()
            .requests as f64
            / p.workload.random_reads as f64;
        let sampled = sampled_requests_per_read(&archive, &packed.plan, 4096, 20_000);
        assert!(
            (sampled - exact).abs() / exact < 0.01,
            "{sampled} / {exact}"
        );
        let ids = decoded_ids(&archive, &packed).unwrap();
        let table: HashSet<Hash> = archive.chunks().iter().map(|c| c.hash).collect();
        assert_eq!(ids, table);
    }
}
