//! Harnais de fuzzing de `vault-core` (TV-RD-026, issue #68).
//!
//! Chaque fonction publique reçoit des octets arbitraires, les présente au
//! lecteur comme une archive non fiable et exerce le chemin réel utilisé par
//! `tholos` et l'app desktop. Propriété vérifiée : aucune panique, aucun
//! dépassement arithmétique, aucune allocation non bornée ; une entrée
//! invalide doit produire une `Error`, jamais un arrêt du processus.
//!
//! Les mêmes fonctions sont appelées par les cibles `cargo fuzz` (nightly) et
//! par les tests de non-régression de `tests/regression.rs` (stable).

use std::io;
use std::path::Path;

use vault_core::codec::DecodeLimits;
use vault_core::format::{TRAILER_COPIES, TRAILER_LEN};
use vault_core::{
    pack_dir, parse_archive_tables, read_trailer_tail, repair_file, scan_file, AdmissionLimits,
    Archive, BoundedArchive, ChunkParams, PackOptions, ParityOptions,
};

/// Taille maximale d'une entrée considérée : au-delà, l'entrée est ignorée
/// pour garder des itérations rapides (les graines font quelques Kio).
pub const MAX_INPUT: usize = 1 << 20;

/// Budgets du profil d'admission stricte : petits, pour qu'une table ou un
/// morceau déclaré démesuré soit refusé avant toute allocation.
pub fn admission_limits() -> AdmissionLimits {
    AdmissionLimits {
        archive_bytes: MAX_INPUT as u64,
        table_bytes: 256 * 1024,
        parity_bytes: 512 * 1024,
        files: 256,
        chunks: 4096,
        references: 8192,
        path_bytes: 1024,
        file_bytes: 4 * 1024 * 1024,
        expanded_bytes: 16 * 1024 * 1024,
        decode: DecodeLimits {
            max_compressed: 256 * 1024,
            max_output: 256 * 1024,
            max_window_log: 20,
        },
    }
}

/// Profil d'admission stricte en mémoire (`BoundedArchive`) : ouverture puis
/// lecture de chaque fichier.
pub fn bounded_open(data: &[u8]) {
    if data.len() > MAX_INPUT {
        return;
    }
    let Ok(archive) = BoundedArchive::open(data, admission_limits()) else {
        return;
    };
    for index in 0..archive.files().len() {
        let _ = archive.write_file_to(index, &mut io::sink());
    }
}

/// Chemin historique par mmap (`Archive::open`), celui de `tholos` et de
/// l'app desktop : ouverture, métadonnées, vérifications rapide et complète,
/// lecture de chaque fichier et d'une plage, analyse des dégâts.
pub fn archive_open(data: &[u8]) {
    if data.len() > MAX_INPUT {
        return;
    }
    let Some((_dir, path)) = write_temp(data) else {
        return;
    };
    if let Ok(archive) = Archive::open(&path) {
        let _ = archive.header();
        let _ = archive.trailer();
        let _ = archive.has_parity();
        let _ = archive.verify_quick(4);
        let _ = archive.verify();
        for index in 0..archive.files().len() {
            let _ = archive.write_file_to(index, &mut io::sink());
            let mut buf = [0u8; 64];
            let _ = archive.read_range_into(index, 1, &mut buf);
        }
        let paths: Vec<String> = archive.files().iter().map(|f| f.path.clone()).collect();
        for p in &paths {
            let _ = archive.find(p);
        }
    }
    let _ = scan_file(&path);
}

/// Analyse des tables seules, comme les reçoit `vault-fetch` d'une source
/// distante : les 256 premiers octets jouent le rôle de la fin d'archive
/// (deux copies du trailer), le reste est découpé en trois tables. Renvoie
/// `true` si les tables ont été acceptées.
pub fn parse_tables(data: &[u8]) -> bool {
    let tail_len = TRAILER_LEN * TRAILER_COPIES;
    if data.len() < tail_len + 8 || data.len() > MAX_INPUT {
        return false;
    }
    let (tail, rest) = data.split_at(tail_len);
    let Ok((trailer, _)) = read_trailer_tail(tail) else {
        return false;
    };
    let (cuts, body) = rest.split_at(8);
    let a = u32::from_le_bytes([cuts[0], cuts[1], cuts[2], cuts[3]]) as usize;
    let b = u32::from_le_bytes([cuts[4], cuts[5], cuts[6], cuts[7]]) as usize;
    let len = body.len().max(1);
    let (first, second) = (a % len, b % len);
    let (lo, hi) = (
        first.min(second).min(body.len()),
        first.max(second).min(body.len()),
    );
    match parse_archive_tables(&trailer, &body[..lo], &body[lo..hi], &body[hi..]) {
        Ok(tables) => {
            let _ = tables.archive_root();
            true
        }
        Err(_) => false,
    }
}

/// Réparation par la parité locale (`repair_file`), sur une copie jetable.
pub fn repair(data: &[u8]) {
    if data.len() > MAX_INPUT {
        return;
    }
    let Some((_dir, path)) = write_temp(data) else {
        return;
    };
    if repair_file(&path).is_ok() {
        // Une archive déclarée réparée doit se rouvrir et se vérifier sans
        // panique ; son intégrité exacte relève des tests de vault-core.
        if let Ok(archive) = Archive::open(&path) {
            let _ = archive.verify();
        }
    }
}

fn write_temp(data: &[u8]) -> Option<(tempfile::TempDir, std::path::PathBuf)> {
    let dir = tempfile::tempdir().ok()?;
    let path = dir.path().join("entree.vault");
    std::fs::write(&path, data).ok()?;
    Some((dir, path))
}

/// Archives valides servant de graines : sans parité, avec parité, vide,
/// plusieurs fichiers et sous-dossiers. Morceaux petits pour que chaque
/// graine contienne plusieurs morceaux et reste de quelques Kio.
pub fn seed_archives() -> io::Result<Vec<(String, Vec<u8>)>> {
    let small = ChunkParams {
        min: 64,
        avg: 256,
        max: 1024,
    };
    let parity = ParityOptions {
        percent: 10,
        shard_size: 512,
        ..ParityOptions::default()
    };
    let cases: [(&str, SeedFiles, ParityOptions); 4] = [
        ("vide", &[], ParityOptions::disabled()),
        (
            "un-fichier",
            &[("note.txt", pattern(3000, 7))],
            ParityOptions::disabled(),
        ),
        ("parite", &[("donnees.bin", pattern(6000, 11))], parity),
        (
            "arborescence",
            &[
                ("a.txt", b"bonjour\n".to_vec()),
                ("dossier/b.bin", pattern(2500, 3)),
                ("dossier/sous/c.txt", pattern(1800, 5)),
                ("vide.txt", Vec::new()),
            ],
            parity,
        ),
    ];
    let mut out = Vec::new();
    for (name, files, parity) in cases {
        let src = tempfile::tempdir()?;
        for (rel, bytes) in files {
            let p = src.path().join(rel);
            std::fs::create_dir_all(p.parent().unwrap_or(src.path()))?;
            std::fs::write(&p, bytes)?;
        }
        let dst_dir = tempfile::tempdir()?;
        let dst = dst_dir.path().join("graine.vault");
        let opts = PackOptions {
            level: 3,
            chunk: small,
            parity,
        };
        pack_dir(src.path(), &dst, &opts).map_err(io::Error::other)?;
        out.push((name.to_string(), std::fs::read(&dst)?));
    }
    Ok(out)
}

/// Fichiers d'une graine : chemin relatif et contenu.
type SeedFiles<'a> = &'a [(&'a str, Vec<u8>)];

/// Contenu déterministe peu compressible (générateur xorshift).
fn pattern(len: usize, seed: u64) -> Vec<u8> {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    (0..len)
        .map(|i| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            // Une moitié répétitive pour exercer le gain de compression.
            if (i / 512) % 2 == 0 {
                (i % 26) as u8 + b'a'
            } else {
                state as u8
            }
        })
        .collect()
}

/// Écrit les graines dans `dir/<cible>/` pour chaque cible de fuzzing.
pub fn write_seed_corpus(dir: &Path) -> io::Result<usize> {
    let seeds = seed_archives()?;
    let mut written = 0;
    for target in ["bounded_open", "archive_open", "repair", "parse_tables"] {
        let target_dir = dir.join(target);
        std::fs::create_dir_all(&target_dir)?;
        for (name, bytes) in &seeds {
            let bytes = if target == "parse_tables" {
                tables_input(bytes)
            } else {
                bytes.clone()
            };
            std::fs::write(target_dir.join(format!("graine-{name}")), bytes)?;
            written += 1;
        }
    }
    Ok(written)
}

/// Transforme une archive valide en entrée de `parse_tables` : trailer, puis
/// points de coupe, puis les trois tables telles que le trailer les situe.
pub fn tables_input(archive: &[u8]) -> Vec<u8> {
    let tail_len = TRAILER_LEN * TRAILER_COPIES;
    let tail = &archive[archive.len() - tail_len..];
    let Ok((t, _)) = read_trailer_tail(tail) else {
        return tail.to_vec();
    };
    let start = t.chunk_index_off as usize;
    let end = archive.len() - tail_len - t.parity_len as usize;
    let a = (t.file_table_off - t.chunk_index_off) as u32;
    let b = (t.hash_table_off - t.chunk_index_off) as u32;
    let mut out = tail.to_vec();
    out.extend_from_slice(&a.to_le_bytes());
    out.extend_from_slice(&b.to_le_bytes());
    out.extend_from_slice(&archive[start..end]);
    out
}
