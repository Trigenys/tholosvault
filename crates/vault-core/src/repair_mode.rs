//! Modes de réparation et d'identité (TV-RD-017).
//!
//! Trois promesses distinctes, à ne jamais confondre :
//!
//! - **exact** : mêmes octets, même identité exacte (`ExactId`) ;
//! - **content** : mêmes fichiers (même racine de contenu), disposition
//!   physique possiblement différente (frames recompressées) ;
//! - **rebake** : nouvelle archive canonique, même racine de contenu, nouvelle
//!   identité exacte.
//!
//! Règles appliquées ici, sans dépendre d'un moteur de réparation :
//!
//! 1. un mode est refusé **avant tout travail** s'il ne peut pas tenir
//!    l'exigence de l'appelant (`content` ou `rebake` quand des octets
//!    identiques sont exigés) ;
//! 2. une frame de remplacement n'est admise en mode exact que par son
//!    `FrameId` (octets identiques) ; une frame retrouvée par son seul
//!    `ChunkId` (contenu en clair) n'est admise qu'en mode content/rebake,
//!    sauf si la recompression locale reproduit exactement le `FrameId` attendu ;
//! 3. le résultat final est contrôlé selon le mode : identité exacte recalculée,
//!    ou racine de contenu et vérification complète.
//!
//! Le cœur reste synchrone et déterministe ; aucune hypothèse sur la source
//! des frames (cache, version voisine, magasin distant).

use std::io::Read;
use std::path::Path;

use crate::codec;
use crate::identity::ChunkId;
use crate::manifest::{frame_hash, CodecDescriptor, FrameId};
use crate::merkle::{self, Hash};
use crate::reader::Archive;

/// Contexte BLAKE3 `derive_key` de l'identité exacte (octets du fichier).
pub const EXACT_ID_CONTEXT: &str = "tholosvault 2026-12-04 exact identity v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepairMode {
    Exact,
    Content,
    Rebake,
}

impl RepairMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::Content => "content",
            Self::Rebake => "rebake",
        }
    }

    /// Le mode peut-il tenir l'exigence ? À appeler avant toute écriture.
    pub fn admissible(self, requirement: &Requirement) -> Result<(), ModeError> {
        match (requirement, self) {
            (Requirement::Exact(_), Self::Exact) => Ok(()),
            (Requirement::Exact(_), mode) => Err(ModeError::ExactRequired { mode }),
            (Requirement::Content { .. }, Self::Exact) => Err(ModeError::NoExactReference),
            (Requirement::Content { .. }, _) => Ok(()),
        }
    }
}

impl std::fmt::Display for RepairMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Identité exacte d'une archive : longueur et hachage BLAKE3 (domaine séparé)
/// de tous ses octets. Distincte de la racine de contenu, qui ignore le codec.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExactId {
    pub len: u64,
    pub hash: Hash,
}

impl ExactId {
    pub fn of_bytes(bytes: &[u8]) -> Self {
        let mut h = blake3::Hasher::new_derive_key(EXACT_ID_CONTEXT);
        h.update(bytes);
        Self {
            len: bytes.len() as u64,
            hash: *h.finalize().as_bytes(),
        }
    }

    /// Lecture en flux, mémoire bornée.
    pub fn of_file(path: &Path) -> std::io::Result<Self> {
        let mut f = std::fs::File::open(path)?;
        let mut h = blake3::Hasher::new_derive_key(EXACT_ID_CONTEXT);
        let mut buf = vec![0u8; 1 << 16];
        let mut len = 0u64;
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
            len += n as u64;
        }
        Ok(Self {
            len,
            hash: *h.finalize().as_bytes(),
        })
    }
}

/// Ce que l'appelant exige de l'archive réparée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requirement {
    /// Octets identiques à une archive connue.
    Exact(ExactId),
    /// Mêmes fichiers : racine de contenu connue.
    Content { root: Hash },
}

/// Référence attendue pour un morceau, lue dans l'archive ou son sidecar.
#[derive(Debug, Clone, Copy)]
pub struct ExpectedFrame<'a> {
    pub index: u32,
    pub chunk: ChunkId,
    pub clear_len: u32,
    /// `None` : sidecar absent ou sans section FRAME_HASHES.
    pub frame: Option<FrameId>,
    pub codec: Option<&'a CodecDescriptor>,
}

/// Candidat proposé par une source de réparation.
#[derive(Debug, Clone, Copy)]
pub enum Candidate<'a> {
    /// Frame stockée (octets compressés).
    Stored(&'a [u8]),
    /// Contenu en clair du morceau.
    Clear(&'a [u8]),
}

/// Comment le candidat a été reconnu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admission {
    /// Octets identiques à la frame attendue.
    ByFrameId,
    /// Frame différente dont le contenu décompressé a le bon `ChunkId`.
    ByClearId,
    /// Contenu en clair recompressé localement.
    Recompressed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admitted {
    /// Frame à écrire.
    pub frame: Vec<u8>,
    pub how: Admission,
    /// La frame écrite a-t-elle exactement le `FrameId` attendu ?
    pub bit_exact: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ModeError {
    #[error("mode {mode} refusé : une identité exacte (mêmes octets) est exigée")]
    ExactRequired { mode: RepairMode },
    #[error("mode exact impossible : aucune identité exacte de référence")]
    NoExactReference,
    #[error("morceau {index} : identité de frame inconnue, mode exact impossible")]
    FrameIdUnknown { index: u32 },
    #[error("morceau {index} : frame différente de l'attendue, refusée en mode exact")]
    FrameMismatch { index: u32 },
    #[error("morceau {index} : recompression non identique à la frame attendue (encodeur différent), refusée en mode exact")]
    NotReproduced { index: u32 },
    #[error("morceau {index} : contenu différent de l'identité attendue")]
    ContentMismatch { index: u32 },
    #[error("résultat : octets différents de l'identité exacte exigée")]
    ExactMismatch,
    #[error("résultat : racine de contenu {found} au lieu de {expected}")]
    RootMismatch { expected: String, found: String },
    #[error("résultat : archive incohérente à la vérification complète")]
    NotVerified,
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Archive(#[from] crate::Error),
}

/// Admet (ou refuse) un candidat de remplacement pour un morceau, selon le mode.
pub fn admit_frame(
    mode: RepairMode,
    expected: &ExpectedFrame<'_>,
    candidate: Candidate<'_>,
) -> Result<Admitted, ModeError> {
    let index = expected.index;
    match candidate {
        Candidate::Stored(frame) => {
            if expected.frame == Some(frame_hash(frame)) {
                return Ok(Admitted {
                    frame: frame.to_vec(),
                    how: Admission::ByFrameId,
                    bit_exact: true,
                });
            }
            if mode == RepairMode::Exact {
                return Err(match expected.frame {
                    None => ModeError::FrameIdUnknown { index },
                    Some(_) => ModeError::FrameMismatch { index },
                });
            }
            let clear = codec::decompress(frame, expected.clear_len as usize, index)
                .map_err(|_| ModeError::ContentMismatch { index })?;
            if ChunkId::of(&clear) != expected.chunk {
                return Err(ModeError::ContentMismatch { index });
            }
            Ok(Admitted {
                frame: frame.to_vec(),
                how: Admission::ByClearId,
                bit_exact: false,
            })
        }
        Candidate::Clear(clear) => {
            if clear.len() != expected.clear_len as usize || ChunkId::of(clear) != expected.chunk {
                return Err(ModeError::ContentMismatch { index });
            }
            if mode == RepairMode::Exact {
                let Some(want) = expected.frame else {
                    return Err(ModeError::FrameIdUnknown { index });
                };
                let Some(c) = expected.codec.filter(|c| c.is_local_encoder()) else {
                    return Err(ModeError::NotReproduced { index });
                };
                let frame = codec::compress(clear, i32::from(c.level))?;
                if frame_hash(&frame) != want {
                    return Err(ModeError::NotReproduced { index });
                }
                return Ok(Admitted {
                    frame,
                    how: Admission::Recompressed,
                    bit_exact: true,
                });
            }
            let level = expected
                .codec
                .filter(|c| c.codec_id == codec::CODEC_ZSTD)
                .map_or(codec::DEFAULT_LEVEL, |c| i32::from(c.level));
            let frame = codec::compress(clear, level)?;
            let bit_exact = expected.frame == Some(frame_hash(&frame));
            Ok(Admitted {
                frame,
                how: Admission::Recompressed,
                bit_exact,
            })
        }
    }
}

/// Contrôle final d'une archive réparée ou recuite, selon le mode et
/// l'exigence. Renvoie l'identité exacte du résultat (nouvelle en rebake).
pub fn check_outcome(
    mode: RepairMode,
    requirement: &Requirement,
    archive: &Path,
) -> Result<ExactId, ModeError> {
    mode.admissible(requirement)?;
    let produced = ExactId::of_file(archive)?;
    match requirement {
        Requirement::Exact(want) => {
            if produced != *want {
                return Err(ModeError::ExactMismatch);
            }
        }
        Requirement::Content { root } => {
            let a = Archive::open(archive)?;
            if a.archive_root() != root {
                return Err(ModeError::RootMismatch {
                    expected: merkle::to_hex(root),
                    found: merkle::to_hex(a.archive_root()),
                });
            }
            if !a.verify().is_ok() {
                return Err(ModeError::NotVerified);
            }
        }
    }
    Ok(produced)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &[u8] = b"contenu de morceau assez long pour zstd, contenu de morceau";

    fn local_codec(level: i8) -> CodecDescriptor {
        CodecDescriptor {
            codec_id: codec::CODEC_ZSTD,
            level,
            version: codec::zstd_version(),
            dict_id: [0; 32],
        }
    }

    fn expected<'a>(frame: Option<FrameId>, c: Option<&'a CodecDescriptor>) -> ExpectedFrame<'a> {
        ExpectedFrame {
            index: 3,
            chunk: ChunkId::of(DATA),
            clear_len: DATA.len() as u32,
            frame,
            codec: c,
        }
    }

    #[test]
    fn content_and_rebake_are_refused_when_exact_is_required() {
        let req = Requirement::Exact(ExactId::of_bytes(b"archive"));
        assert!(RepairMode::Exact.admissible(&req).is_ok());
        for mode in [RepairMode::Content, RepairMode::Rebake] {
            assert!(matches!(
                mode.admissible(&req),
                Err(ModeError::ExactRequired { mode: m }) if m == mode
            ));
        }
        let req = Requirement::Content { root: [1; 32] };
        assert!(matches!(
            RepairMode::Exact.admissible(&req),
            Err(ModeError::NoExactReference)
        ));
        assert!(RepairMode::Content.admissible(&req).is_ok());
        assert!(RepairMode::Rebake.admissible(&req).is_ok());
    }

    #[test]
    fn exact_id_is_domain_separated_and_streams_like_bytes() {
        let id = ExactId::of_bytes(DATA);
        assert_ne!(&id.hash, blake3::hash(DATA).as_bytes());
        assert_ne!(id.hash, frame_hash(DATA));
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a");
        let big: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&p, &big).unwrap();
        assert_eq!(ExactId::of_file(&p).unwrap(), ExactId::of_bytes(&big));
    }

    #[test]
    fn exact_mode_admits_only_identical_frames() {
        let c = local_codec(15);
        let good = codec::compress(DATA, 15).unwrap();
        let other = codec::compress(DATA, 1).unwrap();
        assert_ne!(good, other, "niveaux distincts : frames distinctes");
        let exp = expected(Some(frame_hash(&good)), Some(&c));

        let a = admit_frame(RepairMode::Exact, &exp, Candidate::Stored(&good)).unwrap();
        assert_eq!((a.how, a.bit_exact), (Admission::ByFrameId, true));
        // Même ChunkId, autre frame : refusée en exact, admise en content.
        assert!(matches!(
            admit_frame(RepairMode::Exact, &exp, Candidate::Stored(&other)),
            Err(ModeError::FrameMismatch { index: 3 })
        ));
        let a = admit_frame(RepairMode::Content, &exp, Candidate::Stored(&other)).unwrap();
        assert_eq!((a.how, a.bit_exact), (Admission::ByClearId, false));
        assert_eq!(a.frame, other);
        // Sans FrameId de référence, le mode exact ne peut rien admettre.
        let blind = expected(None, Some(&c));
        assert!(matches!(
            admit_frame(RepairMode::Exact, &blind, Candidate::Stored(&good)),
            Err(ModeError::FrameIdUnknown { .. })
        ));
    }

    #[test]
    fn clear_candidate_is_exact_only_if_recompression_reproduces_the_frame() {
        let c = local_codec(15);
        let good = codec::compress(DATA, 15).unwrap();
        let exp = expected(Some(frame_hash(&good)), Some(&c));
        let a = admit_frame(RepairMode::Exact, &exp, Candidate::Clear(DATA)).unwrap();
        assert_eq!((a.how, a.bit_exact), (Admission::Recompressed, true));
        assert_eq!(a.frame, good);

        // Encodeur annoncé différent (autre version) : refus en exact.
        let foreign = CodecDescriptor {
            version: c.version + 1,
            ..c
        };
        let exp = expected(Some(frame_hash(&good)), Some(&foreign));
        assert!(matches!(
            admit_frame(RepairMode::Exact, &exp, Candidate::Clear(DATA)),
            Err(ModeError::NotReproduced { .. })
        ));
        // Frame attendue produite à un autre niveau : recompression non
        // identique, refus en exact, admise en content sans être bit-exacte.
        let lvl1 = codec::compress(DATA, 1).unwrap();
        let exp = expected(Some(frame_hash(&lvl1)), Some(&c));
        assert!(matches!(
            admit_frame(RepairMode::Exact, &exp, Candidate::Clear(DATA)),
            Err(ModeError::NotReproduced { .. })
        ));
        let a = admit_frame(RepairMode::Content, &exp, Candidate::Clear(DATA)).unwrap();
        assert_eq!((a.how, a.bit_exact), (Admission::Recompressed, false));
    }

    #[test]
    fn wrong_content_is_refused_in_every_mode() {
        let c = local_codec(15);
        let exp = expected(None, Some(&c));
        let liar = codec::compress(b"autre contenu", 15).unwrap();
        for mode in [RepairMode::Exact, RepairMode::Content, RepairMode::Rebake] {
            assert!(admit_frame(mode, &exp, Candidate::Clear(b"autre contenu")).is_err());
            assert!(admit_frame(mode, &exp, Candidate::Stored(&liar)).is_err());
            assert!(admit_frame(mode, &exp, Candidate::Stored(b"pas du zstd")).is_err());
        }
    }
}
