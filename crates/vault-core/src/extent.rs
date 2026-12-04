//! Plan d'extents expérimental (TV-RD-007, thèse H-CDC-A, ADR-0010) : regrouper
//! des morceaux consécutifs en frames zstd plus grandes pour réduire un coût
//! pondéré (octets stockés, octets décompressés, requêtes, métadonnées), sans
//! effet sur le format v1.
//!
//! Périmètre C1-core :
//! - l'ordre est l'ordre canonique de l'archive v1 (ordre de première
//!   occurrence, indices `0..n` de la table des morceaux) ; un extent est une
//!   plage contiguë de cet ordre ;
//! - aucun groupage par similarité de contenu, aucun réordonnancement des
//!   morceaux (antériorité : brevets EMC US9411815B1 et US10216754B1, voir
//!   ADR-0010) ;
//! - `ChunkId` inchangé : le planificateur ne produit aucun identifiant ; il
//!   lit seulement, en mode ancré, des bits du `ChunkId` déjà présent dans la
//!   table pour placer les frontières. [`verify_extent`] et
//!   [`read_chunk_from_extent`] recalculent les identifiants pour prouver
//!   qu'un extent restitue exactement les morceaux de la table ;
//! - le writer, le reader et le format v1 ne sont pas modifiés : un plan est
//!   une donnée de mesure, pas une section d'archive.
//!
//! Décision : entièrement en entiers (`i128`, opérations saturantes, aucune
//! division ni flottant) : deux exécutions sur les mêmes entrées donnent le
//! même plan au bit près. Trois modes de frontière ([`BoundaryMode`]) : glouton
//! à coût marginal, frontières ancrées sur le contenu, ou les deux. Deux
//! modèles de décodage ([`DecodeModel`]) : frame entière, ou préfixe arrêté au
//! morceau lu. La taille compressée d'un extent ouvert est estimée par un
//! [`ExtentSizer`] injecté ; le coût exact d'un plan se calcule séparément par
//! [`evaluate`] sur les frames réellement compressées.

use std::io::{BufRead, Read, Write};
use std::ops::Range;

use crate::codec::{self, DecodeLimits};
use crate::error::{Error, Result};
use crate::merkle;
use crate::reader::{Archive, ChunkEntry, FileEntry};

/// Taille claire minimale visée d'un extent (128 KiB).
pub const EXTENT_MIN: u32 = 128 << 10;
/// Taille claire maximale d'un extent (4 MiB), sauf morceau isolé plus grand.
pub const EXTENT_MAX: u32 = 4 << 20;
/// Plafond accepté pour `max_clear` (64 MiB).
pub const EXTENT_HARD_MAX: u32 = 64 << 20;
/// Entrée d'index hypothétique d'un format futur : offset u64, longueur
/// stockée u32, premier morceau u32, nombre de morceaux u32, codec et réservé
/// sur 4 octets.
pub const EXTENT_ENTRY_LEN: u64 = 24;
/// Taille maximale d'un bloc zstd (`ZSTD_BLOCKSIZE_MAX`) : granularité du
/// décodage en flux, donc de l'arrêt au morceau lu.
pub const ZSTD_BLOCK_MAX: u64 = 128 << 10;

/// Poids du coût, en millièmes d'octet-équivalent : `alpha` par octet stocké,
/// `beta` par octet décompressé, `gamma` par frame lue (requête), `delta` par
/// octet de métadonnées.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CostWeights {
    pub alpha: u32,
    pub beta: u32,
    pub gamma: u32,
    pub delta: u32,
}

/// Charge de lecture modélisée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadWorkload {
    /// Lectures aléatoires : fichier tiré au prorata de sa taille, position de
    /// départ entière uniforme dans le fichier.
    pub random_reads: u64,
    /// Longueur d'une lecture aléatoire (tronquée en fin de fichier).
    pub random_read_len: u32,
    /// Lectures complètes de l'ensemble des fichiers (chaque fichier lu une
    /// fois par passe).
    pub file_passes: u64,
}

/// Ce que coûte la lecture d'un morceau dans un extent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeModel {
    /// La frame est décodée en entier.
    WholeExtent,
    /// Décodage en flux arrêté à la fin du morceau lu : seul le préfixe de
    /// l'extent jusqu'à ce morceau est décompressé (au bloc zstd près, voir
    /// [`read_chunk_from_extent`]).
    Prefix,
}

/// Placement des frontières d'extent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryMode {
    /// Glouton à coût marginal.
    Cost,
    /// Fermeture après un morceau dont les `bits` de poids faible du
    /// `ChunkId` sont nuls, si l'extent atteint le minimum ; fermeture forcée
    /// au maximum. Aucun calcul de coût.
    Anchor { bits: u8 },
    /// Ancres comme `Anchor`, et fermeture supplémentaire quand le coût
    /// marginal n'est pas négatif.
    AnchorCost { bits: u8 },
}

impl BoundaryMode {
    fn anchor_bits(self) -> Option<u8> {
        match self {
            Self::Cost => None,
            Self::Anchor { bits } | Self::AnchorCost { bits } => Some(bits),
        }
    }

    fn uses_cost(self) -> bool {
        !matches!(self, Self::Anchor { .. })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtentParams {
    pub min_clear: u32,
    pub max_clear: u32,
    pub weights: CostWeights,
    pub workload: ReadWorkload,
    pub decode: DecodeModel,
    pub boundary: BoundaryMode,
}

impl ExtentParams {
    pub fn validate(&self) -> Result<()> {
        if self.min_clear == 0 {
            return Err(Error::BadExtentParams("taille minimale nulle"));
        }
        if self.min_clear > self.max_clear {
            return Err(Error::BadExtentParams("minimum supérieur au maximum"));
        }
        if self.max_clear > EXTENT_HARD_MAX {
            return Err(Error::BadExtentParams("maximum au-delà de 64 MiB"));
        }
        if self.workload.random_read_len == 0 {
            return Err(Error::BadExtentParams(
                "longueur de lecture aléatoire nulle",
            ));
        }
        if let Some(bits) = self.boundary.anchor_bits() {
            if !(1..=32).contains(&bits) {
                return Err(Error::BadExtentParams("bits d'ancre hors de 1..=32"));
            }
        }
        Ok(())
    }
}

/// Statistiques d'un morceau, calculées depuis les seules tables v1.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChunkStat {
    pub clear_len: u32,
    /// Taille de la frame isolée (`ChunkEntry::compressed_len`).
    pub stored_len: u32,
    /// Nombre de références par les fichiers.
    pub refs: u32,
    /// Références où le morceau `i` suit immédiatement `i - 1` dans un fichier.
    pub joint_prev: u32,
    /// 8 premiers octets du `ChunkId` (petit-boutiste) : clé d'ancre.
    pub anchor_key: u64,
}

impl ChunkStat {
    fn is_anchor(&self, bits: u8) -> bool {
        self.anchor_key & ((1u64 << bits) - 1) == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extent {
    pub chunks: Range<u32>,
    pub clear_len: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtentPlan {
    pub extents: Vec<Extent>,
}

impl ExtentPlan {
    /// Ligne de base : une frame par morceau (archive v1).
    pub fn per_chunk(stats: &[ChunkStat]) -> Self {
        Self {
            extents: stats
                .iter()
                .enumerate()
                .map(|(i, s)| Extent {
                    chunks: i as u32..i as u32 + 1,
                    clear_len: u64::from(s.clear_len),
                })
                .collect(),
        }
    }

    /// Indice de l'extent qui contient le morceau `i`.
    pub fn extent_for_chunk(&self, i: u32) -> Option<usize> {
        let k = self.extents.partition_point(|e| e.chunks.end <= i);
        (k < self.extents.len() && self.extents[k].chunks.contains(&i)).then_some(k)
    }

    /// Contrôle les invariants d'un plan produit par [`plan_extents`] :
    /// couverture exacte et contiguë, tailles claires exactes, maximum respecté
    /// (sauf morceau isolé plus grand), minimum respecté sauf pour le dernier
    /// extent ou quand le morceau suivant aurait fait dépasser le maximum.
    pub fn check(&self, stats: &[ChunkStat], p: &ExtentParams) -> Result<()> {
        p.validate()?;
        let bad = |detail: String| Error::MalformedSection {
            section: "plan d'extents",
            detail,
        };
        let (min, max) = (u64::from(p.min_clear), u64::from(p.max_clear));
        let mut next = 0u32;
        for (k, e) in self.extents.iter().enumerate() {
            if e.chunks.start != next || e.chunks.end <= e.chunks.start {
                return Err(bad(format!(
                    "extent {k} : plage {:?} vide ou non contiguë (début attendu {next})",
                    e.chunks
                )));
            }
            let members = stats
                .get(e.chunks.start as usize..e.chunks.end as usize)
                .ok_or_else(|| {
                    bad(format!(
                        "extent {k} : plage {:?} hors table ({} morceaux)",
                        e.chunks,
                        stats.len()
                    ))
                })?;
            let clear: u64 = members.iter().map(|s| u64::from(s.clear_len)).sum();
            if clear != e.clear_len {
                return Err(bad(format!(
                    "extent {k} : taille claire {} pour {clear} octets de morceaux",
                    e.clear_len
                )));
            }
            if e.clear_len > max && members.len() > 1 {
                return Err(bad(format!(
                    "extent {k} : {} octets au-delà du maximum {max}",
                    e.clear_len
                )));
            }
            if k + 1 < self.extents.len() && e.clear_len < min {
                let following = stats
                    .get(e.chunks.end as usize)
                    .map_or(0, |s| u64::from(s.clear_len));
                if e.clear_len + following <= max {
                    return Err(bad(format!(
                        "extent {k} : {} octets sous le minimum {min} sans raison",
                        e.clear_len
                    )));
                }
            }
            next = e.chunks.end;
        }
        if next as usize != stats.len() {
            return Err(bad(format!(
                "couverture incomplète : {next} morceaux sur {}",
                stats.len()
            )));
        }
        Ok(())
    }
}

/// Estimation de la taille stockée de l'extent ouvert.
pub trait ExtentSizer {
    /// Ouvre un extent dont le premier morceau sera `first`.
    fn begin(&mut self, first: u32) -> Result<()>;
    /// Ajoute le morceau `idx` à l'extent ouvert et renvoie sa taille stockée
    /// cumulée.
    fn push(&mut self, idx: u32) -> Result<u64>;
}

/// Somme des frames isolées : aucun gain de compression supposé.
pub struct SumSizer<'a> {
    stats: &'a [ChunkStat],
    total: u64,
}

impl<'a> SumSizer<'a> {
    pub fn new(stats: &'a [ChunkStat]) -> Self {
        Self { stats, total: 0 }
    }
}

impl ExtentSizer for SumSizer<'_> {
    fn begin(&mut self, _first: u32) -> Result<()> {
        self.total = 0;
        Ok(())
    }

    fn push(&mut self, idx: u32) -> Result<u64> {
        let s = self
            .stats
            .get(idx as usize)
            .ok_or(Error::BadExtentParams("morceau hors table"))?;
        self.total += u64::from(s.stored_len);
        Ok(self.total)
    }
}

/// Puits qui ne garde que le nombre d'octets reçus.
struct ByteCounter(u64);

impl Write for ByteCounter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0 += buf.len() as u64;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Encodeur zstd en flux (mono-fil, sans somme de contrôle) : chaque `push`
/// ajoute le morceau puis vide l'encodeur ; la taille renvoyée est le total
/// produit. Le vidage par morceau surestime légèrement la frame d'un seul
/// tenant (biais documenté dans l'ADR-0010) ; `evaluate` juge sur les frames
/// réelles.
pub struct ZstdPrefixSizer<F> {
    level: i32,
    fetch: F,
    encoder: Option<zstd::stream::write::Encoder<'static, ByteCounter>>,
}

impl<F: FnMut(u32) -> Result<Vec<u8>>> ZstdPrefixSizer<F> {
    /// `fetch(i)` renvoie le contenu clair du morceau `i`.
    pub fn new(level: i32, fetch: F) -> Self {
        Self {
            level,
            fetch,
            encoder: None,
        }
    }
}

impl<F: FnMut(u32) -> Result<Vec<u8>>> ExtentSizer for ZstdPrefixSizer<F> {
    fn begin(&mut self, _first: u32) -> Result<()> {
        let enc = zstd::stream::write::Encoder::new(ByteCounter(0), self.level)
            .map_err(Error::Compress)?;
        self.encoder = Some(enc);
        Ok(())
    }

    fn push(&mut self, idx: u32) -> Result<u64> {
        let data = (self.fetch)(idx)?;
        let enc = self
            .encoder
            .as_mut()
            .ok_or(Error::BadExtentParams("ajout sans extent ouvert"))?;
        enc.write_all(&data).map_err(Error::Compress)?;
        enc.flush().map_err(Error::Compress)?;
        Ok(enc.get_ref().0)
    }
}

/// Statistiques par morceau depuis les tables v1 (tailles, références,
/// contiguïté dans les fichiers, clé d'ancre). Un indice hors table est
/// ignoré : les tables d'une archive ouverte sont déjà validées par le lecteur.
pub fn chunk_stats(chunks: &[ChunkEntry], files: &[FileEntry]) -> Vec<ChunkStat> {
    let mut stats: Vec<ChunkStat> = chunks
        .iter()
        .map(|c| {
            let mut key = [0u8; 8];
            key.copy_from_slice(&c.hash[..8]);
            ChunkStat {
                clear_len: c.len,
                stored_len: c.compressed_len,
                refs: 0,
                joint_prev: 0,
                anchor_key: u64::from_le_bytes(key),
            }
        })
        .collect();
    for f in files {
        let mut prev: Option<u32> = None;
        for &i in &f.chunks {
            if let Some(s) = stats.get_mut(i as usize) {
                s.refs = s.refs.saturating_add(1);
                if i > 0 && prev == Some(i - 1) {
                    s.joint_prev = s.joint_prev.saturating_add(1);
                }
            }
            prev = Some(i);
        }
    }
    stats
}

/// Extent en cours de construction.
struct Open {
    start: u32,
    clear: u64,
    stored: u64,
    /// Σ refs·clear_len des membres.
    mass: i128,
    /// Décodages de l'extent par passe de fichiers (approximation : seule la
    /// contiguïté `i - 1 → i` maintient la lecture dans l'extent).
    frames: i128,
}

impl Open {
    fn start(sizer: &mut dyn ExtentSizer, c: u32, s: &ChunkStat) -> Result<Self> {
        sizer.begin(c)?;
        let stored = sizer.push(c)?;
        Ok(Self {
            start: c,
            clear: u64::from(s.clear_len),
            stored,
            mass: i128::from(s.refs) * i128::from(s.clear_len),
            frames: i128::from(s.refs),
        })
    }

    fn close(self, end: u32) -> Extent {
        Extent {
            chunks: self.start..end,
            clear_len: self.clear,
        }
    }
}

/// Coût marginal de l'ajout du morceau `s` (cumul stocké `s1`) à l'extent
/// ouvert, multiplié par `w` (Σ refs·clear_len) pour rester en entiers.
/// Frame entière :
///
/// ```text
/// Δ·W = α·W·(s1 − s0 − stored_c)
///     + β·[R·(m_E·y + m_c·x) + W·F·((refs_c − j_c)·x + (f_E − j_c)·y)]
///     − γ·[R·(L − 1)·j_c + W·F·j_c]
///     − δ·W·EXTENT_ENTRY_LEN
/// ```
///
/// Préfixe : une lecture des membres déjà présents s'arrête avant `c`, les
/// termes `m_E·y` et `(f_E − j_c)·y` disparaissent ; une lecture de `c`
/// décode `x + y` au lieu de `y`, d'où `R·m_c·x` et `W·F·(refs_c − j_c)·x`.
/// Le terme des lectures aléatoires ne compte que l'extent de départ ;
/// [`evaluate`] est exact.
fn marginal_cost(o: &Open, s: &ChunkStat, s1: u64, w: i128, p: &ExtentParams) -> i128 {
    let mul = |a: i128, b: i128| a.saturating_mul(b);
    let (alpha, beta, gamma, delta) = (
        i128::from(p.weights.alpha),
        i128::from(p.weights.beta),
        i128::from(p.weights.gamma),
        i128::from(p.weights.delta),
    );
    let r = i128::from(p.workload.random_reads);
    let read_len = i128::from(p.workload.random_read_len);
    let f = i128::from(p.workload.file_passes);
    let x = i128::from(o.clear);
    let y = i128::from(s.clear_len);
    let refs = i128::from(s.refs);
    let joint = i128::from(s.joint_prev);
    let m_c = mul(refs, y);

    let stored = i128::from(s1) - i128::from(o.stored) - i128::from(s.stored_len);
    let (random_dec, file_dec) = match p.decode {
        DecodeModel::WholeExtent => (
            mul(r, mul(o.mass, y).saturating_add(mul(m_c, x))),
            mul(
                mul(w, f),
                mul(refs - joint, x).saturating_add(mul(o.frames - joint, y)),
            ),
        ),
        DecodeModel::Prefix => (mul(r, mul(m_c, x)), mul(mul(w, f), mul(refs - joint, x))),
    };
    let saved_frames = mul(mul(r, read_len - 1), joint).saturating_add(mul(mul(w, f), joint));

    mul(alpha, mul(w, stored))
        .saturating_add(mul(beta, random_dec.saturating_add(file_dec)))
        .saturating_sub(mul(gamma, saved_frames))
        .saturating_sub(mul(delta, mul(w, i128::from(EXTENT_ENTRY_LEN))))
}

/// Découpe l'ordre canonique en extents contigus. Pour chaque morceau `c`
/// (taille claire `y`, extent ouvert de taille `x`) : 1) `y > max` : l'extent
/// ouvert est fermé et `c` forme un extent isolé ; 2) `x + y > max` : fermer,
/// ouvrir avec `c` ; 3) `x < min` : étendre ; 4) mode à coût : coût marginal
/// négatif : étendre, sinon fermer et ouvrir avec `c` ; mode ancré seul :
/// étendre. En mode ancré, après l'ajout d'un morceau ancre, l'extent est
/// fermé s'il atteint le minimum. Le dernier extent peut être sous le minimum.
pub fn plan_extents<S: ExtentSizer>(
    stats: &[ChunkStat],
    p: &ExtentParams,
    sizer: &mut S,
) -> Result<ExtentPlan> {
    p.validate()?;
    if u32::try_from(stats.len()).is_err() {
        return Err(Error::BadExtentParams("plus de 2^32 morceaux"));
    }
    if p.boundary.uses_cost() {
        plan_inner(stats, p, sizer)
    } else {
        // Le mode ancré seul n'a pas besoin des tailles compressées.
        plan_inner(stats, p, &mut SumSizer::new(stats))
    }
}

fn plan_inner(
    stats: &[ChunkStat],
    p: &ExtentParams,
    sizer: &mut dyn ExtentSizer,
) -> Result<ExtentPlan> {
    let w: i128 = stats
        .iter()
        .map(|s| i128::from(s.refs) * i128::from(s.clear_len))
        .sum();
    let (min, max) = (u64::from(p.min_clear), u64::from(p.max_clear));
    let anchor = p.boundary.anchor_bits();
    let mut extents = Vec::new();
    let mut open: Option<Open> = None;
    for (c, s) in stats.iter().enumerate() {
        let c = c as u32;
        let y = u64::from(s.clear_len);
        if y > max {
            if let Some(o) = open.take() {
                extents.push(o.close(c));
            }
            extents.push(Extent {
                chunks: c..c + 1,
                clear_len: y,
            });
            continue;
        }
        let cur = match open.take() {
            None => Open::start(sizer, c, s)?,
            Some(cur) if cur.clear + y > max => {
                extents.push(cur.close(c));
                Open::start(sizer, c, s)?
            }
            Some(mut cur) => {
                let s1 = sizer.push(c)?;
                let extend = cur.clear < min
                    || !p.boundary.uses_cost()
                    || marginal_cost(&cur, s, s1, w, p) < 0;
                if extend {
                    cur.clear += y;
                    cur.stored = s1;
                    cur.mass += i128::from(s.refs) * i128::from(s.clear_len);
                    cur.frames += i128::from(s.refs) - i128::from(s.joint_prev);
                    cur
                } else {
                    extents.push(cur.close(c));
                    Open::start(sizer, c, s)?
                }
            }
        };
        if anchor.is_some_and(|bits| s.is_anchor(bits)) && cur.clear >= min {
            extents.push(cur.close(c + 1));
        } else {
            open = Some(cur);
        }
    }
    if let Some(o) = open {
        extents.push(o.close(stats.len() as u32));
    }
    Ok(ExtentPlan { extents })
}

/// Concatène les morceaux de l'extent (lus et vérifiés dans l'archive) et les
/// compresse en une frame autonome avec taille de contenu.
pub fn compress_extent(archive: &Archive, e: &Extent, level: i32) -> Result<Vec<u8>> {
    let mut clear = Vec::with_capacity(usize::try_from(e.clear_len).unwrap_or(0));
    for i in e.chunks.clone() {
        clear.extend_from_slice(&archive.read_chunk(i)?);
    }
    if clear.len() as u64 != e.clear_len {
        return Err(Error::MalformedSection {
            section: "plan d'extents",
            detail: format!(
                "extent {:?} : {} octets lus pour {} annoncés",
                e.chunks,
                clear.len(),
                e.clear_len
            ),
        });
    }
    codec::compress(&clear, level)
}

/// Log2 de la fenêtre suffisante pour une frame de `len` octets dont la
/// taille est connue à la compression.
fn window_log_for(len: u64) -> u32 {
    (64 - len.saturating_sub(1).leading_zeros()).clamp(10, 30)
}

/// Contrôles communs : plage dans la table, tailles cohérentes.
fn extent_table<'a>(e: &Extent, chunks: &'a [ChunkEntry]) -> Result<&'a [ChunkEntry]> {
    let bad = |detail: String| Error::MalformedSection {
        section: "plan d'extents",
        detail,
    };
    let table = chunks
        .get(e.chunks.start as usize..e.chunks.end as usize)
        .ok_or_else(|| bad(format!("extent {:?} hors table", e.chunks)))?;
    let clear: u64 = table.iter().map(|c| u64::from(c.len)).sum();
    if clear != e.clear_len {
        return Err(bad(format!(
            "extent {:?} : {} octets annoncés pour {clear} dans la table",
            e.chunks, e.clear_len
        )));
    }
    Ok(table)
}

fn check_chunk(index: u32, data: &[u8], expected: &ChunkEntry) -> Result<()> {
    let actual = merkle::chunk_id(data);
    if actual != expected.hash {
        return Err(Error::ChunkMismatch {
            index,
            expected: merkle::to_hex(&expected.hash),
            actual: merkle::to_hex(&actual),
        });
    }
    Ok(())
}

/// Décompresse la frame d'un extent (profil borné) et vérifie, morceau par
/// morceau, que le contenu restitué a le `ChunkId` de la table. L'erreur
/// porte l'indice du premier morceau fautif.
pub fn verify_extent(frame: &[u8], e: &Extent, chunks: &[ChunkEntry]) -> Result<()> {
    let table = extent_table(e, chunks)?;
    let len = usize::try_from(e.clear_len).map_err(|_| Error::MalformedSection {
        section: "plan d'extents",
        detail: format!("extent {:?} trop grand", e.chunks),
    })?;
    let limits = DecodeLimits {
        max_compressed: frame.len().max(1),
        max_output: len.max(1),
        max_window_log: window_log_for(e.clear_len),
    };
    let out = codec::decompress_bounded(frame, len, e.chunks.start, limits)?;
    let mut pos = 0usize;
    for (k, c) in table.iter().enumerate() {
        let end = pos + c.len as usize;
        check_chunk(e.chunks.start + k as u32, &out[pos..end], c)?;
        pos = end;
    }
    Ok(())
}

/// Lecteur de tranche qui compte les octets compressés consommés et ne
/// présente au décodeur que `step` octets à la fois.
struct CountingSlice<'a> {
    data: &'a [u8],
    pos: usize,
    step: usize,
}

impl Read for CountingSlice<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let avail = self.fill_buf()?;
        let n = avail.len().min(buf.len());
        buf[..n].copy_from_slice(&avail[..n]);
        self.consume(n);
        Ok(n)
    }
}

impl BufRead for CountingSlice<'_> {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        let end = (self.pos + self.step).min(self.data.len());
        Ok(&self.data[self.pos..end])
    }

    fn consume(&mut self, amt: usize) {
        self.pos = (self.pos + amt).min(self.data.len());
    }
}

/// Résultat d'une lecture de morceau arrêtée dans un extent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefixRead {
    /// Contenu du morceau, `ChunkId` vérifié.
    pub data: Vec<u8>,
    /// Octets clairs produits par le décodeur : fin du morceau dans l'extent.
    pub decoded: u64,
    /// Octets compressés consommés (préfixe de la frame, à 4 KiB près).
    pub compressed_read: u64,
}

/// Lit le morceau `idx` d'un extent en décodant la frame en flux jusqu'à la
/// fin de ce morceau seulement, puis vérifie son `ChunkId`.
///
/// Le décodeur produit exactement `decoded` = fin du morceau dans l'extent
/// octets de sortie ; en interne, zstd décode bloc par bloc, donc le travail
/// réel est arrondi au bloc suivant (au plus [`ZSTD_BLOCK_MAX`] octets de
/// plus). La frame est consommée par tranches de 4 KiB : `compressed_read`
/// montre que la suite de la frame n'est pas lue.
pub fn read_chunk_from_extent(
    frame: &[u8],
    e: &Extent,
    idx: u32,
    chunks: &[ChunkEntry],
) -> Result<PrefixRead> {
    let table = extent_table(e, chunks)?;
    if !e.chunks.contains(&idx) {
        return Err(Error::MalformedSection {
            section: "plan d'extents",
            detail: format!("morceau {idx} hors de l'extent {:?}", e.chunks),
        });
    }
    let k = (idx - e.chunks.start) as usize;
    let start: u64 = table[..k].iter().map(|c| u64::from(c.len)).sum();
    let end = start + u64::from(table[k].len);
    let decode_error = |source| Error::Decompress { index: idx, source };
    let mut src = CountingSlice {
        data: frame,
        pos: 0,
        step: 4096,
    };
    let mut decoder = zstd::stream::read::Decoder::with_buffer(&mut src).map_err(decode_error)?;
    decoder
        .window_log_max(window_log_for(e.clear_len))
        .map_err(decode_error)?;
    let end_usize = usize::try_from(end).map_err(|_| Error::MalformedSection {
        section: "plan d'extents",
        detail: format!("extent {:?} trop grand", e.chunks),
    })?;
    let mut out = vec![0u8; end_usize];
    decoder.read_exact(&mut out).map_err(decode_error)?;
    drop(decoder);
    let data = out.split_off(start as usize);
    check_chunk(idx, &data, &table[k])?;
    Ok(PrefixRead {
        data,
        decoded: end,
        compressed_read: src.pos as u64,
    })
}

/// Coût exact d'un plan sous une charge donnée.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CostBreakdown {
    /// Octets stockés (frames réelles).
    pub stored: u64,
    /// Octets décompressés par la charge.
    pub decompressed: u128,
    /// Frames décodées par la charge (une requête par frame).
    pub requests: u128,
    /// Entrées d'index d'extents.
    pub metadata: u64,
    /// `α·stored + β·decompressed + γ·requests + δ·metadata` (millièmes).
    pub j: u128,
}

/// Coût exact du plan. Une lecture parcourt les morceaux du fichier dans
/// l'ordre ; chaque passage par un extent est une frame décodée (une
/// requête), sans cache. Octets décodés par passage : l'extent entier
/// (`WholeExtent`), ou sa fin la plus lointaine atteinte pendant le passage
/// (`Prefix`, au bloc zstd près, non compté).
///
/// - Lectures aléatoires : fichier au prorata de sa taille, départ entier
///   uniforme, lecture `[p, min(p + L, S))`. Espérances exactes (sommes par
///   intervalles de départs), arrondies à l'entier inférieur après
///   multiplication par `random_reads`.
/// - Passes de fichiers : chaque fichier lu en entier une fois par passe.
///
/// `stored[k]` est la taille réelle de la frame de l'extent `k`.
pub fn evaluate(
    plan: &ExtentPlan,
    stats: &[ChunkStat],
    files: &[FileEntry],
    stored: &[u64],
    p: &ExtentParams,
) -> Result<CostBreakdown> {
    let bad = |detail: String| Error::MalformedSection {
        section: "plan d'extents",
        detail,
    };
    if stored.len() != plan.extents.len() {
        return Err(bad(format!(
            "{} tailles stockées pour {} extents",
            stored.len(),
            plan.extents.len()
        )));
    }
    // Pour chaque morceau : son extent et ce que coûte de le lire.
    let mut ext_of = vec![u32::MAX; stats.len()];
    let mut cost_of = vec![0u64; stats.len()];
    for (k, e) in plan.extents.iter().enumerate() {
        let mut end = 0u64;
        for i in e.chunks.clone() {
            let slot = ext_of
                .get_mut(i as usize)
                .ok_or_else(|| bad(format!("extent {k} hors table")))?;
            *slot = k as u32;
            end += u64::from(stats[i as usize].clear_len);
            cost_of[i as usize] = match p.decode {
                DecodeModel::WholeExtent => e.clear_len,
                DecodeModel::Prefix => end,
            };
        }
    }
    if ext_of.contains(&u32::MAX) {
        return Err(bad("morceau sans extent".into()));
    }
    let read_len = u128::from(p.workload.random_read_len);
    let (mut w, mut rand_req, mut rand_dec, mut file_req, mut file_dec) =
        (0u128, 0u128, 0u128, 0u128, 0u128);
    for file in files {
        // Morceaux non vides du fichier : (début, longueur, extent, coût).
        let mut seq = Vec::with_capacity(file.chunks.len());
        let mut pos = 0u128;
        for &i in &file.chunks {
            let st = stats
                .get(i as usize)
                .ok_or_else(|| bad(format!("{} : morceau {i} hors table", file.path)))?;
            let len = u128::from(st.clear_len);
            if len > 0 {
                seq.push((
                    pos,
                    len,
                    ext_of[i as usize],
                    u128::from(cost_of[i as usize]),
                ));
                pos += len;
            }
        }
        let size = pos;
        w += size;
        // Passe complète.
        let (frames, dec) = walk(&seq);
        file_req += frames;
        file_dec = file_dec.saturating_add(dec);
        // Départs dans le morceau `a` : la fin `min(p + L, S) − 1` tombe dans
        // le morceau `b` pour un intervalle de départs ; coût constant dessus.
        for a in 0..seq.len() {
            let (sa, la, _, _) = seq[a];
            let (mut frames, mut dec, mut cur_ext, mut cur_max) = (0u128, 0u128, u32::MAX, 0u128);
            for (b, &(sb, lb, kb, cb)) in seq.iter().enumerate().skip(a) {
                if kb == cur_ext {
                    cur_max = cur_max.max(cb);
                } else {
                    dec = dec.saturating_add(cur_max);
                    frames += 1;
                    cur_ext = kb;
                    cur_max = cb;
                }
                // Départs p ∈ [sa, sa + la) dont la fin tombe dans b.
                let last = b + 1 == seq.len();
                let lo = sb.saturating_sub(read_len - 1).max(sa);
                let hi = if last {
                    sa + la
                } else {
                    (sb + lb).saturating_sub(read_len - 1).min(sa + la)
                };
                if hi > lo {
                    let n = hi - lo;
                    rand_req = rand_req.saturating_add(n.saturating_mul(frames));
                    rand_dec =
                        rand_dec.saturating_add(n.saturating_mul(dec.saturating_add(cur_max)));
                }
                if sb + lb >= sa + la + read_len - 1 {
                    break;
                }
            }
        }
    }
    let r = u128::from(p.workload.random_reads);
    let f = u128::from(p.workload.file_passes);
    let rand_req = r.saturating_mul(rand_req).checked_div(w).unwrap_or(0);
    let rand_dec = r.saturating_mul(rand_dec).checked_div(w).unwrap_or(0);
    let mut c = CostBreakdown {
        stored: stored.iter().sum(),
        decompressed: rand_dec.saturating_add(f.saturating_mul(file_dec)),
        requests: rand_req.saturating_add(f.saturating_mul(file_req)),
        metadata: plan.extents.len() as u64 * EXTENT_ENTRY_LEN,
        j: 0,
    };
    let wt = |v: u32| u128::from(v);
    c.j = wt(p.weights.alpha)
        .saturating_mul(u128::from(c.stored))
        .saturating_add(wt(p.weights.beta).saturating_mul(c.decompressed))
        .saturating_add(wt(p.weights.gamma).saturating_mul(c.requests))
        .saturating_add(wt(p.weights.delta).saturating_mul(u128::from(c.metadata)));
    Ok(c)
}

/// Frames et octets décodés pour une lecture de toute la séquence.
fn walk(seq: &[(u128, u128, u32, u128)]) -> (u128, u128) {
    let (mut frames, mut dec, mut cur_ext, mut cur_max) = (0u128, 0u128, u32::MAX, 0u128);
    for &(_, _, k, c) in seq {
        if k == cur_ext {
            cur_max = cur_max.max(c);
        } else {
            dec = dec.saturating_add(cur_max);
            frames += 1;
            cur_ext = k;
            cur_max = c;
        }
    }
    (frames, dec.saturating_add(cur_max))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pack_dir, PackOptions};

    struct Rng(u64);

    impl Rng {
        fn new(seed: u64) -> Self {
            Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
        }
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    fn weights(alpha: u32, beta: u32, gamma: u32, delta: u32) -> CostWeights {
        CostWeights {
            alpha,
            beta,
            gamma,
            delta,
        }
    }

    fn params(min: u32, max: u32, w: CostWeights, random_reads: u64) -> ExtentParams {
        ExtentParams {
            min_clear: min,
            max_clear: max,
            weights: w,
            workload: ReadWorkload {
                random_reads,
                random_read_len: 4096,
                file_passes: 1,
            },
            decode: DecodeModel::WholeExtent,
            boundary: BoundaryMode::Cost,
        }
    }

    fn random_stats(rng: &mut Rng) -> Vec<ChunkStat> {
        let n = rng.below(40);
        (0..n)
            .map(|i| {
                let clear = match rng.below(10) {
                    0 => rng.below(6 << 20) + 1,
                    1..=4 => rng.below(2 << 20) + 1,
                    _ => rng.below(256 << 10) + 1,
                } as u32;
                let refs = rng.below(4) as u32 + 1;
                ChunkStat {
                    clear_len: clear,
                    stored_len: (rng.below(u64::from(clear)) + 1) as u32,
                    refs,
                    joint_prev: if i == 0 {
                        0
                    } else {
                        rng.below(u64::from(refs) + 1) as u32
                    },
                    anchor_key: rng.next(),
                }
            })
            .collect()
    }

    fn ranges(plan: &ExtentPlan) -> Vec<Range<u32>> {
        plan.extents.iter().map(|e| e.chunks.clone()).collect()
    }

    const MODES: [(DecodeModel, BoundaryMode); 4] = [
        (DecodeModel::WholeExtent, BoundaryMode::Cost),
        (DecodeModel::Prefix, BoundaryMode::Cost),
        (DecodeModel::WholeExtent, BoundaryMode::Anchor { bits: 2 }),
        (DecodeModel::Prefix, BoundaryMode::AnchorCost { bits: 2 }),
    ];

    #[test]
    fn random_plans_hold_invariants_and_are_deterministic() {
        for seed in 0..500u64 {
            let mut rng = Rng::new(seed + 1);
            let stats = random_stats(&mut rng);
            let min = rng.below(1 << 20) as u32 + 1;
            let max = min + rng.below(8 << 20) as u32;
            let w = weights(
                rng.below(5000) as u32,
                rng.below(5000) as u32,
                rng.below(5_000_000) as u32,
                rng.below(5000) as u32,
            );
            let mut p = params(min, max, w, rng.below(10_000));
            (p.decode, p.boundary) = MODES[(seed % 4) as usize];
            let plan = plan_extents(&stats, &p, &mut SumSizer::new(&stats)).unwrap();
            plan.check(&stats, &p)
                .unwrap_or_else(|e| panic!("graine {seed} : {e}"));
            // Couverture exacte et contiguë, vérifiée aussi sans `check`.
            let mut next = 0;
            for e in &plan.extents {
                assert_eq!(e.chunks.start, next, "graine {seed}");
                assert!(e.chunks.end > e.chunks.start, "graine {seed}");
                let clear: u64 = stats[e.chunks.start as usize..e.chunks.end as usize]
                    .iter()
                    .map(|s| u64::from(s.clear_len))
                    .sum();
                assert_eq!(clear, e.clear_len, "graine {seed}");
                assert!(
                    e.clear_len <= u64::from(max) || e.chunks.len() == 1,
                    "graine {seed}"
                );
                next = e.chunks.end;
            }
            assert_eq!(next as usize, stats.len(), "graine {seed}");
            let again = plan_extents(&stats, &p, &mut SumSizer::new(&stats)).unwrap();
            assert_eq!(plan, again, "graine {seed} : déterminisme");
            for (k, e) in plan.extents.iter().enumerate() {
                for i in e.chunks.clone() {
                    assert_eq!(plan.extent_for_chunk(i), Some(k));
                }
            }
            assert_eq!(plan.extent_for_chunk(stats.len() as u32), None);
            let stored: Vec<u64> = plan
                .extents
                .iter()
                .map(|e| {
                    stats[e.chunks.start as usize..e.chunks.end as usize]
                        .iter()
                        .map(|s| u64::from(s.stored_len))
                        .sum()
                })
                .collect();
            let files = [FileEntry {
                path: "f".into(),
                size: 0,
                root: [0; 32],
                chunks: (0..stats.len() as u32).collect(),
            }];
            let c = evaluate(&plan, &stats, &files, &stored, &p).unwrap();
            let mut whole = p;
            whole.decode = DecodeModel::WholeExtent;
            let cw = evaluate(&plan, &stats, &files, &stored, &whole).unwrap();
            assert!(c.decompressed <= cw.decompressed, "graine {seed}");
            assert_eq!(c.requests, cw.requests, "graine {seed}");
        }
    }

    /// Tailles en KiB, un seul fichier lu dans l'ordre.
    fn golden_stats() -> Vec<ChunkStat> {
        [64u32, 64, 64, 3000, 2000, 5000, 100, 50]
            .iter()
            .enumerate()
            .map(|(i, &kib)| ChunkStat {
                clear_len: kib << 10,
                stored_len: kib << 9,
                refs: 1,
                joint_prev: u32::from(i > 0),
                anchor_key: if i == 1 { 4 } else { 1 },
            })
            .collect()
    }

    #[test]
    fn golden_plan_maximal_extents() {
        let stats = golden_stats();
        let p = params(EXTENT_MIN, EXTENT_MAX, weights(0, 0, 0, 1), 0);
        let plan = plan_extents(&stats, &p, &mut SumSizer::new(&stats)).unwrap();
        assert_eq!(ranges(&plan), vec![0..4, 4..5, 5..6, 6..8]);
        assert_eq!(
            plan.extents.iter().map(|e| e.clear_len).collect::<Vec<_>>(),
            vec![3192 << 10, 2000 << 10, 5000 << 10, 150 << 10]
        );
        plan.check(&stats, &p).unwrap();
    }

    #[test]
    fn golden_plan_minimal_extents_when_decompression_dominates() {
        let stats = golden_stats();
        let p = params(EXTENT_MIN, EXTENT_MAX, weights(0, 1000, 0, 0), 1);
        let plan = plan_extents(&stats, &p, &mut SumSizer::new(&stats)).unwrap();
        assert_eq!(ranges(&plan), vec![0..2, 2..4, 4..5, 5..6, 6..8]);
        plan.check(&stats, &p).unwrap();
    }

    #[test]
    fn golden_plan_anchored() {
        // Morceau 1 : ancre pour 2 bits (clé 4), atteint le minimum (128 KiB).
        let stats = golden_stats();
        let mut p = params(EXTENT_MIN, EXTENT_MAX, weights(0, 0, 0, 0), 0);
        p.boundary = BoundaryMode::Anchor { bits: 2 };
        let plan = plan_extents(&stats, &p, &mut SumSizer::new(&stats)).unwrap();
        assert_eq!(ranges(&plan), vec![0..2, 2..4, 4..5, 5..6, 6..8]);
        plan.check(&stats, &p).unwrap();
    }

    /// Une insertion en tête décale l'ordre canonique : les ancres
    /// resynchronisent les frontières, le glouton à coût maximal non.
    #[test]
    fn anchors_resynchronise_after_insertion() {
        let mut rng = Rng::new(3);
        let base: Vec<ChunkStat> = (0..400)
            .map(|i| ChunkStat {
                clear_len: (rng.below(192 << 10) + (64 << 10)) as u32,
                stored_len: 1000,
                refs: 1,
                joint_prev: u32::from(i > 0),
                anchor_key: rng.next(),
            })
            .collect();
        let mut shifted = vec![ChunkStat {
            clear_len: 100 << 10,
            stored_len: 1000,
            refs: 1,
            joint_prev: 0,
            anchor_key: 1,
        }];
        shifted.extend(base.iter().copied());
        shifted[1].joint_prev = 1;
        let reuse = |p: &ExtentParams| {
            let key = |stats: &[ChunkStat], plan: &ExtentPlan| -> Vec<Vec<u64>> {
                plan.extents
                    .iter()
                    .map(|e| {
                        stats[e.chunks.start as usize..e.chunks.end as usize]
                            .iter()
                            .map(|s| s.anchor_key)
                            .collect()
                    })
                    .collect()
            };
            let a = plan_extents(&base, p, &mut SumSizer::new(&base)).unwrap();
            let b = plan_extents(&shifted, p, &mut SumSizer::new(&shifted)).unwrap();
            let ka: std::collections::HashSet<_> = key(&base, &a).into_iter().collect();
            let kb = key(&shifted, &b);
            kb.iter().filter(|k| ka.contains(*k)).count() * 100 / kb.len()
        };
        let mut p = params(EXTENT_MIN, EXTENT_MAX, weights(0, 0, 0, 1), 0);
        let cost = reuse(&p);
        p.boundary = BoundaryMode::Anchor { bits: 3 };
        let anchored = reuse(&p);
        assert!(anchored >= 90, "ancré : {anchored} %");
        assert!(cost < anchored, "coût {cost} % contre ancré {anchored} %");
    }

    #[test]
    fn limits_and_validation() {
        let p = params(EXTENT_MIN, EXTENT_MAX, weights(1000, 1, 4096, 1000), 10);
        let empty = plan_extents(&[], &p, &mut SumSizer::new(&[])).unwrap();
        assert!(empty.extents.is_empty());
        empty.check(&[], &p).unwrap();

        let one = [ChunkStat {
            clear_len: 10,
            stored_len: 5,
            refs: 1,
            joint_prev: 0,
            anchor_key: 0,
        }];
        let plan = plan_extents(&one, &p, &mut SumSizer::new(&one)).unwrap();
        assert_eq!(ranges(&plan), vec![0..1]);

        assert!(params(0, 10, p.weights, 0).validate().is_err());
        assert!(params(11, 10, p.weights, 0).validate().is_err());
        assert!(params(1, EXTENT_HARD_MAX + 1, p.weights, 0)
            .validate()
            .is_err());
        let mut zero_read = p;
        zero_read.workload.random_read_len = 0;
        assert!(zero_read.validate().is_err());
        for bits in [0u8, 33] {
            let mut bad = p;
            bad.boundary = BoundaryMode::AnchorCost { bits };
            assert!(bad.validate().is_err());
        }
    }

    #[test]
    fn only_metadata_cost_gives_maximal_extents() {
        let mut rng = Rng::new(7);
        for _ in 0..50 {
            let stats = random_stats(&mut rng);
            let p = params(EXTENT_MIN, EXTENT_MAX, weights(0, 0, 0, 1), 100);
            let plan = plan_extents(&stats, &p, &mut SumSizer::new(&stats)).unwrap();
            for w in plan.extents.windows(2) {
                let next_first = u64::from(stats[w[1].chunks.start as usize].clear_len);
                assert!(w[0].clear_len + next_first > u64::from(p.max_clear));
            }
        }
    }

    #[test]
    fn heavy_decompression_cost_gives_minimal_extents() {
        let mut rng = Rng::new(9);
        for _ in 0..50 {
            let stats = random_stats(&mut rng);
            let p = params(EXTENT_MIN, EXTENT_MAX, weights(0, 1_000_000, 0, 0), 1000);
            let plan = plan_extents(&stats, &p, &mut SumSizer::new(&stats)).unwrap();
            plan.check(&stats, &p).unwrap();
            for e in &plan.extents {
                let last = u64::from(stats[e.chunks.end as usize - 1].clear_len);
                // L'extent se ferme dès que le minimum est atteint.
                assert!(e.chunks.len() == 1 || e.clear_len - last < u64::from(p.min_clear));
            }
        }
    }

    #[test]
    fn evaluate_counts_frames_and_decoded_bytes_exactly() {
        let stats = [
            ChunkStat {
                clear_len: 100,
                stored_len: 50,
                refs: 1,
                joint_prev: 0,
                anchor_key: 0,
            },
            ChunkStat {
                clear_len: 100,
                stored_len: 50,
                refs: 1,
                joint_prev: 1,
                anchor_key: 0,
            },
        ];
        let files = [FileEntry {
            path: "f".into(),
            size: 200,
            root: [0; 32],
            chunks: vec![0, 1],
        }];
        let mut p = params(1, 1000, weights(1000, 1, 1000, 1000), 200);
        p.workload.random_read_len = 11; // 10 départs franchissent la frontière
        let base = ExtentPlan::per_chunk(&stats);
        let c = evaluate(&base, &stats, &files, &[50, 50], &p).unwrap();
        assert_eq!(c.requests, 210 + 2);
        assert_eq!(c.decompressed, 21_000 + 200);
        assert_eq!(c.stored, 100);
        assert_eq!(c.metadata, 48);
        assert_eq!(c.j, 1000 * 100 + 21_200 + 1000 * 212 + 1000 * 48);
        let mut prefix = p;
        prefix.decode = DecodeModel::Prefix;
        assert_eq!(
            evaluate(&base, &stats, &files, &[50, 50], &prefix).unwrap(),
            c
        );
        let single = ExtentPlan {
            extents: vec![Extent {
                chunks: 0..2,
                clear_len: 200,
            }],
        };
        let c = evaluate(&single, &stats, &files, &[80], &p).unwrap();
        assert_eq!(c.requests, 200 + 1);
        assert_eq!(c.decompressed, 40_000 + 200);
        // Préfixe : départs 0..90 → 100 octets, 90..200 → 200 octets.
        let c = evaluate(&single, &stats, &files, &[80], &prefix).unwrap();
        assert_eq!(c.requests, 200 + 1);
        assert_eq!(c.decompressed, 90 * 100 + 110 * 200 + 200);
        assert!(evaluate(&single, &stats, &files, &[], &p).is_err());
    }

    /// Texte compressible déterministe.
    fn text(rng: &mut Rng, len: usize) -> Vec<u8> {
        const WORDS: [&str; 12] = [
            "archive", "morceau", "extent", "frame", "index", "lecture", "fn", "let", "match",
            "Some", "None", "->",
        ];
        let mut out = Vec::with_capacity(len + 16);
        while out.len() < len {
            out.extend_from_slice(WORDS[rng.below(12) as usize].as_bytes());
            out.push(if rng.below(8) == 0 { b'\n' } else { b' ' });
            if rng.below(16) == 0 {
                out.extend_from_slice(&rng.next().to_le_bytes());
            }
        }
        out.truncate(len);
        out
    }

    #[test]
    fn chunk_ids_unchanged_end_to_end() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        std::fs::create_dir_all(src.join("d")).unwrap();
        let mut rng = Rng::new(42);
        let big = text(&mut rng, 900 << 10);
        std::fs::write(src.join("a.txt"), &big).unwrap();
        std::fs::write(src.join("d/copie.txt"), &big).unwrap();
        for i in 0..6 {
            let len = rng.below(200 << 10) as usize + 1;
            std::fs::write(src.join(format!("p{i}.txt")), text(&mut rng, len)).unwrap();
        }
        let dst = tmp.path().join("x.vault");
        let opts = PackOptions {
            level: 3,
            parity: crate::ParityOptions::disabled(),
            ..PackOptions::default()
        };
        pack_dir(&src, &dst, &opts).unwrap();
        let bytes_before = std::fs::read(&dst).unwrap();

        let archive = Archive::open(&dst).unwrap();
        let hashes_before: Vec<_> = archive.chunks().iter().map(|c| c.hash).collect();
        let root_before = *archive.archive_root();
        let stats = chunk_stats(archive.chunks(), archive.files());
        assert!(stats.iter().any(|s| s.refs == 2), "fichier dupliqué");
        assert!(stats.iter().any(|s| s.joint_prev > 0));
        for (decode, boundary) in MODES {
            let mut p = params(64 << 10, 512 << 10, weights(1000, 1, 4_096_000, 1000), 100);
            (p.decode, p.boundary) = (decode, boundary);
            let plan = plan_extents(
                &stats,
                &p,
                &mut ZstdPrefixSizer::new(3, |i| archive.read_chunk(i)),
            )
            .unwrap();
            plan.check(&stats, &p).unwrap();
            assert!(plan.extents.len() < stats.len());
            for e in &plan.extents {
                let frame = compress_extent(&archive, e, 3).unwrap();
                assert_eq!(frame, compress_extent(&archive, e, 3).unwrap());
                verify_extent(&frame, e, archive.chunks()).unwrap();
                for i in e.chunks.clone() {
                    let r = read_chunk_from_extent(&frame, e, i, archive.chunks()).unwrap();
                    assert_eq!(r.data, archive.read_chunk(i).unwrap());
                }
            }
        }
        let hashes_after: Vec<_> = archive.chunks().iter().map(|c| c.hash).collect();
        assert_eq!(hashes_before, hashes_after);
        assert_eq!(&root_before, archive.archive_root());
        drop(archive);
        assert_eq!(bytes_before, std::fs::read(&dst).unwrap());
    }

    /// Archive d'un fichier de texte peu compressible découpé en plusieurs
    /// morceaux, et l'extent qui les couvre tous.
    fn one_extent_archive(
        rng_seed: u64,
        len: usize,
    ) -> (tempfile::TempDir, std::path::PathBuf, Extent) {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        let mut rng = Rng::new(rng_seed);
        std::fs::write(src.join("a.txt"), text(&mut rng, len)).unwrap();
        let dst = tmp.path().join("x.vault");
        let opts = PackOptions {
            level: 3,
            parity: crate::ParityOptions::disabled(),
            ..PackOptions::default()
        };
        pack_dir(&src, &dst, &opts).unwrap();
        let archive = Archive::open(&dst).unwrap();
        let n = archive.chunks().len() as u32;
        assert!(n >= 2);
        let e = Extent {
            chunks: 0..n,
            clear_len: archive.chunks().iter().map(|c| u64::from(c.len)).sum(),
        };
        (tmp, dst, e)
    }

    #[test]
    fn prefix_read_stops_at_the_chunk_end() {
        let (_tmp, dst, e) = one_extent_archive(11, 3 << 20);
        let archive = Archive::open(&dst).unwrap();
        let frame = compress_extent(&archive, &e, 3).unwrap();
        let mut end = 0u64;
        let mut prev_read = 0u64;
        for i in e.chunks.clone() {
            end += u64::from(archive.chunks()[i as usize].len);
            let r = read_chunk_from_extent(&frame, &e, i, archive.chunks()).unwrap();
            assert_eq!(r.data, archive.read_chunk(i).unwrap());
            // Sortie produite = fin du morceau dans l'extent, exactement.
            assert_eq!(r.decoded, end);
            // Entrée consommée croissante ; avant le dernier morceau, la
            // frame n'est pas lue jusqu'au bout.
            assert!(r.compressed_read >= prev_read);
            prev_read = r.compressed_read;
            if i == e.chunks.start {
                assert!(
                    r.compressed_read < frame.len() as u64 / 2,
                    "premier morceau : {} octets lus sur {}",
                    r.compressed_read,
                    frame.len()
                );
            }
        }
        assert!(read_chunk_from_extent(&frame, &e, e.chunks.end, archive.chunks()).is_err());
    }

    #[test]
    fn corrupted_extent_names_the_chunk() {
        let (_tmp, dst, e) = one_extent_archive(5, 700 << 10);
        let archive = Archive::open(&dst).unwrap();
        let frame = compress_extent(&archive, &e, 3).unwrap();
        verify_extent(&frame, &e, archive.chunks()).unwrap();

        // Table altérée : l'erreur nomme exactement le morceau.
        let mut table = archive.chunks().to_vec();
        table[1].hash[0] ^= 1;
        match verify_extent(&frame, &e, &table) {
            Err(Error::ChunkMismatch { index, .. }) => assert_eq!(index, 1),
            other => panic!("attendu ChunkMismatch, obtenu {other:?}"),
        }
        match read_chunk_from_extent(&frame, &e, 1, &table) {
            Err(Error::ChunkMismatch { index, .. }) => assert_eq!(index, 1),
            other => panic!("attendu ChunkMismatch, obtenu {other:?}"),
        }
        // La lecture arrêtée du morceau 0 ignore l'altération du morceau 1.
        read_chunk_from_extent(&frame, &e, 0, &table).unwrap();

        // Bit inversé dans la frame : erreur portant un indice de l'extent.
        let mut flipped = frame.clone();
        let mid = flipped.len() / 2;
        flipped[mid] ^= 0x10;
        match verify_extent(&flipped, &e, archive.chunks()) {
            Err(Error::ChunkMismatch { index, .. }) | Err(Error::Decompress { index, .. }) => {
                assert!(e.chunks.contains(&index))
            }
            other => panic!("attendu une erreur indexée, obtenu {other:?}"),
        }
    }
}
