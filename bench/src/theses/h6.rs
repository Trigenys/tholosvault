//! H6 — Delta entre deux versions d'archive : ce qui doit voyager pour passer
//! de l'ancienne à la nouvelle tient dans les morceaux nouveaux.
//!
//! Corpus : une version 1 (code et binaires), puis une version 2 dérivée de
//! façon déterministe (un fichier sur dix édité, un sur vingt supprimé, des
//! fichiers ajoutés). Le delta est calculé depuis les seules tables des deux
//! archives (identifiants de morceaux) et confronté à une vérité de terrain
//! établie depuis le contenu du corpus. Seuils dérivés a priori, non bloquants
//! jusqu'à trois exécutions de référence en CI (ADR-0009).

use std::collections::HashSet;

use anyhow::{ensure, Context as _, Result};
use vault_core::{chunk, merkle, Archive, ChunkParams, Hash, ParityOptions};

use super::{pack_opts, Ctx, Produced};
use crate::corpus::{self, Files};
use crate::prng::Xorshift;
use crate::report::Measured;

pub const SEED: u64 = 61;
/// Niveau zstd des deux versions : le delta se compte en octets compressés,
/// au même niveau des deux côtés ; le niveau n'influe pas sur les invariants.
pub const LEVEL: i32 = 3;

/// Version 2 et ce qu'elle change par rapport à la version 1.
pub struct Versions {
    pub v1: Files,
    pub v2: Files,
    /// Chemins (dans v2) des fichiers édités.
    pub edited: HashSet<String>,
    /// Chemins (dans v2) des fichiers ajoutés.
    pub added: HashSet<String>,
    /// Nombre total d'éditions appliquées.
    pub edits: u64,
}

/// Engendre les deux versions. `bytes` : taille logique de la version 1.
pub fn gen_versions(seed: u64, bytes: u64) -> Versions {
    let mut v1: Files = corpus::gen_code(seed, bytes / 2)
        .into_iter()
        .map(|(p, d)| (format!("code/{p}"), d))
        .collect();
    v1.extend(
        corpus::gen_binary_range(seed + 1, bytes - bytes / 2, 256 << 10, 4 << 20)
            .into_iter()
            .map(|(p, d)| (format!("bin/{p}"), d)),
    );

    let mut rng = Xorshift::new(seed + 2);
    let mut v2 = Vec::with_capacity(v1.len());
    let mut edited = HashSet::new();
    let mut edits = 0;
    for (i, (path, data)) in v1.iter().enumerate() {
        if i % 20 == 5 {
            continue; // supprimé
        }
        if i.is_multiple_of(10) {
            let (copy, n) = corpus::edited_copy(&mut rng, data);
            edits += n;
            edited.insert(path.clone());
            v2.push((path.clone(), copy));
        } else {
            v2.push((path.clone(), data.clone()));
        }
    }
    let mut added = HashSet::new();
    for (p, d) in corpus::gen_binary_range(seed + 3, bytes / 32, 64 << 10, 1 << 20) {
        let path = format!("nouveau/{p}");
        added.insert(path.clone());
        v2.push((path, d));
    }
    Versions {
        v1,
        v2,
        edited,
        added,
        edits,
    }
}

fn chunk_ids(data: &[u8], params: ChunkParams) -> impl Iterator<Item = (Hash, usize)> + '_ {
    chunk::split(data, params)
        .into_iter()
        .map(move |r| (merkle::chunk_id(&data[r.clone()]), r.len()))
}

/// Delta calculé depuis les tables : morceaux de `new` absents de `old`.
pub struct TableDelta {
    pub ids: HashSet<Hash>,
    pub compressed_bytes: u64,
    /// En-tête, tables, trailers de `new` : ce qu'il faut transférer en plus
    /// des morceaux pour reconstruire l'archive à l'identique.
    pub metadata_bytes: u64,
}

pub fn table_delta(old: &Archive, new: &Archive) -> TableDelta {
    let known: HashSet<Hash> = old.chunks().iter().map(|c| c.hash).collect();
    let mut ids = HashSet::new();
    let mut compressed = 0u64;
    for c in new.chunks() {
        if !known.contains(&c.hash) && ids.insert(c.hash) {
            compressed += u64::from(c.compressed_len);
        }
    }
    let t = new.trailer();
    let metadata = (vault_core::format::HEADER_LEN
        + vault_core::format::TRAILER_LEN * vault_core::format::TRAILER_COPIES)
        as u64
        + t.chunk_index_len
        + t.file_table_len
        + t.hash_table_len;
    TableDelta {
        ids,
        compressed_bytes: compressed,
        metadata_bytes: metadata,
    }
}

/// Vérité de terrain depuis le contenu : (morceaux nouveaux de v2, octets
/// clairs nouveaux venant des fichiers édités, octets clairs nouveaux venant
/// des fichiers inchangés).
fn ground_truth(v: &Versions, params: ChunkParams) -> (HashSet<Hash>, u64, u64) {
    let base: HashSet<Hash> =
        v.v1.iter()
            .flat_map(|(_, d)| chunk_ids(d, params).map(|(h, _)| h))
            .collect();
    let mut new = HashSet::new();
    let (mut from_edited, mut from_unchanged) = (0u64, 0u64);
    for (path, data) in &v.v2 {
        for (h, len) in chunk_ids(data, params) {
            if base.contains(&h) || !new.insert(h) {
                continue;
            }
            if v.edited.contains(path) {
                from_edited += len as u64;
            } else if !v.added.contains(path) {
                from_unchanged += len as u64;
            }
        }
    }
    (new, from_edited, from_unchanged)
}

pub fn run(ctx: &mut Ctx) -> Result<Produced> {
    let bytes = ctx.profile.delta_bytes;
    let v = gen_versions(SEED, bytes);
    ensure!(
        v.edits > 0 && !v.added.is_empty(),
        "corpus H6 sans édition ni ajout"
    );
    let opts = pack_opts(LEVEL, ParityOptions::disabled());
    let dir1 = ctx.materialize("delta-v1", SEED, &v.v1)?;
    let dir2 = ctx.materialize("delta-v2", SEED, &v.v2)?;
    let (a1, _) = ctx.archive("delta-v1", &dir1, &opts)?;
    let (a2, s2) = ctx.archive("delta-v2", &dir2, &opts)?;
    let old = Archive::open(&a1).context("ouverture de delta-v1")?;
    let new = Archive::open(&a2).context("ouverture de delta-v2")?;

    let d = table_delta(&old, &new);
    let (truth, from_edited, from_unchanged) = ground_truth(&v, opts.chunk);

    // Ce qu'enverrait un delta par fichier : tous les morceaux (compressés)
    // des fichiers édités ou ajoutés.
    let mut file_level = 0u64;
    let mut seen = HashSet::new();
    for f in new.files() {
        if v.edited.contains(&f.path) || v.added.contains(&f.path) {
            for &i in &f.chunks {
                let c = &new.chunks()[i as usize];
                if seen.insert(c.hash) {
                    file_level += u64::from(c.compressed_len);
                }
            }
        }
    }
    let transfer = d.compressed_bytes + d.metadata_bytes;
    let changed_logical: u64 =
        v.v2.iter()
            .filter(|(p, _)| v.edited.contains(p) || v.added.contains(p))
            .map(|(_, data)| data.len() as u64)
            .sum();
    let logical = corpus::total_bytes(&v.v2);

    Ok(vec![
        Measured::scalar("h6.delta_exact", f64::from(u8::from(d.ids == truth))),
        Measured::scalar("h6.unchanged_new_bytes", from_unchanged as f64),
        Measured::scalar(
            "h6.edit_delta_kib",
            from_edited as f64 / v.edits as f64 / 1024.0,
        ),
        Measured::scalar(
            "h6.transfer_over_file_level",
            transfer as f64 / file_level.max(1) as f64,
        ),
        Measured::scalar(
            "h6.transfer_pct",
            transfer as f64 / s2.archive_bytes as f64 * 100.0,
        ),
        Measured::scalar(
            "h6.changed_pct",
            changed_logical as f64 / logical as f64 * 100.0,
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_deterministic_and_change_something() {
        let a = gen_versions(SEED, 4 << 20);
        let b = gen_versions(SEED, 4 << 20);
        assert_eq!(a.v2, b.v2);
        assert!(a.edits > 0);
        assert!(!a.edited.is_empty() && !a.added.is_empty());
        assert!(a.v2.len() < a.v1.len() + a.added.len(), "suppressions");
        for (p, d) in &a.v2 {
            if a.edited.contains(p) {
                let old = &a.v1.iter().find(|(q, _)| q == p).unwrap().1;
                assert_ne!(old, d, "{p} édité");
            }
        }
    }

    #[test]
    fn table_delta_matches_content_truth_on_small_corpus() {
        let tmp = tempfile::tempdir().unwrap();
        let v = gen_versions(SEED, 4 << 20);
        let opts = pack_opts(1, ParityOptions::disabled());
        let mut archives = Vec::new();
        for (name, files) in [("v1", &v.v1), ("v2", &v.v2)] {
            let dir = tmp.path().join(name);
            for (p, d) in files.iter() {
                let path = dir.join(p);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, d).unwrap();
            }
            let dst = tmp.path().join(format!("{name}.vault"));
            vault_core::pack_dir(&dir, &dst, &opts).unwrap();
            archives.push(Archive::open(&dst).unwrap());
        }
        let d = table_delta(&archives[0], &archives[1]);
        let (truth, from_edited, from_unchanged) = ground_truth(&v, opts.chunk);
        assert_eq!(d.ids, truth);
        assert_eq!(from_unchanged, 0);
        assert!(from_edited > 0);
        // Même archive des deux côtés : delta vide.
        let same = table_delta(&archives[1], &archives[1]);
        assert!(same.ids.is_empty() && same.compressed_bytes == 0);
    }
}
