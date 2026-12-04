//! Manifeste de recherche en sidecar (TV-RD-003).
//!
//! Fichier `archive.tholos.manifest` posé à côté d'une archive v0/v1, **sans
//! modifier le format v1**. Il porte ce que les moteurs de recherche (Repair,
//! Stream, Compress) ont besoin de référencer : racine, profil de découpage,
//! identités des morceaux, hachages de frame, versions parentes, extents et une
//! enveloppe de signature réservée. Une v2 éventuelle reprendrait les sections
//! validées (porte TV-RD-030, ADR). Spécification : `docs/format/identite-et-manifeste.md`.
//!
//! Disposition (little-endian) :
//!
//! ```text
//! en-tête   : "THOLOSMF" ‖ version u16 ‖ drapeaux u16 (0) ‖ nombre de sections u32
//! section*  : type u16 ‖ drapeaux u16 ‖ longueur u64 ‖ charge utile
//! pied      : BLAKE3(tout ce qui précède)
//! ```
//!
//! Sections triées par type strictement croissant (donc uniques) : l'encodage
//! est canonique, `encode(decode(b)) == b`. Section inconnue optionnelle :
//! conservée telle quelle ; inconnue requise : rejet. Le pied garantit
//! l'**intégrité** du fichier, pas son **authenticité** : une racine lue dans un
//! manifeste venu du même serveur que l'archive ne prouve rien sans signature.

use std::path::{Path, PathBuf};

use crate::chunk_profile::{ChunkProfile, ProfileError};
use crate::identity::ChunkId;
use crate::merkle::{self, Hash};
use crate::reader::Archive;

pub const MAGIC: [u8; 8] = *b"THOLOSMF";
pub const VERSION: u16 = 1;
pub const HEADER_LEN: usize = 16;
pub const SECTION_HEADER_LEN: usize = 12;
pub const CHECKSUM_LEN: usize = 32;
/// Suffixe ajouté au nom de l'archive.
pub const SIDECAR_SUFFIX: &str = ".manifest";
/// Drapeau de section : un lecteur qui ne connaît pas ce type doit refuser.
pub const FLAG_REQUIRED: u16 = 0x0001;

/// Contexte BLAKE3 `derive_key` des hachages de frame : domaine distinct des
/// identités de morceau (une frame stockée brute aurait sinon le même hachage).
pub const FRAME_HASH_CONTEXT: &str = "tholosvault 2026-12-04 frame hash v1";

/// Types de section.
pub mod kind {
    pub const ARCHIVE: u16 = 0x0001;
    pub const CHUNK_PROFILE: u16 = 0x0002;
    pub const CHUNKS: u16 = 0x0003;
    pub const FRAME_HASHES: u16 = 0x0004;
    pub const PARENTS: u16 = 0x0005;
    pub const EXTENTS: u16 = 0x0006;
    pub const CODEC: u16 = 0x0007;
    pub const SIGNATURE: u16 = 0x00F0;

    pub(crate) const KNOWN: [u16; 8] = [
        ARCHIVE,
        CHUNK_PROFILE,
        CHUNKS,
        FRAME_HASHES,
        PARENTS,
        EXTENTS,
        CODEC,
        SIGNATURE,
    ];
}

/// Identité d'une frame stockée (TV-RD-013) : `frame_hash` des octets tels
/// qu'en archive. Même `ChunkId` n'implique pas même `FrameId`.
pub type FrameId = Hash;

/// Descripteur du codec qui a produit les frames (TV-RD-013), recopié de
/// l'en-tête de l'archive pour qu'un consommateur du seul sidecar sache
/// décoder une frame et, encodeur identique, la reproduire octet pour octet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodecDescriptor {
    pub codec_id: u8,
    pub level: i8,
    /// Version numérique de la bibliothèque (zstd : 10507 pour 1.5.7).
    pub version: u32,
    /// Dictionnaire (zéros = aucun).
    pub dict_id: Hash,
}

impl CodecDescriptor {
    pub const ENCODED_LEN: usize = 40;

    pub fn from_header(header: &crate::format::Header) -> Self {
        Self {
            codec_id: header.codec_id,
            level: header.codec_level,
            version: header.codec_version,
            dict_id: header.dict_id,
        }
    }

    /// `codec ‖ niveau ‖ réservé (2) ‖ version ‖ dictionnaire`.
    pub fn encode(&self) -> [u8; Self::ENCODED_LEN] {
        let mut b = [0u8; Self::ENCODED_LEN];
        b[0] = self.codec_id;
        b[1] = self.level as u8;
        b[4..8].copy_from_slice(&self.version.to_le_bytes());
        b[8..40].copy_from_slice(&self.dict_id);
        b
    }

    fn decode(p: &[u8]) -> Result<Self> {
        if p.len() != Self::ENCODED_LEN {
            return Err(bad_len(kind::CODEC, p.len() as u64, "40 octets attendus"));
        }
        if p[2..4] != [0, 0] {
            return Err(ManifestError::Reserved(kind::CODEC));
        }
        Ok(Self {
            codec_id: p[0],
            level: p[1] as i8,
            version: u32_at(p, 4),
            dict_id: hash_at(p, 8),
        })
    }

    /// L'encodeur lié à ce binaire est-il celui qui a produit les frames ?
    /// Condition nécessaire (pas suffisante) pour reproduire une frame : seul
    /// le `FrameId` recalculé fait foi.
    pub fn is_local_encoder(&self) -> bool {
        self.codec_id == crate::codec::CODEC_ZSTD
            && self.version == crate::codec::zstd_version()
            && self.dict_id == [0u8; 32]
    }
}

const ARCHIVE_LEN: usize = 64;
const CHUNK_REF_LEN: usize = 36;
const EXTENT_REF_LEN: usize = 24;

/// Hachage d'une frame stockée (octets compressés tels qu'en archive).
pub fn frame_hash(frame: &[u8]) -> Hash {
    let mut h = blake3::Hasher::new_derive_key(FRAME_HASH_CONTEXT);
    h.update(frame);
    *h.finalize().as_bytes()
}

/// Chemin du sidecar d'une archive : `x.tholos` → `x.tholos.manifest`.
pub fn sidecar_path(archive: &Path) -> PathBuf {
    let mut s = archive.as_os_str().to_owned();
    s.push(SIDECAR_SUFFIX);
    PathBuf::from(s)
}

/// Identité de l'archive décrite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArchiveInfo {
    pub root: Hash,
    pub format_version: u16,
    pub chunk_count: u64,
    pub file_count: u64,
    pub data_len: u64,
}

/// Morceau logique, dans l'ordre de l'index des morceaux de l'archive. Pas
/// d'offset logique : un morceau dédupliqué apparaît à plusieurs offsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkRef {
    pub id: ChunkId,
    pub clear_len: u32,
}

/// Regroupement physique de morceaux contigus de l'index (cf. TV-RD-007).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtentRef {
    pub first_chunk: u32,
    pub chunk_count: u32,
    pub stored_offset: u64,
    pub stored_len: u32,
    pub codec: u8,
}

/// Section d'un type inconnu de ce lecteur, conservée pour une réécriture sans
/// perte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownSection {
    pub kind: u16,
    pub flags: u16,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub archive: ArchiveInfo,
    pub profile: ChunkProfile,
    pub chunks: Vec<ChunkRef>,
    /// Un hachage par morceau, dans l'ordre de `chunks`.
    pub frame_hashes: Option<Vec<Hash>>,
    /// Racines des archives dont celle-ci est une version suivante.
    pub parents: Vec<Hash>,
    /// Triés, disjoints, dans les bornes de `chunks`.
    pub extents: Vec<ExtentRef>,
    /// Codec des frames ; facultatif (un `FrameId` se compare sans lui).
    pub codec: Option<CodecDescriptor>,
    /// Enveloppe réservée, opaque : ni produite ni vérifiée ici.
    pub signature: Option<Vec<u8>>,
    pub unknown: Vec<UnknownSection>,
}

#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    #[error("manifeste trop court ({0} octets)")]
    TooShort(usize),
    #[error("manifeste : signature de fichier absente (pas un manifeste tholosvault)")]
    BadMagic,
    #[error("manifeste : version {0} non prise en charge (maximum {VERSION})")]
    UnsupportedVersion(u16),
    #[error("manifeste : drapeaux d'en-tête réservés non nuls ({0:#06x})")]
    BadHeaderFlags(u16),
    #[error("manifeste corrompu : somme de contrôle BLAKE3 invalide")]
    Checksum,
    #[error("manifeste : section {kind:#06x} tronquée")]
    Truncated { kind: u16 },
    #[error("manifeste : {expected} sections annoncées, {found} présentes")]
    SectionCount { expected: u32, found: u32 },
    #[error("manifeste : section {kind:#06x} hors ordre ou en double")]
    SectionOrder { kind: u16 },
    #[error("manifeste : section requise inconnue {0:#06x} (lecteur trop ancien)")]
    UnknownRequired(u16),
    #[error("manifeste : drapeaux {flags:#06x} invalides pour la section {kind:#06x}")]
    BadSectionFlags { kind: u16, flags: u16 },
    #[error("manifeste : section {kind:#06x} de longueur {len} invalide ({detail})")]
    BadLength {
        kind: u16,
        len: u64,
        detail: &'static str,
    },
    #[error("manifeste : section obligatoire {0:#06x} absente")]
    Missing(u16),
    #[error("manifeste : octets réservés non nuls dans la section {0:#06x}")]
    Reserved(u16),
    #[error("manifeste : {what} : attendu {expected}, trouvé {found}")]
    CountMismatch {
        what: &'static str,
        expected: u64,
        found: u64,
    },
    #[error("manifeste : extent {index} invalide ({detail})")]
    BadExtent { index: usize, detail: &'static str },
    #[error("manifeste : section inconnue {0:#06x} en collision avec un type connu")]
    KnownKindAsUnknown(u16),
    #[error("le manifeste ne correspond pas à l'archive : {what}")]
    Mismatch { what: String },
    #[error(transparent)]
    Profile(#[from] ProfileError),
    #[error(transparent)]
    Archive(#[from] crate::Error),
}

type Result<T> = std::result::Result<T, ManifestError>;

impl Manifest {
    /// Construit le manifeste d'une archive ouverte, hachages de frame inclus.
    pub fn from_archive(archive: &Archive) -> Result<Self> {
        let header = archive.header();
        let trailer = archive.trailer();
        let mut chunks = Vec::with_capacity(archive.chunks().len());
        let mut frames = Vec::with_capacity(archive.chunks().len());
        for (i, c) in archive.chunks().iter().enumerate() {
            chunks.push(ChunkRef {
                id: ChunkId::from_bytes(c.hash),
                clear_len: c.len,
            });
            frames.push(frame_hash(archive.chunk_frame(i as u32)?));
        }
        Ok(Self {
            archive: ArchiveInfo {
                root: *archive.archive_root(),
                format_version: header.format_version,
                chunk_count: trailer.chunk_count,
                file_count: trailer.file_count,
                data_len: trailer.data_len,
            },
            profile: ChunkProfile::from_header(header),
            chunks,
            frame_hashes: Some(frames),
            parents: Vec::new(),
            extents: Vec::new(),
            codec: Some(CodecDescriptor::from_header(header)),
            signature: None,
            unknown: Vec::new(),
        })
    }

    /// Cohérence interne (indépendante de l'archive).
    pub fn validate(&self) -> Result<()> {
        self.profile.validate()?;
        let n = self.chunks.len() as u64;
        if n != self.archive.chunk_count {
            return Err(ManifestError::CountMismatch {
                what: "nombre de morceaux",
                expected: self.archive.chunk_count,
                found: n,
            });
        }
        if let Some(f) = &self.frame_hashes {
            if f.len() as u64 != n {
                return Err(ManifestError::CountMismatch {
                    what: "hachages de frame",
                    expected: n,
                    found: f.len() as u64,
                });
            }
        }
        let mut next_free = 0u64;
        for (index, e) in self.extents.iter().enumerate() {
            if e.chunk_count == 0 {
                return Err(ManifestError::BadExtent {
                    index,
                    detail: "aucun morceau",
                });
            }
            let first = u64::from(e.first_chunk);
            let end = first + u64::from(e.chunk_count);
            if first < next_free {
                return Err(ManifestError::BadExtent {
                    index,
                    detail: "non trié ou chevauchant",
                });
            }
            if end > n {
                return Err(ManifestError::BadExtent {
                    index,
                    detail: "hors de l'index des morceaux",
                });
            }
            next_free = end;
        }
        if matches!(&self.signature, Some(s) if s.is_empty()) {
            return Err(ManifestError::BadLength {
                kind: kind::SIGNATURE,
                len: 0,
                detail: "enveloppe vide",
            });
        }
        let mut prev: Option<u16> = None;
        for u in &self.unknown {
            if kind::KNOWN.contains(&u.kind) {
                return Err(ManifestError::KnownKindAsUnknown(u.kind));
            }
            if u.flags & !FLAG_REQUIRED != 0 {
                return Err(ManifestError::BadSectionFlags {
                    kind: u.kind,
                    flags: u.flags,
                });
            }
            if prev.is_some_and(|p| p >= u.kind) {
                return Err(ManifestError::SectionOrder { kind: u.kind });
            }
            prev = Some(u.kind);
        }
        Ok(())
    }

    /// Encodage canonique.
    pub fn encode(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let mut sections: Vec<(u16, u16, Vec<u8>)> = Vec::new();

        let mut a = Vec::with_capacity(ARCHIVE_LEN);
        a.extend_from_slice(&self.archive.root);
        a.extend_from_slice(&self.archive.format_version.to_le_bytes());
        a.extend_from_slice(&[0u8; 6]);
        a.extend_from_slice(&self.archive.chunk_count.to_le_bytes());
        a.extend_from_slice(&self.archive.file_count.to_le_bytes());
        a.extend_from_slice(&self.archive.data_len.to_le_bytes());
        sections.push((kind::ARCHIVE, FLAG_REQUIRED, a));
        sections.push((
            kind::CHUNK_PROFILE,
            FLAG_REQUIRED,
            self.profile.encode().to_vec(),
        ));

        let mut c = Vec::with_capacity(self.chunks.len() * CHUNK_REF_LEN);
        for r in &self.chunks {
            c.extend_from_slice(r.id.as_bytes());
            c.extend_from_slice(&r.clear_len.to_le_bytes());
        }
        sections.push((kind::CHUNKS, FLAG_REQUIRED, c));

        if let Some(f) = &self.frame_hashes {
            sections.push((kind::FRAME_HASHES, 0, f.concat()));
        }
        if !self.parents.is_empty() {
            sections.push((kind::PARENTS, 0, self.parents.concat()));
        }
        if !self.extents.is_empty() {
            let mut e = Vec::with_capacity(self.extents.len() * EXTENT_REF_LEN);
            for x in &self.extents {
                e.extend_from_slice(&x.first_chunk.to_le_bytes());
                e.extend_from_slice(&x.chunk_count.to_le_bytes());
                e.extend_from_slice(&x.stored_offset.to_le_bytes());
                e.extend_from_slice(&x.stored_len.to_le_bytes());
                e.push(x.codec);
                e.extend_from_slice(&[0u8; 3]);
            }
            sections.push((kind::EXTENTS, 0, e));
        }
        if let Some(c) = &self.codec {
            sections.push((kind::CODEC, 0, c.encode().to_vec()));
        }
        if let Some(s) = &self.signature {
            sections.push((kind::SIGNATURE, 0, s.clone()));
        }
        for u in &self.unknown {
            sections.push((u.kind, u.flags, u.payload.clone()));
        }
        sections.sort_by_key(|s| s.0);

        let body: usize = sections
            .iter()
            .map(|s| SECTION_HEADER_LEN + s.2.len())
            .sum();
        let mut out = Vec::with_capacity(HEADER_LEN + body + CHECKSUM_LEN);
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(sections.len() as u32).to_le_bytes());
        for (k, flags, payload) in &sections {
            out.extend_from_slice(&k.to_le_bytes());
            out.extend_from_slice(&flags.to_le_bytes());
            out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
            out.extend_from_slice(payload);
        }
        let sum = *blake3::hash(&out).as_bytes();
        out.extend_from_slice(&sum);
        Ok(out)
    }

    /// Décode et valide un manifeste non fiable. Aucune allocation ne dépasse
    /// la taille de l'entrée.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < HEADER_LEN + CHECKSUM_LEN {
            return Err(ManifestError::TooShort(bytes.len()));
        }
        if bytes[..8] != MAGIC {
            return Err(ManifestError::BadMagic);
        }
        let version = u16_at(bytes, 8);
        if version != VERSION {
            return Err(ManifestError::UnsupportedVersion(version));
        }
        let (body, sum) = bytes.split_at(bytes.len() - CHECKSUM_LEN);
        if blake3::hash(body).as_bytes() != sum {
            return Err(ManifestError::Checksum);
        }
        let header_flags = u16_at(bytes, 10);
        if header_flags != 0 {
            return Err(ManifestError::BadHeaderFlags(header_flags));
        }
        let announced = u32_at(bytes, 12);

        let mut archive = None;
        let mut profile = None;
        let mut chunks = None;
        let mut frame_hashes = None;
        let mut parents = Vec::new();
        let mut extents = Vec::new();
        let mut codec = None;
        let mut signature = None;
        let mut unknown = Vec::new();

        let mut pos = HEADER_LEN;
        let mut found = 0u32;
        let mut prev: Option<u16> = None;
        while pos < body.len() {
            if body.len() - pos < SECTION_HEADER_LEN {
                return Err(ManifestError::Truncated { kind: 0 });
            }
            let k = u16_at(body, pos);
            let flags = u16_at(body, pos + 2);
            let len = u64_at(body, pos + 4);
            pos += SECTION_HEADER_LEN;
            if len > (body.len() - pos) as u64 {
                return Err(ManifestError::Truncated { kind: k });
            }
            let payload = &body[pos..pos + len as usize];
            pos += len as usize;
            found += 1;
            if prev.is_some_and(|p| p >= k) {
                return Err(ManifestError::SectionOrder { kind: k });
            }
            prev = Some(k);

            if !kind::KNOWN.contains(&k) {
                if flags & !FLAG_REQUIRED != 0 {
                    return Err(ManifestError::BadSectionFlags { kind: k, flags });
                }
                if flags & FLAG_REQUIRED != 0 {
                    return Err(ManifestError::UnknownRequired(k));
                }
                unknown.push(UnknownSection {
                    kind: k,
                    flags,
                    payload: payload.to_vec(),
                });
                continue;
            }
            let expected_flags = match k {
                kind::ARCHIVE | kind::CHUNK_PROFILE | kind::CHUNKS => FLAG_REQUIRED,
                _ => 0,
            };
            if flags != expected_flags {
                return Err(ManifestError::BadSectionFlags { kind: k, flags });
            }
            match k {
                kind::ARCHIVE => archive = Some(decode_archive(payload)?),
                kind::CHUNK_PROFILE => profile = Some(ChunkProfile::decode(payload)?),
                kind::CHUNKS => {
                    exact_multiple(k, payload, CHUNK_REF_LEN)?;
                    chunks = Some(
                        payload
                            .chunks_exact(CHUNK_REF_LEN)
                            .map(|r| ChunkRef {
                                id: ChunkId::from_bytes(hash_at(r, 0)),
                                clear_len: u32_at(r, 32),
                            })
                            .collect::<Vec<_>>(),
                    );
                }
                kind::FRAME_HASHES => {
                    exact_multiple(k, payload, 32)?;
                    frame_hashes = Some(payload.chunks_exact(32).map(|h| hash_at(h, 0)).collect());
                }
                kind::PARENTS => {
                    exact_multiple(k, payload, 32)?;
                    if payload.is_empty() {
                        return Err(bad_len(k, 0, "liste vide : omettre la section"));
                    }
                    parents = payload.chunks_exact(32).map(|h| hash_at(h, 0)).collect();
                }
                kind::EXTENTS => {
                    exact_multiple(k, payload, EXTENT_REF_LEN)?;
                    if payload.is_empty() {
                        return Err(bad_len(k, 0, "liste vide : omettre la section"));
                    }
                    for r in payload.chunks_exact(EXTENT_REF_LEN) {
                        if r[21..24] != [0, 0, 0] {
                            return Err(ManifestError::Reserved(k));
                        }
                        extents.push(ExtentRef {
                            first_chunk: u32_at(r, 0),
                            chunk_count: u32_at(r, 4),
                            stored_offset: u64_at(r, 8),
                            stored_len: u32_at(r, 16),
                            codec: r[20],
                        });
                    }
                }
                kind::CODEC => codec = Some(CodecDescriptor::decode(payload)?),
                kind::SIGNATURE => signature = Some(payload.to_vec()),
                _ => unreachable!("type connu non traité"),
            }
        }
        if found != announced {
            return Err(ManifestError::SectionCount {
                expected: announced,
                found,
            });
        }
        let m = Self {
            archive: archive.ok_or(ManifestError::Missing(kind::ARCHIVE))?,
            profile: profile.ok_or(ManifestError::Missing(kind::CHUNK_PROFILE))?,
            chunks: chunks.ok_or(ManifestError::Missing(kind::CHUNKS))?,
            frame_hashes,
            parents,
            extents,
            codec,
            signature,
            unknown,
        };
        m.validate()?;
        Ok(m)
    }

    /// Le manifeste décrit-il exactement cette archive ? Compare racine,
    /// compteurs, profil, identités et, s'ils sont présents, les hachages de
    /// frame (lecture des frames, sans décompression).
    pub fn check_against(&self, archive: &Archive) -> Result<()> {
        let fresh = Self::from_archive(archive)?;
        let mismatch = |what: String| Err(ManifestError::Mismatch { what });
        if self.archive != fresh.archive {
            return mismatch(format!(
                "identité d'archive (racine {} attendue, {} trouvée)",
                merkle::to_hex(&self.archive.root),
                merkle::to_hex(&fresh.archive.root)
            ));
        }
        self.profile.ensure_comparable(&fresh.profile)?;
        if let Some(i) = self
            .chunks
            .iter()
            .zip(&fresh.chunks)
            .position(|(a, b)| a != b)
        {
            return mismatch(format!("morceau {i}"));
        }
        if let (Some(mine), Some(theirs)) = (&self.codec, &fresh.codec) {
            if mine != theirs {
                return mismatch("descripteur de codec".to_owned());
            }
        }
        if let (Some(mine), Some(theirs)) = (&self.frame_hashes, &fresh.frame_hashes) {
            if let Some(i) = mine.iter().zip(theirs).position(|(a, b)| a != b) {
                return mismatch(format!("hachage de frame du morceau {i}"));
            }
        }
        Ok(())
    }
}

fn decode_archive(p: &[u8]) -> Result<ArchiveInfo> {
    if p.len() != ARCHIVE_LEN {
        return Err(bad_len(kind::ARCHIVE, p.len() as u64, "64 octets attendus"));
    }
    if p[34..40] != [0u8; 6] {
        return Err(ManifestError::Reserved(kind::ARCHIVE));
    }
    Ok(ArchiveInfo {
        root: hash_at(p, 0),
        format_version: u16_at(p, 32),
        chunk_count: u64_at(p, 40),
        file_count: u64_at(p, 48),
        data_len: u64_at(p, 56),
    })
}

fn exact_multiple(k: u16, p: &[u8], unit: usize) -> Result<()> {
    if !p.len().is_multiple_of(unit) {
        return Err(bad_len(k, p.len() as u64, "pas un multiple de l'entrée"));
    }
    Ok(())
}

fn bad_len(kind: u16, len: u64, detail: &'static str) -> ManifestError {
    ManifestError::BadLength { kind, len, detail }
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().expect("4 octets"))
}

fn u64_at(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().expect("8 octets"))
}

fn hash_at(b: &[u8], i: usize) -> Hash {
    b[i..i + 32].try_into().expect("32 octets")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::ChunkParams;

    fn sample() -> Manifest {
        let chunks: Vec<ChunkRef> = (0..5u8)
            .map(|i| ChunkRef {
                id: ChunkId::of(&[i]),
                clear_len: 1000 + u32::from(i),
            })
            .collect();
        Manifest {
            archive: ArchiveInfo {
                root: [7; 32],
                format_version: 1,
                chunk_count: 5,
                file_count: 2,
                data_len: 4242,
            },
            profile: ChunkProfile::fastcdc2020(ChunkParams::default()),
            frame_hashes: Some(chunks.iter().map(|c| frame_hash(c.id.as_bytes())).collect()),
            chunks,
            parents: vec![[1; 32], [2; 32]],
            extents: vec![
                ExtentRef {
                    first_chunk: 0,
                    chunk_count: 2,
                    stored_offset: 64,
                    stored_len: 900,
                    codec: 1,
                },
                ExtentRef {
                    first_chunk: 2,
                    chunk_count: 3,
                    stored_offset: 964,
                    stored_len: 1200,
                    codec: 1,
                },
            ],
            codec: Some(CodecDescriptor {
                codec_id: 1,
                level: -3,
                version: 10507,
                dict_id: [0; 32],
            }),
            signature: Some(b"reserve".to_vec()),
            unknown: vec![UnknownSection {
                kind: 0x0100,
                flags: 0,
                payload: b"futur".to_vec(),
            }],
        }
    }

    /// Recalcule la somme de contrôle après une mutation volontaire.
    fn reseal(mut b: Vec<u8>) -> Vec<u8> {
        let n = b.len() - CHECKSUM_LEN;
        let sum = *blake3::hash(&b[..n]).as_bytes();
        b[n..].copy_from_slice(&sum);
        b
    }

    #[test]
    fn round_trip_is_canonical() {
        let m = sample();
        let bytes = m.encode().unwrap();
        let back = Manifest::decode(&bytes).unwrap();
        assert_eq!(back, m);
        assert_eq!(back.encode().unwrap(), bytes);
    }

    #[test]
    fn minimal_manifest_round_trips() {
        let mut m = sample();
        m.frame_hashes = None;
        m.parents.clear();
        m.extents.clear();
        m.signature = None;
        m.unknown.clear();
        let bytes = m.encode().unwrap();
        assert_eq!(Manifest::decode(&bytes).unwrap(), m);
    }

    #[test]
    fn every_truncation_and_bit_flip_is_rejected() {
        let bytes = sample().encode().unwrap();
        for n in 0..bytes.len() {
            assert!(Manifest::decode(&bytes[..n]).is_err(), "troncature {n}");
        }
        for i in 0..bytes.len() {
            let mut b = bytes.clone();
            b[i] ^= 0x01;
            assert!(Manifest::decode(&b).is_err(), "bit {i}");
        }
    }

    #[test]
    fn unknown_required_section_is_rejected() {
        let mut m = sample();
        m.unknown[0].flags = FLAG_REQUIRED;
        let bytes = m.encode().unwrap();
        assert!(matches!(
            Manifest::decode(&bytes),
            Err(ManifestError::UnknownRequired(0x0100))
        ));
    }

    #[test]
    fn resealed_structural_attacks_are_rejected() {
        let bytes = sample().encode().unwrap();
        // Nombre de sections annoncé faux.
        let mut b = bytes.clone();
        b[12] += 1;
        assert!(matches!(
            Manifest::decode(&reseal(b)),
            Err(ManifestError::SectionCount { .. })
        ));
        // Longueur de section gigantesque : refus sans allocation.
        let mut b = bytes.clone();
        b[HEADER_LEN + 4..HEADER_LEN + 12].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(matches!(
            Manifest::decode(&reseal(b)),
            Err(ManifestError::Truncated {
                kind: kind::ARCHIVE
            })
        ));
        // Octets réservés de la section archive.
        let mut b = bytes.clone();
        b[HEADER_LEN + SECTION_HEADER_LEN + 34] = 1;
        assert!(matches!(
            Manifest::decode(&reseal(b)),
            Err(ManifestError::Reserved(kind::ARCHIVE))
        ));
        // Drapeau requis retiré d'une section obligatoire.
        let mut b = bytes;
        b[HEADER_LEN + 2] = 0;
        assert!(matches!(
            Manifest::decode(&reseal(b)),
            Err(ManifestError::BadSectionFlags { .. })
        ));
    }

    #[test]
    fn invalid_content_is_refused_at_encode() {
        let mut m = sample();
        m.extents[1].first_chunk = 1;
        assert!(matches!(
            m.encode(),
            Err(ManifestError::BadExtent { index: 1, .. })
        ));
        let mut m = sample();
        m.extents[1].chunk_count = 4;
        assert!(matches!(
            m.encode(),
            Err(ManifestError::BadExtent { index: 1, .. })
        ));
        let mut m = sample();
        m.archive.chunk_count = 6;
        assert!(matches!(
            m.encode(),
            Err(ManifestError::CountMismatch { .. })
        ));
        let mut m = sample();
        m.frame_hashes.as_mut().unwrap().pop();
        assert!(matches!(
            m.encode(),
            Err(ManifestError::CountMismatch { .. })
        ));
        let mut m = sample();
        m.unknown[0].kind = kind::PARENTS;
        assert!(matches!(
            m.encode(),
            Err(ManifestError::KnownKindAsUnknown(_))
        ));
        let mut m = sample();
        m.signature = Some(Vec::new());
        assert!(m.encode().is_err());
    }

    #[test]
    fn frame_hash_is_domain_separated_from_chunk_id() {
        let data = b"frame stockee brute";
        assert_ne!(&frame_hash(data), ChunkId::of(data).as_bytes());
    }

    #[test]
    fn codec_section_round_trips_and_rejects_reserved() {
        let m = sample();
        let c = m.codec.unwrap();
        assert_eq!(CodecDescriptor::decode(&c.encode()).unwrap(), c);
        let bytes = m.encode().unwrap();
        // Section CODEC retrouvée par son en-tête (type, drapeaux, longueur).
        let mut tag = [kind::CODEC.to_le_bytes(), 0u16.to_le_bytes()].concat();
        tag.extend_from_slice(&(CodecDescriptor::ENCODED_LEN as u64).to_le_bytes());
        let at = bytes
            .windows(SECTION_HEADER_LEN)
            .position(|w| w == tag.as_slice())
            .expect("section CODEC");
        let mut b = bytes.clone();
        b[at + SECTION_HEADER_LEN + 2] = 1;
        assert!(matches!(
            Manifest::decode(&reseal(b)),
            Err(ManifestError::Reserved(kind::CODEC))
        ));
        assert!(matches!(
            CodecDescriptor::decode(&[0u8; 39]),
            Err(ManifestError::BadLength {
                kind: kind::CODEC,
                ..
            })
        ));
    }

    #[test]
    fn sidecar_path_appends_suffix() {
        assert_eq!(
            sidecar_path(Path::new("d/jeu.tholos")),
            PathBuf::from("d/jeu.tholos.manifest")
        );
    }
}
