//! Comparaison indépendante du format : fixe, FastCDC et SeqCDC scalaire expérimental.

use std::collections::BTreeSet;
use std::fs;
use std::hint::black_box;
use std::io::{self, Read};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use anyhow::{bail, Context, Result};
use clap::Parser;
use serde::Deserialize;
use serde_json::{json, Value};
use vault_core::chunk::{split, ChunkParams};

#[path = "cdc_compare/pipeline.rs"]
mod pipeline;

#[path = "cdc_compare/dedup_pipeline.rs"]
mod dedup_pipeline;

#[cfg(feature = "experimental-archive")]
#[path = "cdc_compare/archive_probe.rs"]
mod archive_probe;

#[derive(Parser)]
struct Args {
    #[arg(long)]
    manifest: PathBuf,
    #[arg(long)]
    out: PathBuf,
    #[arg(long, default_value_t = 5)]
    repetitions: usize,
    /// Inclure les candidats à empreinte locale (rapport séparé).
    #[arg(long)]
    ranked: bool,
    /// Banc isolé de lecture, hachage et compression.
    #[arg(long, conflicts_with = "ranked")]
    pipeline: bool,
    /// Banc de déduplication et d'écriture ordonnée.
    #[arg(long, conflicts_with_all = ["ranked", "pipeline"])]
    dedup_pipeline: bool,
    #[cfg(feature = "experimental-archive")]
    #[arg(long, conflicts_with_all = ["ranked", "pipeline", "dedup_pipeline"])]
    archive_probe: bool,
    #[cfg(feature = "experimental-archive")]
    #[arg(long, requires = "archive_probe")]
    real_source: Option<PathBuf>,
    #[cfg(feature = "experimental-archive")]
    #[arg(long, requires = "archive_probe", conflicts_with = "real_source")]
    matched_size: bool,
    #[cfg(feature = "experimental-archive")]
    #[arg(long, requires = "archive_probe", conflicts_with_all = ["real_source", "matched_size"])]
    real_versions: bool,
    #[cfg(feature = "experimental-archive")]
    #[arg(long, requires = "archive_probe", conflicts_with_all = ["real_source", "matched_size", "real_versions"])]
    database_snapshots: bool,
}

#[derive(Deserialize)]
struct Manifest {
    schema: String,
    profile: String,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    directory: String,
    kind: String,
    seed: u64,
    files: Vec<Entry>,
    edits: Edits,
}

#[derive(Deserialize)]
struct Edit {
    at: usize,
    bytes: usize,
}

#[derive(Deserialize)]
struct MoveEdit {
    from: usize,
    to_base: usize,
    to_after_removal: usize,
    bytes: usize,
}

#[derive(Deserialize)]
struct Edits {
    #[serde(rename = "insert.bin")]
    insert: Edit,
    #[serde(rename = "delete.bin")]
    delete: Edit,
    #[serde(rename = "move.bin")]
    moved: MoveEdit,
}

#[derive(Deserialize)]
struct Entry {
    path: String,
    bytes: usize,
    blake3: String,
}

const VARIANTS: [&str; 4] = ["base.bin", "insert.bin", "delete.bin", "move.bin"];
const MAX_FILE: usize = 16 << 20;
type ChunkKey = ([u8; 32], usize);
type Index = BTreeSet<ChunkKey>;
type Observation = (Vec<Range<usize>>, Vec<u64>);

// Profil sélectionné par calibration indépendante (#87). La CI vérifie
// également la conformité avec les méthodes originales de DedupBench.
const SEQ_THRESHOLD: usize = 7;
const SEQ_TRIGGER: usize = 100;
const SEQ_JUMP: usize = 128;

// Calibration exploratoire indépendante à 128 Kio ; voir le protocole R1.
const LOCAL_THRESHOLD: u32 = 55_108;
const RANKED_THRESHOLD: u32 = 50_535;
const RESCUE_THRESHOLD: u32 = 38_967;

fn score(window: &[u8]) -> u32 {
    let a = u32::from_le_bytes(window[..4].try_into().unwrap());
    let b = u32::from_le_bytes(window[4..8].try_into().unwrap());
    let x = (a ^ b.rotate_left(13)).wrapping_add(0x9e37_79b9);
    mix_score(x)
}

fn mix_score(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 13;
    x = x.wrapping_mul(0xc2b2_ae35);
    x ^ (x >> 16)
}

// Rotation lexicographiquement minimale (algorithme de Booth, espace O(1)).
fn least_rotation(motif: &[u8]) -> usize {
    let n = motif.len();
    let (mut i, mut j, mut k) = (0, 1, 0);
    while i < n && j < n && k < n {
        match motif[(i + k) % n].cmp(&motif[(j + k) % n]) {
            std::cmp::Ordering::Equal => k += 1,
            std::cmp::Ordering::Greater => {
                i += k + 1;
                if i == j {
                    i += 1;
                }
                k = 0;
            }
            std::cmp::Ordering::Less => {
                j += k + 1;
                if i == j {
                    j += 1;
                }
                k = 0;
            }
        }
    }
    i.min(j)
}

// R3 : échantillon terminal exact, recherche bornée des périodes candidates.
// Ce test ne certifie pas la périodicité de tout le chunk.
fn periodic_fallback(data: &[u8], min: usize, limit: usize) -> Option<usize> {
    const SAMPLE: usize = 8192;
    const MAX_PERIOD: usize = 4096;
    const MAX_CANDIDATES: usize = 8;
    let start = limit.checked_sub(SAMPLE)?;
    let sample = data.get(start..limit)?;
    let prefix = &sample[..8];
    let mut candidates = 0;
    for (p, window) in sample.windows(8).enumerate().skip(1).take(MAX_PERIOD) {
        if window != prefix {
            continue;
        }
        candidates += 1;
        if sample[p..] == sample[..SAMPLE - p] {
            let shift = least_rotation(&sample[..p]);
            let cut = limit - (SAMPLE - shift) % p;
            return (cut >= min).then_some(cut);
        }
        if candidates == MAX_CANDIDATES {
            break;
        }
    }
    None
}

fn extended_score(window: &[u8]) -> u32 {
    mix_score(score(&window[..8]) ^ score(&window[8..16]).rotate_left(7) ^ 0x243f_6a88)
}

fn low_diversity(sample: &[u8]) -> bool {
    let mut seen = [false; 256];
    let mut count = 0;
    for &byte in sample {
        if !seen[byte as usize] {
            seen[byte as usize] = true;
            count += 1;
            if count > 4 {
                return false;
            }
        }
    }
    count >= 2
}

fn fallback<const MODE: u8>(data: &[u8], min: usize, limit: usize, best: usize) -> usize {
    if MODE >= 3 {
        if let Some(cut) = periodic_fallback(data, min, limit) {
            return cut;
        }
    }
    if MODE >= 4 && min >= 16 && limit >= 8192 && low_diversity(&data[limit - 8192..limit]) {
        return rescue_scalar(data, min, limit, RESCUE_THRESHOLD).unwrap_or(best);
    }
    best
}

fn ranked_cut<const MODE: u8>(
    data: &[u8],
    min: usize,
    max: usize,
    threshold: u32,
    ranked: bool,
) -> usize {
    if data.len() <= min {
        return data.len();
    }
    let limit = data.len().min(max);
    let mut best = min;
    let mut best_score = u32::MAX;
    for pos in min..=limit {
        let rank = score(&data[pos - 8..pos]);
        if rank <= threshold {
            return pos;
        }
        // Dernière occurrence du rang minimal : règle R1 figée.
        if rank <= best_score {
            best_score = rank;
            best = pos;
        }
    }
    if ranked && data.len() > max {
        fallback::<MODE>(data, min, limit, best)
    } else {
        limit
    }
}

fn ranked_ranges<const MODE: u8>(
    data: &[u8],
    p: ChunkParams,
    threshold: u32,
    ranked: bool,
) -> Vec<Range<usize>> {
    assert!(p.min >= 8 && p.min <= p.max);
    let mut ranges = Vec::new();
    let mut start = 0;
    while start < data.len() {
        let len = ranked_cut::<MODE>(
            &data[start..],
            p.min as usize,
            p.max as usize,
            threshold,
            ranked,
        );
        ranges.push(start..start + len);
        start += len;
    }
    ranges
}

// Huit positions consécutives, même score et même départage que R1.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn ranked_cut_avx2<const MODE: u8>(
    data: &[u8],
    min: usize,
    max: usize,
    threshold: u32,
) -> usize {
    use std::arch::x86_64::*;

    if data.len() <= min {
        return data.len();
    }
    let limit = data.len().min(max);
    let mut pos = min;
    let mut best = min;
    let mut best_score = u32::MAX;
    let mask_a = _mm256_setr_epi8(
        0, 1, 2, 3, 1, 2, 3, 4, 2, 3, 4, 5, 3, 4, 5, 6, 4, 5, 6, 7, 5, 6, 7, 8, 6, 7, 8, 9, 7, 8,
        9, 10,
    );
    let mask_b = _mm256_add_epi8(mask_a, _mm256_set1_epi8(4));
    let th = _mm256_set1_epi32(threshold as i32);
    let lanes = _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7);
    let mut minima = _mm256_set1_epi32(-1);
    let mut positions = _mm256_setzero_si256();
    // min >= 8 et max <= u32::MAX (profil du banc).
    // Une lecture de 16 octets exige pos + 8 <= data.len(), même
    // si les huit fenêtres utiles ne couvrent que 15 octets.
    while pos <= limit && limit - pos >= 7 && data.len() - pos >= 8 {
        // SAFETY: garde ci-dessus et min >= 8 ; loadu sans alignement requis.
        let raw = unsafe { _mm_loadu_si128(data.as_ptr().add(pos - 8).cast::<__m128i>()) };
        let v = _mm256_broadcastsi128_si256(raw);
        let a = _mm256_shuffle_epi8(v, mask_a);
        let b = _mm256_shuffle_epi8(v, mask_b);
        let rotated = _mm256_or_si256(_mm256_slli_epi32::<13>(b), _mm256_srli_epi32::<19>(b));
        let mut x = _mm256_add_epi32(
            _mm256_xor_si256(a, rotated),
            _mm256_set1_epi32(0x9e37_79b9u32 as i32),
        );
        x = _mm256_xor_si256(x, _mm256_srli_epi32::<16>(x));
        x = _mm256_mullo_epi32(x, _mm256_set1_epi32(0x85eb_ca6bu32 as i32));
        x = _mm256_xor_si256(x, _mm256_srli_epi32::<13>(x));
        x = _mm256_mullo_epi32(x, _mm256_set1_epi32(0xc2b2_ae35u32 as i32));
        x = _mm256_xor_si256(x, _mm256_srli_epi32::<16>(x));
        let hits = _mm256_movemask_ps(_mm256_castsi256_ps(_mm256_cmpeq_epi32(
            _mm256_min_epu32(x, th),
            x,
        ))) as u32;
        if hits != 0 {
            return pos + hits.trailing_zeros() as usize;
        }
        minima = _mm256_min_epu32(minima, x);
        let update = _mm256_cmpeq_epi32(minima, x);
        positions = _mm256_blendv_epi8(
            positions,
            _mm256_add_epi32(_mm256_set1_epi32(pos as i32), lanes),
            update,
        );
        pos += 8;
    }
    let mut ranks = [0u32; 8];
    let mut offsets = [0u32; 8];
    // SAFETY: chaque tableau contient exactement 32 octets inscriptibles.
    unsafe {
        _mm256_storeu_si256(ranks.as_mut_ptr().cast::<__m256i>(), minima);
        _mm256_storeu_si256(offsets.as_mut_ptr().cast::<__m256i>(), positions);
    }
    for (rank, offset) in ranks.into_iter().zip(offsets) {
        let p = offset as usize;
        if p != 0 && (rank < best_score || (rank == best_score && p > best)) {
            best_score = rank;
            best = p;
        }
    }
    // Fin scalaire, notamment lorsque le chargement de 16 octets dépasserait EOF.
    for p in pos..=limit {
        let rank = score(&data[p - 8..p]);
        if rank <= threshold {
            return p;
        }
        if rank <= best_score {
            best_score = rank;
            best = p;
        }
    }
    if data.len() > max {
        if MODE == 5 {
            // SAFETY: mêmes bornes et capacité AVX2 que cette fonction.
            return unsafe { fallback_optimized(data, min, limit, best) };
        }
        fallback::<MODE>(data, min, limit, best)
    } else {
        limit
    }
}

// Optimisation de la rotation : les indices restent dans [0, 2*n).
fn least_rotation_fast(motif: &[u8]) -> usize {
    let n = motif.len();
    let (mut i, mut j, mut k) = (0, 1, 0);
    while i < n && j < n && k < n {
        let a = i + k;
        let b = j + k;
        let a = if a >= n { a - n } else { a };
        let b = if b >= n { b - n } else { b };
        match motif[a].cmp(&motif[b]) {
            std::cmp::Ordering::Equal => k += 1,
            std::cmp::Ordering::Greater => {
                i += k + 1;
                if i == j {
                    i += 1;
                }
                k = 0;
            }
            std::cmp::Ordering::Less => {
                j += k + 1;
                if i == j {
                    j += 1;
                }
                k = 0;
            }
        }
    }
    i.min(j)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn periodic_fallback_avx2(data: &[u8], min: usize, limit: usize) -> Option<usize> {
    use std::arch::x86_64::*;

    let start = limit.checked_sub(8192)?;
    let sample = data.get(start..limit)?;
    let prefix = &sample[..8];
    let first = _mm256_set1_epi8(sample[0] as i8);
    let mut candidates = 0;
    for base in (1..=4096).step_by(32) {
        // SAFETY: base <= 4065, sample a exactement 8192 octets.
        let v = unsafe { _mm256_loadu_si256(sample.as_ptr().add(base).cast::<__m256i>()) };
        let mut hits = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v, first)) as u32;
        while hits != 0 {
            let p = base + hits.trailing_zeros() as usize;
            hits &= hits - 1;
            if &sample[p..p + 8] != prefix {
                continue;
            }
            candidates += 1;
            if sample[p..] == sample[..8192 - p] {
                let shift = least_rotation_fast(&sample[..p]);
                let cut = limit - (8192 - shift) % p;
                return (cut >= min).then_some(cut);
            }
            if candidates == 8 {
                return None;
            }
        }
    }
    None
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
fn vector_mix(mut x: std::arch::x86_64::__m256i) -> std::arch::x86_64::__m256i {
    use std::arch::x86_64::*;
    x = _mm256_xor_si256(x, _mm256_srli_epi32::<16>(x));
    x = _mm256_mullo_epi32(x, _mm256_set1_epi32(0x85eb_ca6bu32 as i32));
    x = _mm256_xor_si256(x, _mm256_srli_epi32::<13>(x));
    x = _mm256_mullo_epi32(x, _mm256_set1_epi32(0xc2b2_ae35u32 as i32));
    _mm256_xor_si256(x, _mm256_srli_epi32::<16>(x))
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn vector_score(ptr: *const u8) -> std::arch::x86_64::__m256i {
    use std::arch::x86_64::*;
    let mask_a = _mm256_setr_epi8(
        0, 1, 2, 3, 1, 2, 3, 4, 2, 3, 4, 5, 3, 4, 5, 6, 4, 5, 6, 7, 5, 6, 7, 8, 6, 7, 8, 9, 7, 8,
        9, 10,
    );
    let mask_b = _mm256_add_epi8(mask_a, _mm256_set1_epi8(4));
    // SAFETY: l'appelant garantit 16 octets lisibles à ptr.
    let raw = unsafe { _mm_loadu_si128(ptr.cast::<__m128i>()) };
    let v = _mm256_broadcastsi128_si256(raw);
    let a = _mm256_shuffle_epi8(v, mask_a);
    let b = _mm256_shuffle_epi8(v, mask_b);
    let rotated = _mm256_or_si256(_mm256_slli_epi32::<13>(b), _mm256_srli_epi32::<19>(b));
    vector_mix(_mm256_add_epi32(
        _mm256_xor_si256(a, rotated),
        _mm256_set1_epi32(0x9e37_79b9u32 as i32),
    ))
}

fn rescue_scalar(data: &[u8], min: usize, limit: usize, threshold: u32) -> Option<usize> {
    (min..=limit).find(|&pos| extended_score(&data[pos - 16..pos]) <= threshold)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn rescue_avx2(data: &[u8], min: usize, limit: usize, threshold: u32) -> Option<usize> {
    use std::arch::x86_64::*;

    let mut pos = min;
    if pos <= limit && limit - pos >= 7 && data.len() - pos >= 8 {
        // SAFETY: min >= 16 ; la première lecture se termine à pos.
        let mut left = unsafe { vector_score(data.as_ptr().add(pos - 16)) };
        let th = _mm256_set1_epi32(threshold as i32);
        while pos <= limit && limit - pos >= 7 && data.len() - pos >= 8 {
            // SAFETY: la garde garantit pos+8 <= data.len().
            let right = unsafe { vector_score(data.as_ptr().add(pos - 8)) };
            let rotated = _mm256_or_si256(
                _mm256_slli_epi32::<7>(right),
                _mm256_srli_epi32::<25>(right),
            );
            let x = vector_mix(_mm256_xor_si256(
                _mm256_xor_si256(left, rotated),
                _mm256_set1_epi32(0x243f_6a88),
            ));
            let hits = _mm256_movemask_ps(_mm256_castsi256_ps(_mm256_cmpeq_epi32(
                _mm256_min_epu32(x, th),
                x,
            ))) as u32;
            if hits != 0 {
                return Some(pos + hits.trailing_zeros() as usize);
            }
            // Les huit scores de droite deviennent ceux de gauche du lot suivant.
            left = right;
            pos += 8;
        }
    }
    rescue_scalar(data, pos, limit, threshold)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn fallback_optimized(data: &[u8], min: usize, limit: usize, best: usize) -> usize {
    // SAFETY: appel depuis ranked_cut_avx2, AVX2 disponible.
    if let Some(cut) = unsafe { periodic_fallback_avx2(data, min, limit) } {
        return cut;
    }
    if min >= 16 && limit >= 8192 && low_diversity(&data[limit - 8192..limit]) {
        // SAFETY: min >= 16, limit <= data.len(), AVX2 disponible.
        return unsafe { rescue_avx2(data, min, limit, RESCUE_THRESHOLD) }.unwrap_or(best);
    }
    best
}

fn ranked_backend() -> &'static str {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        return "avx2";
    }
    "scalar-fallback"
}

fn ranked_accelerated<const MODE: u8>(data: &[u8], p: ChunkParams) -> Vec<Range<usize>> {
    assert!(p.min >= 8 && p.min <= p.max);
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        let mut ranges = Vec::new();
        let mut start = 0;
        while start < data.len() {
            // SAFETY: détection dynamique AVX2, min >= 8, max u32.
            let n = unsafe {
                ranked_cut_avx2::<MODE>(
                    &data[start..],
                    p.min as usize,
                    p.max as usize,
                    RANKED_THRESHOLD,
                )
            };
            ranges.push(start..start + n);
            start += n;
        }
        return ranges;
    }
    ranked_ranges::<MODE>(data, p, RANKED_THRESHOLD, true)
}

// Le flux reste indépendant de la granularité des lectures de Read.
#[derive(Default, serde::Serialize)]
struct StreamStats {
    bytes: u64,
    chunks: u64,
    read_calls: u64,
    interrupted: u64,
    copied_bytes: u64,
    peak_live_bytes: usize,
    buffer_capacity: usize,
}

fn ranked_stream<R: Read, F: FnMut(u64, &[u8]) -> Result<()>>(
    mut source: R,
    p: ChunkParams,
    accelerated: bool,
    mut emit: F,
) -> Result<StreamStats> {
    p.validate()?;
    let min = p.min as usize;
    let max = p.max as usize;
    // Limite volontaire du banc, indépendante de la taille du fichier.
    if min < 16 || max > MAX_FILE {
        bail!("profil streaming expérimental non pris en charge");
    }
    let lookahead = max.checked_add(1).context("fenêtre excessive")?;
    let capacity = lookahead.checked_mul(2).context("tampon excessif")?;
    let mut buffer = Vec::new();
    buffer.try_reserve_exact(capacity)?;
    buffer.resize(capacity, 0u8);
    let mut stats = StreamStats {
        buffer_capacity: buffer.capacity(),
        ..StreamStats::default()
    };
    let (mut start, mut end) = (0, 0);
    let mut eof = false;
    #[cfg(target_arch = "x86_64")]
    let avx2 = accelerated && std::is_x86_feature_detected!("avx2");
    #[cfg(not(target_arch = "x86_64"))]
    let _ = accelerated;
    loop {
        while end - start < lookahead && !eof {
            if end == buffer.len() {
                let available = end - start;
                buffer.copy_within(start..end, 0);
                stats.copied_bytes = stats.copied_bytes.saturating_add(available as u64);
                start = 0;
                end = available;
            }
            stats.read_calls = stats.read_calls.saturating_add(1);
            match source.read(&mut buffer[end..]) {
                Ok(0) => eof = true,
                Ok(n) => {
                    if n > buffer.len() - end {
                        bail!("lecteur Read non conforme");
                    }
                    end += n;
                    stats.peak_live_bytes = stats.peak_live_bytes.max(end - start);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {
                    stats.interrupted = stats.interrupted.saturating_add(1);
                }
                Err(e) => return Err(e.into()),
            }
        }
        if start == end {
            return Ok(stats);
        }
        // max+1 distingue un suffixe à EOF d'une fenêtre non terminale.
        let window = &buffer[start..start + (end - start).min(lookahead)];
        #[cfg(target_arch = "x86_64")]
        let n = if avx2 {
            // SAFETY: AVX2 détecté, profil validé, tranche dans le tampon.
            unsafe { ranked_cut_avx2::<5>(window, min, max, RANKED_THRESHOLD) }
        } else {
            ranked_cut::<4>(window, min, max, RANKED_THRESHOLD, true)
        };
        #[cfg(not(target_arch = "x86_64"))]
        let n = ranked_cut::<4>(window, min, max, RANKED_THRESHOLD, true);
        if n == 0 || n > max || n > window.len() || (n < min && n != window.len()) {
            bail!("frontière streaming invalide");
        }
        let next = stats
            .bytes
            .checked_add(n as u64)
            .context("offset u64 dépassé")?;
        // Le callback emprunte le chunk, sans allocation par chunk du lecteur.
        emit(stats.bytes, &window[..n])?;
        stats.bytes = next;
        stats.chunks = stats.chunks.saturating_add(1);
        start += n;
    }
}

struct LimitedReader<R> {
    inner: R,
    step: usize,
}

impl<R: Read> Read for LimitedReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = buf.len().min(self.step);
        self.inner.read(&mut buf[..n])
    }
}

fn verify_stream<R: Read>(
    source: R,
    bytes: &[u8],
    ranges: &[Range<usize>],
    p: ChunkParams,
    accelerated: bool,
    step: usize,
    source_name: &str,
) -> Result<Value> {
    let mut index = 0;
    let mut ends = Vec::new();
    let mut hash = blake3::Hasher::new();
    let stats = ranked_stream(
        LimitedReader {
            inner: source,
            step,
        },
        p,
        accelerated,
        |offset, chunk| {
            let r = ranges
                .get(index)
                .context("chunk streaming supplémentaire")?;
            if offset != r.start as u64 || chunk != &bytes[r.clone()] {
                bail!("divergence streaming à la frontière {}", r.start);
            }
            hash.update(chunk);
            ends.push(r.end);
            index += 1;
            Ok(())
        },
    )?;
    if index != ranges.len() || stats.bytes != bytes.len() as u64 {
        bail!("couverture streaming incomplète");
    }
    Ok(json!({
        "source": source_name,
        "accelerated": accelerated,
        "read_step": step,
        "end_offsets": ends,
        "blake3": hash.finalize().to_hex().to_string(),
        "stats": stats,
    }))
}

fn seq_cutpoint(
    data: &[u8],
    min: usize,
    max: usize,
    threshold: usize,
    trigger: usize,
    jump: usize,
) -> usize {
    let end = data.len().min(max);
    let mut i = min;
    let mut rising = 0;
    let mut opposing = 0;
    while i < end {
        match data[i].cmp(&data[i - 1]) {
            std::cmp::Ordering::Equal => {}
            std::cmp::Ordering::Greater => {
                rising += 1;
                if rising == threshold {
                    return i;
                }
            }
            std::cmp::Ordering::Less => {
                rising = 0;
                opposing += 1;
                if opposing == trigger {
                    opposing = 0;
                    i += jump;
                }
            }
        }
        i += 1;
    }
    end
}

fn seq_ranges(data: &[u8], p: ChunkParams) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut start = 0;
    while start < data.len() {
        let n = seq_cutpoint(
            &data[start..],
            p.min as usize,
            p.max as usize,
            SEQ_THRESHOLD,
            SEQ_TRIGGER,
            SEQ_JUMP,
        );
        ranges.push(start..start + n);
        start += n;
    }
    ranges
}

/// Région inchangée : intervalle de la base et position dans la variante.
type Region = (Range<usize>, usize);

fn unchanged_regions(
    variant: &str,
    base: &[u8],
    bytes: &[u8],
    edits: &Edits,
) -> Result<Vec<Region>> {
    let n = base.len();
    let regions = match variant {
        "insert.bin" => {
            let e = &edits.insert;
            if e.at > n || e.bytes == 0 || n.checked_add(e.bytes) != Some(bytes.len()) {
                bail!("insertion incohérente");
            }
            vec![(0..e.at, 0), (e.at..n, e.at + e.bytes)]
        }
        "delete.bin" => {
            let e = &edits.delete;
            let end = e.at.checked_add(e.bytes).context("offset de suppression")?;
            if end > n || e.bytes == 0 || n.checked_sub(e.bytes) != Some(bytes.len()) {
                bail!("suppression incohérente");
            }
            vec![(0..e.at, 0), (end..n, e.at)]
        }
        "move.bin" => {
            let e = &edits.moved;
            let end = e
                .from
                .checked_add(e.bytes)
                .context("offset de déplacement")?;
            if e.bytes == 0
                || end > e.to_base
                || e.to_base > n
                || e.to_base.checked_sub(e.bytes) != Some(e.to_after_removal)
                || bytes.len() != n
            {
                bail!("déplacement incohérent");
            }
            vec![
                (0..e.from, 0),
                (end..e.to_base, e.from),
                (e.from..end, e.to_after_removal),
                (e.to_base..n, e.to_base),
            ]
        }
        _ => bail!("variante sans édition"),
    };
    for (r, start) in &regions {
        if base.get(r.clone()) != bytes.get(*start..*start + r.len()) {
            bail!("région inchangée incompatible avec le manifeste");
        }
    }
    Ok(regions)
}

/// Compare les frontières strictement intérieures de chaque région inchangée.
/// Le décalage d'une insertion ou suppression est compensé avant comparaison.
fn locality(base: &[Range<usize>], changed: &[Range<usize>], regions: &[Region]) -> Value {
    let mut result = Vec::new();
    for (region, start) in regions {
        let a: BTreeSet<_> = base
            .iter()
            .map(|r| r.end)
            .filter(|&end| region.start < end && end < region.end)
            .map(|end| end - region.start)
            .collect();
        let b: BTreeSet<_> = changed
            .iter()
            .map(|r| r.end)
            .filter(|&end| *start < end && end < *start + region.len())
            .map(|end| end - *start)
            .collect();
        let last_difference = a.symmetric_difference(&b).last().copied();
        let stable = a
            .intersection(&b)
            .copied()
            .find(|&offset| last_difference.is_none_or(|last| offset > last));
        result.push(json!({
            "base_start": region.start,
            "variant_start": start,
            "bytes": region.len(),
            "base_boundaries": a.len(),
            "variant_boundaries": b.len(),
            "matched_boundaries": a.intersection(&b).count(),
            "lost_boundaries": a.difference(&b).count(),
            "new_boundaries": b.difference(&a).count(),
            "first_common_boundary_bytes": a.intersection(&b).next(),
            "stable_suffix_boundary_bytes": stable
        }));
    }
    json!({
        "method": "interior-boundaries-after-coordinate-mapping/v1",
        "regions": result
    })
}

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn provenance() -> Result<Value> {
    let dirty = git(&["status", "--porcelain", "--untracked-files=normal"]);
    let state = match dirty.as_deref() {
        Some("") => "clean",
        Some(_) => "dirty",
        None => "unknown",
    };
    let executable = fs::read(std::env::current_exe()?)?;
    Ok(json!({
        "checkout_at_run": git(&["rev-parse", "HEAD"]),
        "checkout_state_at_run": state,
        "executable_blake3": blake3::hash(&executable).to_hex().to_string(),
        "rustc_at_build": env!("THOLOS_BENCH_RUSTC"),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "logical_cpus_available": std::thread::available_parallelism().ok().map(|n| n.get()),
        "ci_run_id": std::env::var("GITHUB_RUN_ID").ok(),
        "ci_run_attempt": std::env::var("GITHUB_RUN_ATTEMPT").ok(),
        "ci_sha": std::env::var("GITHUB_SHA").ok()
    }))
}

#[derive(Clone, Copy)]
enum Algorithm {
    Fixed,
    FastCdc,
    SeqScalar,
    LocalThreshold,
    RankedR1,
    RankedAccelerated,
    RankedR3,
    RankedR3Accelerated,
    RankedR4,
    RankedR4Accelerated,
    RankedR4Optimized,
}

impl Algorithm {
    fn name(self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::FastCdc => "fastcdc-v2020-production",
            Self::SeqScalar => "seqcdc-scalar-rust-candidate",
            Self::LocalThreshold => "local-score-threshold-control",
            Self::RankedR1 => "tholoscdc-ranked-r1",
            Self::RankedAccelerated => "tholoscdc-ranked-r1-accelerated",
            Self::RankedR3 => "tholoscdc-ranked-r3",
            Self::RankedR3Accelerated => "tholoscdc-ranked-r3-accelerated",
            Self::RankedR4 => "tholoscdc-ranked-r4",
            Self::RankedR4Accelerated => "tholoscdc-ranked-r4-accelerated",
            Self::RankedR4Optimized => "tholoscdc-ranked-r4-optimized",
        }
    }

    fn ranges(self, bytes: &[u8], p: ChunkParams) -> Vec<Range<usize>> {
        match self {
            Self::Fixed => (0..bytes.len())
                .step_by(p.avg as usize)
                .map(|start| start..(start + p.avg as usize).min(bytes.len()))
                .collect(),
            Self::FastCdc => split(bytes, p),
            Self::SeqScalar => seq_ranges(bytes, p),
            Self::LocalThreshold => ranked_ranges::<1>(bytes, p, LOCAL_THRESHOLD, false),
            Self::RankedR1 => ranked_ranges::<1>(bytes, p, RANKED_THRESHOLD, true),
            Self::RankedAccelerated => ranked_accelerated::<1>(bytes, p),
            Self::RankedR3 => ranked_ranges::<3>(bytes, p, RANKED_THRESHOLD, true),
            Self::RankedR3Accelerated => ranked_accelerated::<3>(bytes, p),
            Self::RankedR4 => ranked_ranges::<4>(bytes, p, RANKED_THRESHOLD, true),
            Self::RankedR4Accelerated => ranked_accelerated::<4>(bytes, p),
            Self::RankedR4Optimized => ranked_accelerated::<5>(bytes, p),
        }
    }
}

fn validate_ranges(ranges: &[Range<usize>], len: usize, p: ChunkParams) -> Result<()> {
    let mut end = 0;
    for (i, range) in ranges.iter().enumerate() {
        let n = range.len();
        if range.start != end
            || range.end > len
            || n == 0
            || n > p.max as usize
            || (i + 1 < ranges.len() && n < p.min as usize)
        {
            bail!("frontières invalides");
        }
        end = range.end;
    }
    if end != len {
        bail!("couverture incomplète");
    }
    Ok(())
}

fn keys(bytes: &[u8], ranges: &[Range<usize>]) -> Vec<ChunkKey> {
    ranges
        .iter()
        .map(|r| (*blake3::hash(&bytes[r.clone()]).as_bytes(), r.len()))
        .collect()
}

fn reuse(keys: &[ChunkKey], base: &Index) -> (usize, usize, usize) {
    let logical = keys.iter().filter(|k| base.contains(*k)).map(|k| k.1).sum();
    let unique: Index = keys.iter().copied().collect();
    let unique_reused = unique.intersection(base).map(|k| k.1).sum();
    let unique_total = unique.iter().map(|k| k.1).sum();
    (logical, unique_reused, unique_total)
}

fn read_entry(root: &Path, entry: &Entry) -> Result<Vec<u8>> {
    if !VARIANTS.contains(&entry.path.as_str()) || entry.bytes > MAX_FILE {
        bail!("entrée corpus CDC invalide");
    }
    let path = root.join(&entry.path);
    let meta = fs::symlink_metadata(&path)?;
    if !meta.is_file() || meta.len() != entry.bytes as u64 {
        bail!("taille ou type invalide : {}", path.display());
    }
    let bytes = fs::read(&path)?;
    if bytes.len() != entry.bytes || blake3::hash(&bytes).to_hex().as_str() != entry.blake3 {
        bail!("empreinte invalide : {}", path.display());
    }
    Ok(bytes)
}

fn summarize(
    alg: Algorithm,
    bytes: &[u8],
    ranges: &[Range<usize>],
    times: &[u64],
    base: &Index,
    p: ChunkParams,
) -> Value {
    let ids = keys(bytes, ranges);
    let (logical, unique_reused, unique_total) = reuse(&ids, base);
    let lengths: Vec<usize> = ranges.iter().map(|r| r.len()).collect();
    let n = lengths.len();
    let mean = bytes.len() as f64 / n.max(1) as f64;
    let variance = lengths
        .iter()
        .map(|&len| (len as f64 - mean).powi(2))
        .sum::<f64>()
        / n.max(1) as f64;
    let forced_or_natural_max = lengths.iter().filter(|&&len| len == p.max as usize).count();
    let mut sorted = lengths.clone();
    sorted.sort_unstable();
    let p95 = if sorted.is_empty() {
        None
    } else {
        Some(sorted[(95 * sorted.len()).div_ceil(100) - 1])
    };
    json!({
        "algorithm": alg.name(),
        "bytes": bytes.len(),
        "chunk_count": n,
        "mean_chunk_bytes": mean,
        "variance_chunk_bytes_squared": variance,
        "p95_chunk_bytes": p95,
        "max_sized_chunks": forced_or_natural_max,
        "end_offsets": ranges.iter().map(|r| r.end).collect::<Vec<_>>(),
        "chunking_ns": times,
        "logical_reused_bytes": logical,
        "unique_reused_bytes": unique_reused,
        "unique_total_bytes": unique_total
    })
}

const ALGORITHMS: [Algorithm; 3] = [Algorithm::Fixed, Algorithm::FastCdc, Algorithm::SeqScalar];

const RANKED_ALGORITHMS: [Algorithm; 11] = [
    Algorithm::Fixed,
    Algorithm::FastCdc,
    Algorithm::SeqScalar,
    Algorithm::LocalThreshold,
    Algorithm::RankedR1,
    Algorithm::RankedAccelerated,
    Algorithm::RankedR3,
    Algorithm::RankedR3Accelerated,
    Algorithm::RankedR4,
    Algorithm::RankedR4Accelerated,
    Algorithm::RankedR4Optimized,
];

fn compare(
    bytes: &[u8],
    p: ChunkParams,
    reps: usize,
    algorithms: &[Algorithm],
) -> Result<Vec<Observation>> {
    let expected: Vec<_> = algorithms.iter().map(|a| a.ranges(bytes, p)).collect();
    for ranges in &expected {
        validate_ranges(ranges, bytes.len(), p)?;
    }
    if algorithms.len() == RANKED_ALGORITHMS.len() {
        for (scalar, accelerated) in [(4, 5), (6, 7), (8, 9), (8, 10)] {
            if expected[scalar] != expected[accelerated] {
                bail!("divergence scalaire / accéléré");
            }
        }
    }
    let mut times = vec![Vec::new(); algorithms.len()];
    for round in 0..reps {
        for j in 0..algorithms.len() {
            let i = (j + round) % algorithms.len();
            let start = Instant::now();
            let ranges = black_box(algorithms[i].ranges(black_box(bytes), p));
            times[i].push(start.elapsed().as_nanos() as u64);
            if ranges != expected[i] {
                bail!("découpage non déterministe");
            }
        }
    }
    Ok(expected.into_iter().zip(times).collect())
}

fn run(args: Args) -> Result<()> {
    if !(1..=31).contains(&args.repetitions) {
        bail!("répétitions attendues : 1 à 31");
    }
    let manifest_bytes = fs::read(&args.manifest)?;
    let manifest: Manifest = serde_json::from_slice(&manifest_bytes)?;
    if manifest.schema != "tholos-cdc-corpus/1" || manifest.cases.is_empty() {
        bail!("manifeste CDC non pris en charge");
    }
    let root = args.manifest.parent().context("répertoire du manifeste")?;
    let p = ChunkParams::default();
    p.validate()?;
    let provenance = provenance()?;
    let algorithms = if args.ranked {
        &RANKED_ALGORITHMS[..]
    } else {
        &ALGORITHMS[..]
    };
    let mut seen = BTreeSet::new();
    let mut results = Vec::new();
    for case in &manifest.cases {
        if case.directory != format!("{}-{}", case.kind, case.seed)
            || !case
                .directory
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            || !seen.insert(case.directory.as_str())
            || case.files.len() != VARIANTS.len()
        {
            bail!("cas CDC invalide ou dupliqué");
        }
        let dir = root.join(&case.directory);
        if !fs::symlink_metadata(&dir)?.is_dir() {
            bail!("répertoire CDC invalide");
        }
        let mut bases = vec![Index::new(); algorithms.len()];
        let mut base_bytes = Vec::new();
        let mut base_ranges = vec![Vec::new(); algorithms.len()];
        for variant in VARIANTS {
            let mut entries = case.files.iter().filter(|e| e.path == variant);
            let entry = entries.next().context("variante manquante")?;
            if entries.next().is_some() {
                bail!("variante dupliquée");
            }
            let bytes = read_entry(&dir, entry)?;
            let regions = if variant == "base.bin" {
                None
            } else {
                Some(unchanged_regions(
                    variant,
                    &base_bytes,
                    &bytes,
                    &case.edits,
                )?)
            };
            let comparisons = compare(&bytes, p, args.repetitions, algorithms)?;
            let mut observations = Vec::new();
            for (i, (ranges, times)) in comparisons.iter().enumerate() {
                if variant == "base.bin" {
                    bases[i] = keys(&bytes, ranges).into_iter().collect();
                    base_ranges[i] = ranges.clone();
                }
                let alg = algorithms[i];
                let mut observation = summarize(alg, &bytes, ranges, times, &bases[i], p);
                observation["locality"] = regions
                    .as_ref()
                    .map_or(Value::Null, |r| locality(&base_ranges[i], ranges, r));
                observations.push(observation);
            }
            let streaming = if args.ranked {
                let ranges = &comparisons[10].0;
                let mut checks = Vec::new();
                for accelerated in [false, true] {
                    for step in [31, 4096, 65536, 1048576] {
                        checks.push(verify_stream(
                            bytes.as_slice(),
                            &bytes,
                            ranges,
                            p,
                            accelerated,
                            step,
                            "slice",
                        )?);
                    }
                }
                checks.push(verify_stream(
                    fs::File::open(dir.join(variant))?,
                    &bytes,
                    ranges,
                    p,
                    true,
                    65536,
                    "file",
                )?);
                Some(checks)
            } else {
                None
            };
            if variant == "base.bin" {
                base_bytes = bytes;
            }
            results.push(json!({
                "case": case.directory,
                "kind": case.kind,
                "seed": case.seed,
                "variant": variant,
                "blake3": entry.blake3,
                "observations": observations,
                "streaming": streaming
            }));
        }
    }
    let doc = json!({
        "schema": "tholos-cdc-comparison/1",
        "manifest_blake3": blake3::hash(&manifest_bytes).to_hex().to_string(),
        "profile": manifest.profile,
        "parameters": {"min": p.min, "avg": p.avg, "max": p.max},
        "seqcdc_parameters": {
            "threshold": SEQ_THRESHOLD,
            "trigger": SEQ_TRIGGER,
            "jump": SEQ_JUMP,
            "mode": "inc",
            "reference_commit": "8e2697cbf6332ac5da6dc615bfab82a720e820e4"
        },
        "ranked_parameters": args.ranked.then(|| json!({
            "window": 8, "threshold_control": LOCAL_THRESHOLD,
            "threshold_r1": RANKED_THRESHOLD, "fallback": "last-minimum-rank",
            "eof": "first-anchor-or-eof", "calibrated_target": 131072,
            "accelerated_backend": ranked_backend(),
            "r3_periodic_sample": 8192, "r3_max_period": 4096, "r3_max_candidates": 8,
            "r4_window": 16, "r4_threshold": RESCUE_THRESHOLD, "r4_max_symbols": 4
        })),
        "repetitions": args.repetitions,
        "cache_policy": "in-memory, OS cache uncontrolled",
        "provenance": provenance,
        "results": results
    });
    fs::write(&args.out, serde_json::to_string_pretty(&doc)?)?;
    Ok(())
}

fn main() -> Result<()> {
    let args = Args::parse();
    #[cfg(feature = "experimental-archive")]
    if args.archive_probe {
        if args.database_snapshots {
            return archive_probe::database_snapshots(&args.manifest, &args.out);
        }
        if args.real_versions {
            return archive_probe::real_versions(&args.manifest, &args.out);
        }
        if args.matched_size {
            return archive_probe::matched(&args.manifest, &args.out);
        }
        return archive_probe::run(&args.manifest, &args.out, args.real_source.as_deref());
    }
    if args.dedup_pipeline {
        dedup_pipeline::run(&args.manifest, &args.out)
    } else if args.pipeline {
        pipeline::run(&args.manifest, &args.out)
    } else {
        run(args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_and_determinism() {
        let p = ChunkParams::default();
        for len in [0, 1, p.min as usize, p.max as usize + 1] {
            let bytes = vec![0; len];
            let results = compare(&bytes, p, 2, &RANKED_ALGORITHMS).unwrap();
            assert!(results.iter().all(|(_, ns)| ns.len() == 2));
            for (ranges, _) in results {
                validate_ranges(&ranges, len, p).unwrap();
            }
        }
    }

    #[test]
    fn ranked_golden_vectors() {
        // Vecteurs indépendants générés par l'oracle NumPy.
        assert_eq!(score(&[0; 8]), 2_462_723_854);
        let data: Vec<u8> = (0..1024).map(|i| (i % 256) as u8).collect();
        assert_eq!(score(&data[..8]), 747_723_274);
        let p = ChunkParams {
            min: 64,
            avg: 128,
            max: 256,
        };
        let ends: Vec<_> = ranked_ranges::<1>(&data, p, 0, true)
            .iter()
            .map(|r| r.end)
            .collect();
        assert_eq!(ends, [146, 402, 658, 914, 1024]);
        let ends: Vec<_> = ranked_ranges::<1>(&data, p, 0x0100_0000, true)
            .iter()
            .map(|r| r.end)
            .collect();
        assert_eq!(ends, [146, 247, 402, 503, 658, 759, 914, 1015, 1024]);
        let zeros = vec![0; 1024];
        let ends: Vec<_> = ranked_ranges::<1>(&zeros, p, 0, true)
            .iter()
            .map(|r| r.end)
            .collect();
        assert_eq!(ends, [256, 512, 768, 1024]);
    }

    #[test]
    fn ranked_accelerated_matches_scalar() {
        let mut rng = 61104u64;
        for kind in 0..5 {
            for n in 0..=1024 {
                let data: Vec<u8> = (0..n)
                    .map(|i| {
                        rng ^= rng << 13;
                        rng ^= rng >> 7;
                        rng ^= rng << 17;
                        match kind {
                            0 => 0,
                            1 => 170,
                            2 => (i % 17) as u8,
                            3 => (rng % 4) as u8,
                            _ => rng as u8,
                        }
                    })
                    .collect();
                #[cfg(target_arch = "x86_64")]
                if std::is_x86_feature_detected!("avx2") {
                    for min in [8, 16, 64, 128] {
                        for max in [127, 128, 255, 256, 511, 512, 513] {
                            if min > max {
                                continue;
                            }
                            for threshold in [0, RANKED_THRESHOLD, 0x0100_0000, u32::MAX] {
                                // SAFETY: AVX2 détecté et tailles valides.
                                let got =
                                    unsafe { ranked_cut_avx2::<1>(&data, min, max, threshold) };
                                assert_eq!(got, ranked_cut::<1>(&data, min, max, threshold, true));
                            }
                        }
                    }
                }
                let p = ChunkParams {
                    min: 64,
                    avg: 128,
                    max: 256,
                };
                assert_eq!(
                    ranked_accelerated::<1>(&data, p),
                    ranked_ranges::<1>(&data, p, RANKED_THRESHOLD, true)
                );
            }
        }
    }

    #[test]
    fn periodic_fallback_exact_and_bounded() {
        let p = ChunkParams::default();
        let limit = p.max as usize;
        let zero = vec![0; limit + 1];
        assert_eq!(periodic_fallback(&zero, p.min as usize, limit), Some(limit));
        let data: Vec<u8> = (0..limit + 1).map(|i| (i % 17) as u8).collect();
        let cut = limit - limit % 17;
        assert_eq!(periodic_fallback(&data, p.min as usize, limit), Some(cut));
        if cut < limit {
            assert_eq!(periodic_fallback(&data, cut + 1, limit), None);
        }
        let mut motif = vec![1; 4096];
        motif[123] = 0;
        let adversarial: Vec<u8> = motif.iter().copied().cycle().take(limit + 1).collect();
        // La limite d'essais peut manquer une période réelle.
        assert_eq!(periodic_fallback(&adversarial, p.min as usize, limit), None);
        motif[..8].copy_from_slice(&[2, 3, 4, 5, 6, 7, 8, 9]);
        let repeated: Vec<u8> = motif.iter().copied().cycle().take(limit + 1).collect();
        let cut = limit - 4096 + 123;
        assert_eq!(
            periodic_fallback(&repeated, p.min as usize, limit),
            Some(cut)
        );
        let mut nonperiodic = vec![0; limit + 1];
        nonperiodic[limit - 8192] = 123;
        assert_eq!(periodic_fallback(&nonperiodic, p.min as usize, limit), None);
        assert_eq!(periodic_fallback(&zero, 8, 100), None);
        for bytes in [&zero, &data, &repeated, &nonperiodic] {
            let scalar = ranked_ranges::<3>(bytes, p, RANKED_THRESHOLD, true);
            assert_eq!(ranked_accelerated::<3>(bytes, p), scalar);
            validate_ranges(&scalar, bytes.len(), p).unwrap();
        }
    }

    #[test]
    fn rescue_low_diversity_matches_independent_oracle() {
        let pattern: Vec<u8> = (0..16).collect();
        assert_eq!(extended_score(&pattern), 496_826_118);
        assert_eq!(extended_score(&[0; 16]), 3_784_228_068);
        assert!(!low_diversity(&[0; 8192]));
        assert!(low_diversity(&[1, 200, 17, 91]));
        assert!(!low_diversity(&[0, 1, 2, 3, 4]));
        let mut state = 11u64.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let data: Vec<u8> = (0..(1 << 20))
            .map(|_| {
                state ^= state >> 12;
                state ^= state << 25;
                state ^= state >> 27;
                (state.wrapping_mul(0x2545_f491_4f6c_dd1d) % 4) as u8
            })
            .collect();
        let p = ChunkParams::default();
        let ranges = ranked_ranges::<4>(&data, p, RANKED_THRESHOLD, true);
        let ends: Vec<_> = ranges.iter().map(|r| r.end).collect();
        assert_eq!(
            ends,
            [167471, 316336, 520955, 599192, 772828, 889269, 1048576]
        );
        assert_eq!(ranked_accelerated::<4>(&data, p), ranges);
        validate_ranges(&ranges, data.len(), p).unwrap();
    }

    #[test]
    fn optimized_fallbacks_match_scalar() {
        let mut rng = 61204u64;
        for kind in 0..5 {
            for n in 16..=1024 {
                let bytes: Vec<u8> = (0..n)
                    .map(|i| {
                        rng ^= rng << 13;
                        rng ^= rng >> 7;
                        rng ^= rng << 17;
                        match kind {
                            0 => 0,
                            1 => (i % 17) as u8,
                            2 => (rng % 4) as u8,
                            3 => rng as u8,
                            _ => 170,
                        }
                    })
                    .collect();
                #[cfg(target_arch = "x86_64")]
                if std::is_x86_feature_detected!("avx2") {
                    for min in [16, 17, 32, 64, 128] {
                        for limit in [127, 128, 255, 256, 511, 512, 513, 1024] {
                            if min > limit || limit > n {
                                continue;
                            }
                            for threshold in [0, RESCUE_THRESHOLD, 0x0100_0000, u32::MAX] {
                                // SAFETY: bornes vérifiées et AVX2 détecté.
                                let got = unsafe { rescue_avx2(&bytes, min, limit, threshold) };
                                assert_eq!(got, rescue_scalar(&bytes, min, limit, threshold));
                            }
                        }
                    }
                }
            }
        }
        for period in 1..=4096 {
            for kind in 0..3 {
                let motif: Vec<u8> = (0..period)
                    .map(|_| {
                        rng ^= rng << 13;
                        rng ^= rng >> 7;
                        rng ^= rng << 17;
                        match kind {
                            0 => rng as u8,
                            1 => (rng % 4) as u8,
                            _ => 1,
                        }
                    })
                    .collect();
                assert_eq!(least_rotation_fast(&motif), least_rotation(&motif));
                let mut bytes: Vec<u8> = motif.iter().copied().cycle().take(8192).collect();
                for _ in 0..2 {
                    #[cfg(target_arch = "x86_64")]
                    if std::is_x86_feature_detected!("avx2") {
                        // SAFETY: AVX2 détecté, échantillon de 8192 octets.
                        let got = unsafe { periodic_fallback_avx2(&bytes, 16, 8192) };
                        assert_eq!(got, periodic_fallback(&bytes, 16, 8192));
                    }
                    bytes[(rng as usize) % 8192] ^= 127;
                }
            }
        }
    }

    #[test]
    fn streaming_matches_memory_and_eof() {
        let p = ChunkParams {
            min: 64,
            avg: 128,
            max: 256,
        };
        let mut rng = 61205u64;
        for len in [0, 1, 63, 64, 255, 256, 257, 511, 512, 513, 4097] {
            for kind in 0..4 {
                let data: Vec<u8> = (0..len)
                    .map(|i| {
                        rng ^= rng << 13;
                        rng ^= rng >> 7;
                        rng ^= rng << 17;
                        match kind {
                            0 => 0,
                            1 => (i % 17) as u8,
                            2 => (rng % 4) as u8,
                            _ => rng as u8,
                        }
                    })
                    .collect();
                let ranges = ranked_ranges::<4>(&data, p, RANKED_THRESHOLD, true);
                for accelerated in [false, true] {
                    for step in [1, 7, 255, 256, 257, 4096] {
                        verify_stream(
                            data.as_slice(),
                            &data,
                            &ranges,
                            p,
                            accelerated,
                            step,
                            "slice",
                        )
                        .unwrap();
                    }
                }
            }
        }
    }

    struct FaultReader {
        data: Vec<u8>,
        position: usize,
        interrupted: bool,
        fail: bool,
    }

    impl Read for FaultReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if !self.interrupted {
                self.interrupted = true;
                return Err(io::ErrorKind::Interrupted.into());
            }
            if self.position == self.data.len() {
                if self.fail {
                    return Err(io::Error::other("injected read failure"));
                }
                return Ok(0);
            }
            let n = buf.len().min(self.data.len() - self.position);
            buf[..n].copy_from_slice(&self.data[self.position..self.position + n]);
            self.position += n;
            Ok(n)
        }
    }

    #[test]
    fn streaming_errors_are_not_eof() {
        let p = ChunkParams {
            min: 64,
            avg: 128,
            max: 256,
        };
        let reader = |fail| FaultReader {
            data: vec![0; 257],
            position: 0,
            interrupted: false,
            fail,
        };
        let stats = ranked_stream(reader(false), p, false, |_, _| Ok(())).unwrap();
        assert_eq!(stats.bytes, 257);
        assert_eq!(stats.interrupted, 1);
        let mut delivered = 0;
        assert!(ranked_stream(reader(true), p, false, |_, chunk| {
            delivered += chunk.len();
            Ok(())
        })
        .is_err());
        assert_eq!(delivered, 256);
        let mut calls = 0;
        assert!(ranked_stream(reader(false), p, true, |_, _| {
            calls += 1;
            bail!("injected sink failure")
        })
        .is_err());
        assert_eq!(calls, 1);
    }

    struct ZeroSource(u64);

    impl Read for ZeroSource {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = self.0.min(buf.len() as u64) as usize;
            buf[..n].fill(0);
            self.0 -= n as u64;
            Ok(n)
        }
    }

    #[test]
    fn streaming_generated_large_input_is_bounded() {
        let p = ChunkParams::default();
        let size = (64u64 << 20) + 17;
        let mut chunks = 0;
        let stats = ranked_stream(ZeroSource(size), p, true, |offset, chunk| {
            assert_eq!(offset, chunks * u64::from(p.max));
            assert_eq!(chunk.len() as u64, (size - offset).min(u64::from(p.max)));
            assert!(chunk.iter().all(|&b| b == 0));
            chunks += 1;
            Ok(())
        })
        .unwrap();
        assert_eq!(stats.bytes, size);
        assert_eq!(stats.chunks, 257);
        assert_eq!(stats.chunks, chunks);
        assert!(stats.peak_live_bytes <= 2 * (p.max as usize + 1));
        assert!(stats.buffer_capacity >= stats.peak_live_bytes);
    }

    #[test]
    fn seqcdc_skips_after_advancing_and_absorbs_equal_bytes() {
        let data = [0, 5, 4, 0, 9, 10, 11, 0, 0];
        assert_eq!(seq_cutpoint(&data, 2, 9, 2, 1, 2), 6);
        assert_eq!(seq_cutpoint(&[0; 100], 8, 32, 5, 50, 2), 32);
        assert_eq!(seq_cutpoint(&[0, 1, 1, 2, 3], 1, 5, 2, 50, 2), 3);
    }

    #[test]
    fn reuse_distinguishes_logical_and_unique_bytes() {
        let a = ([1; 32], 10);
        let b = ([2; 32], 20);
        let base = BTreeSet::from([a]);
        assert_eq!(reuse(&[a, a, b], &base), (20, 10, 30));
    }

    #[test]
    fn shifted_boundaries_match_but_eof_does_not_count() {
        let base = [0..4, 4..8, 8..12, 12..16];
        let changed = [0..4, 4..10, 10..14, 14..18];
        let result = locality(&base, &changed, &[(4..16, 6)]);
        let r = &result["regions"][0];
        assert_eq!(r["matched_boundaries"], 2);
        assert_eq!(r["lost_boundaries"], 0);
        assert_eq!(r["stable_suffix_boundary_bytes"], 4);
    }

    #[test]
    fn no_common_boundary_is_not_zero_distance() {
        let result = locality(&[0..4, 4..8], &[0..3, 3..8], &[(0..8, 0)]);
        let r = &result["regions"][0];
        assert_eq!(r["matched_boundaries"], 0);
        assert!(r["stable_suffix_boundary_bytes"].is_null());
    }

    #[test]
    fn rejects_gap() {
        let p = ChunkParams::default();
        let ranges = [0..p.min as usize, p.min as usize + 1..p.max as usize];
        assert!(validate_ranges(&ranges, p.max as usize, p).is_err());
    }
}
