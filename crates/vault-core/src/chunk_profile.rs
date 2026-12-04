//! Registre des profils de découpage (TV-RD-002).
//!
//! Deux archives n'ont des identités de morceaux comparables (déduplication
//! inter-versions, delta, réparation par version voisine) que si elles ont été
//! découpées avec le **même** algorithme, la **même** révision de cet algorithme
//! et les **mêmes** tailles min/moy/max. Ce module rend ce profil explicite et
//! refuse une comparaison incompatible, au lieu de la laisser produire un taux
//! de déduplication faussement bas.
//!
//! Encodage canonique (16 octets, little-endian) :
//! `algorithme u16 ‖ révision u16 ‖ min u32 ‖ avg u32 ‖ max u32`.
//! [`ChunkProfileId`] est un résumé de 32 bits de cet encodage, pour l'affichage
//! et l'indexation ; la compatibilité se décide toujours sur le profil complet.

use std::fmt;

use crate::chunk::ChunkParams;
use crate::format::Header;

/// Contexte BLAKE3 `derive_key` de [`ChunkProfileId`].
const PROFILE_ID_CONTEXT: &str = "tholosvault 2026-12-04 chunk profile id";

/// Algorithme de découpage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ChunkAlgorithm {
    /// Crate `fastcdc`, module `v2020`, `FastCDC::new` / `StreamCDC::new` :
    /// normalisation niveau 1, graine 0, table gear par défaut. Utilisé par les
    /// formats v0 et v1.
    FastCdc2020,
}

impl ChunkAlgorithm {
    pub const fn code(self) -> u16 {
        match self {
            Self::FastCdc2020 => 1,
        }
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            1 => Some(Self::FastCdc2020),
            _ => None,
        }
    }

    /// Révision courante de l'implémentation. Elle change dès qu'une mise à
    /// jour (crate, table gear, normalisation) déplace une seule frontière ;
    /// les vecteurs `tests/vectors/identity-v1.txt` le détectent.
    pub const fn current_revision(self) -> u16 {
        match self {
            Self::FastCdc2020 => 1,
        }
    }
}

/// Profil de découpage complet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChunkProfile {
    pub algorithm: ChunkAlgorithm,
    pub revision: u16,
    pub min: u32,
    pub avg: u32,
    pub max: u32,
}

/// Résumé de 32 bits d'un [`ChunkProfile`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChunkProfileId(pub u32);

impl fmt::Display for ChunkProfileId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:08x}", self.0)
    }
}

/// Erreurs de décodage ou de comparaison de profils.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProfileError {
    #[error("profil de découpage : longueur {0} octets, attendu {len}", len = ChunkProfile::ENCODED_LEN)]
    BadLength(usize),
    #[error("profil de découpage : algorithme inconnu (code {0})")]
    UnknownAlgorithm(u16),
    #[error("profil de découpage : tailles invalides ({0})")]
    BadSizes(&'static str),
    #[error("profils de découpage incompatibles : {left} ≠ {right} ; les identités de morceaux ne sont pas comparables")]
    Incompatible {
        left: ChunkProfile,
        right: ChunkProfile,
    },
}

impl fmt::Display for ChunkProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self.algorithm {
            ChunkAlgorithm::FastCdc2020 => "fastcdc2020",
        };
        write!(
            f,
            "{name} r{} {}/{}/{}",
            self.revision, self.min, self.avg, self.max
        )
    }
}

impl ChunkProfile {
    /// Longueur de l'encodage canonique.
    pub const ENCODED_LEN: usize = 16;

    /// Profil FastCDC 2020 à la révision courante.
    pub fn fastcdc2020(params: ChunkParams) -> Self {
        Self {
            algorithm: ChunkAlgorithm::FastCdc2020,
            revision: ChunkAlgorithm::FastCdc2020.current_revision(),
            min: params.min,
            avg: params.avg,
            max: params.max,
        }
    }

    /// Profil d'une archive v0 ou v1 : FastCDC 2020, révision 1, tailles de
    /// l'en-tête. Toutes les archives existantes ont été découpées ainsi.
    pub fn from_header(header: &Header) -> Self {
        Self {
            algorithm: ChunkAlgorithm::FastCdc2020,
            revision: 1,
            min: header.chunk_min,
            avg: header.chunk_avg,
            max: header.chunk_max,
        }
    }

    pub fn params(&self) -> ChunkParams {
        ChunkParams {
            min: self.min,
            avg: self.avg,
            max: self.max,
        }
    }

    pub fn encode(&self) -> [u8; Self::ENCODED_LEN] {
        let mut out = [0u8; Self::ENCODED_LEN];
        out[0..2].copy_from_slice(&self.algorithm.code().to_le_bytes());
        out[2..4].copy_from_slice(&self.revision.to_le_bytes());
        out[4..8].copy_from_slice(&self.min.to_le_bytes());
        out[8..12].copy_from_slice(&self.avg.to_le_bytes());
        out[12..16].copy_from_slice(&self.max.to_le_bytes());
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProfileError> {
        if bytes.len() != Self::ENCODED_LEN {
            return Err(ProfileError::BadLength(bytes.len()));
        }
        let u16_at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
        let u32_at =
            |i: usize| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
        let code = u16_at(0);
        let algorithm =
            ChunkAlgorithm::from_code(code).ok_or(ProfileError::UnknownAlgorithm(code))?;
        let profile = Self {
            algorithm,
            revision: u16_at(2),
            min: u32_at(4),
            avg: u32_at(8),
            max: u32_at(12),
        };
        profile.validate()?;
        Ok(profile)
    }

    /// Mêmes règles que [`ChunkParams::validate`], plus une révision non nulle.
    pub fn validate(&self) -> Result<(), ProfileError> {
        if self.revision == 0 {
            return Err(ProfileError::BadSizes("révision 0"));
        }
        self.params().validate().map_err(|e| match e {
            crate::Error::BadChunkParams(m) => ProfileError::BadSizes(m),
            _ => ProfileError::BadSizes("paramètres refusés"),
        })
    }

    pub fn id(&self) -> ChunkProfileId {
        let mut h = blake3::Hasher::new_derive_key(PROFILE_ID_CONTEXT);
        h.update(&self.encode());
        let d = h.finalize();
        let b = d.as_bytes();
        ChunkProfileId(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// Refuse de comparer des identités de morceaux issues de profils
    /// différents. La comparaison porte sur le profil complet, pas sur l'id.
    pub fn ensure_comparable(&self, other: &ChunkProfile) -> Result<(), ProfileError> {
        if self == other {
            Ok(())
        } else {
            Err(ProfileError::Incompatible {
                left: *self,
                right: *other,
            })
        }
    }

    /// Le profil peut-il être produit par ce binaire ? Un profil d'une autre
    /// révision se lit et se compare, mais ne se reproduit pas.
    pub fn is_reproducible(&self) -> bool {
        self.revision == self.algorithm.current_revision()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_profile_round_trips() {
        let p = ChunkProfile::fastcdc2020(ChunkParams::default());
        assert_eq!(ChunkProfile::decode(&p.encode()), Ok(p));
        assert!(p.is_reproducible());
        assert_eq!(p.to_string(), "fastcdc2020 r1 65536/131072/262144");
    }

    #[test]
    fn incompatible_profiles_are_refused() {
        let a = ChunkProfile::fastcdc2020(ChunkParams::default());
        let mut b = a;
        b.avg = 64 * 1024;
        b.min = 32 * 1024;
        assert!(a.ensure_comparable(&a).is_ok());
        assert!(matches!(
            a.ensure_comparable(&b),
            Err(ProfileError::Incompatible { .. })
        ));
        let mut c = a;
        c.revision = 2;
        assert!(a.ensure_comparable(&c).is_err());
        assert!(!c.is_reproducible());
        assert_ne!(a.id(), b.id());
        assert_ne!(a.id(), c.id());
    }

    #[test]
    fn decode_rejects_hostile_input() {
        let p = ChunkProfile::fastcdc2020(ChunkParams::default());
        let mut bytes = p.encode();
        assert_eq!(
            ChunkProfile::decode(&bytes[..15]),
            Err(ProfileError::BadLength(15))
        );
        bytes[0] = 9;
        assert_eq!(
            ChunkProfile::decode(&bytes),
            Err(ProfileError::UnknownAlgorithm(9))
        );
        let mut bytes = p.encode();
        bytes[4..8].copy_from_slice(&u32::MAX.to_le_bytes()); // min > avg
        assert!(matches!(
            ChunkProfile::decode(&bytes),
            Err(ProfileError::BadSizes(_))
        ));
        let mut bytes = p.encode();
        bytes[2..4].copy_from_slice(&0u16.to_le_bytes());
        assert!(matches!(
            ChunkProfile::decode(&bytes),
            Err(ProfileError::BadSizes(_))
        ));
    }
}
