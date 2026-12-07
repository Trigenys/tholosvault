//! Identité logique d'un morceau (TV-RD-001).
//!
//! L'identité logique est la couche stable sur laquelle reposent la
//! déduplication, le cache, la réparation et le delta : elle ne dépend que du
//! contenu clair, jamais de la disposition physique (codec, extents, offsets).
//!
//! - **Format v1 (figé)** : `ChunkId = BLAKE3(clair)`, en mode `hash` standard.
//!   C'est la valeur stockée dans l'index des morceaux et utilisée comme feuille
//!   de Merkle ; la modifier casserait toutes les archives existantes.
//! - **Proposition v2** : `ChunkId = BLAKE3-derive_key(contexte, clair)`. Le mode
//!   `derive_key` sépare le domaine des identifiants de morceau de celui des
//!   nœuds de Merkle (`0x01 ‖ gauche ‖ droite`) : en v1, un morceau de 65 octets
//!   de cette forme a le même hachage qu'un nœud interne. Ce n'est pas une
//!   attaque connue contre v1 (le nombre de feuilles est fixé par la table des
//!   fichiers), c'est une défense en profondeur. Hors format v1 : n'entre dans
//!   un format qu'avec un ADR (porte TV-RD-030). Aucun écrivain ne l'utilise.
//!
//! Les vecteurs de test `tests/vectors/identity-v1.txt` figent ces deux schémas
//! et les frontières FastCDC ; ils doivent être identiques sous Linux et Windows.

use std::fmt;

use crate::merkle::{self, Hash};

/// Contexte BLAKE3 `derive_key` du schéma v2 proposé. Figé dès sa publication :
/// le changer change toutes les identités v2.
pub const V2_CHUNK_CONTEXT: &str = "tholosvault 2026-12-04 chunk identity v2";

/// Identifiant logique d'un morceau (32 octets).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChunkId([u8; 32]);

impl ChunkId {
    /// Longueur d'un identifiant en octets.
    pub const LEN: usize = 32;

    /// Identité v1 (figée) d'un contenu clair : identique à
    /// [`merkle::chunk_id`] et à la valeur de l'index des morceaux.
    pub fn of(clear: &[u8]) -> Self {
        Self(merkle::chunk_id(clear))
    }

    pub const fn from_bytes(bytes: Hash) -> Self {
        Self(bytes)
    }

    pub const fn as_bytes(&self) -> &Hash {
        &self.0
    }

    pub fn to_hex(&self) -> String {
        merkle::to_hex(&self.0)
    }

    /// Lit 64 chiffres hexadécimaux (minuscules ou majuscules).
    pub fn from_hex(s: &str) -> Option<Self> {
        let s = s.as_bytes();
        if s.len() != 2 * Self::LEN {
            return None;
        }
        let mut out = [0u8; 32];
        for (i, pair) in s.chunks_exact(2).enumerate() {
            out[i] = (hex_digit(pair[0])? << 4) | hex_digit(pair[1])?;
        }
        Some(Self(out))
    }
}

fn hex_digit(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

impl From<Hash> for ChunkId {
    fn from(h: Hash) -> Self {
        Self(h)
    }
}

impl From<ChunkId> for Hash {
    fn from(id: ChunkId) -> Self {
        id.0
    }
}

impl fmt::Debug for ChunkId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ChunkId({})", self.to_hex())
    }
}

impl fmt::Display for ChunkId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

/// Schéma de calcul de l'identité logique.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum IdentityScheme {
    /// Format v1 : BLAKE3 du contenu clair (figé).
    Blake3Clear,
    /// Proposition v2 : BLAKE3 `derive_key` avec [`V2_CHUNK_CONTEXT`].
    /// Expérimental, hors format.
    Blake3DerivedV2,
}

impl IdentityScheme {
    pub fn chunk_id(self, clear: &[u8]) -> ChunkId {
        match self {
            Self::Blake3Clear => ChunkId::of(clear),
            Self::Blake3DerivedV2 => {
                let mut h = blake3::Hasher::new_derive_key(V2_CHUNK_CONTEXT);
                h.update(clear);
                ChunkId(*h.finalize().as_bytes())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_matches_merkle_chunk_id() {
        for data in [&b""[..], b"abc", &[0u8; 4096]] {
            assert_eq!(ChunkId::of(data).as_bytes(), &merkle::chunk_id(data));
            assert_eq!(
                IdentityScheme::Blake3Clear.chunk_id(data),
                ChunkId::of(data)
            );
        }
    }

    #[test]
    fn v2_is_domain_separated_from_v1_and_merkle_nodes() {
        let a = ChunkId::of(b"a");
        let b = ChunkId::of(b"b");
        let mut node_like = vec![0x01u8];
        node_like.extend_from_slice(a.as_bytes());
        node_like.extend_from_slice(b.as_bytes());
        // v1 : un morceau de la forme d'un nœud a le hachage du nœud.
        let node = merkle::merkle_root(&[*a.as_bytes(), *b.as_bytes()]);
        assert_eq!(ChunkId::of(&node_like).as_bytes(), &node);
        // v2 : plus de collision de domaine.
        let v2 = IdentityScheme::Blake3DerivedV2.chunk_id(&node_like);
        assert_ne!(v2.as_bytes(), &node);
        assert_ne!(v2, ChunkId::of(&node_like));
    }

    #[test]
    fn hex_round_trip_and_rejects() {
        let id = ChunkId::of(b"tholos");
        assert_eq!(ChunkId::from_hex(&id.to_hex()), Some(id));
        assert_eq!(ChunkId::from_hex(&id.to_hex().to_uppercase()), Some(id));
        assert_eq!(ChunkId::from_hex("00"), None);
        assert_eq!(ChunkId::from_hex(&"g".repeat(64)), None);
        assert_eq!(format!("{id}"), id.to_hex());
    }
}
