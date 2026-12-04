//! Identifiants de contenu et arbres de Merkle BLAKE3.
//!
//! Séparation de domaine par premier octet : 0x00 feuille vide, 0x01 nœud interne,
//! 0x02 feuille de fichier (dans la racine d'archive). Un nœud impair est promu
//! tel quel au niveau supérieur. Une feuille seule est sa propre racine.

use std::io::{self, Read};

/// Hachage BLAKE3 de 32 octets.
pub type Hash = [u8; 32];

const DOMAIN_EMPTY: u8 = 0x00;
const DOMAIN_NODE: u8 = 0x01;
const DOMAIN_FILE: u8 = 0x02;

/// Identifiant d'un morceau : BLAKE3 de son contenu clair.
pub fn chunk_id(data: &[u8]) -> Hash {
    *blake3::hash(data).as_bytes()
}

/// Racine de Merkle d'une liste ordonnée de feuilles.
pub fn merkle_root(leaves: &[Hash]) -> Hash {
    if leaves.is_empty() {
        return *blake3::hash(&[DOMAIN_EMPTY]).as_bytes();
    }
    let mut level: Vec<Hash> = leaves.to_vec();
    while level.len() > 1 {
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        for pair in level.chunks(2) {
            if pair.len() == 2 {
                let mut h = blake3::Hasher::new();
                h.update(&[DOMAIN_NODE]);
                h.update(&pair[0]);
                h.update(&pair[1]);
                next.push(*h.finalize().as_bytes());
            } else {
                next.push(pair[0]);
            }
        }
        level = next;
    }
    level[0]
}

/// Racine compatible avec merkle_root, calculée sans allocation de tableau
/// de feuilles. Une seule racine de sous-arbre par niveau, fusion gauche-droite.
/// None si le nombre de feuilles dépasse la capacité de représentation.
pub(crate) fn merkle_root_iter(leaves: impl Iterator<Item = Hash>) -> Option<Hash> {
    fn parent(left: Hash, right: Hash) -> Hash {
        let mut h = blake3::Hasher::new();
        h.update(&[DOMAIN_NODE]);
        h.update(&left);
        h.update(&right);
        *h.finalize().as_bytes()
    }

    let mut levels: [Option<Hash>; usize::BITS as usize] = [None; usize::BITS as usize];
    for mut leaf in leaves {
        let level = levels.iter().position(Option::is_none)?;
        for slot in &mut levels[..level] {
            leaf = parent(slot.take()?, leaf);
        }
        levels[level] = Some(leaf);
    }
    // Les sous-arbres les plus petits sont les plus à droite. Les feuilles
    // impaires sont promues sans duplication, comme dans merkle_root.
    let mut root = None;
    for left in levels.into_iter().flatten() {
        root = Some(match root {
            Some(right) => parent(left, right),
            None => left,
        });
    }
    Some(root.unwrap_or_else(|| *blake3::hash(&[DOMAIN_EMPTY]).as_bytes()))
}

/// Feuille d'un fichier dans l'arbre d'archive : lie chemin, taille et racine.
pub fn file_leaf(path: &str, size: u64, file_root: &Hash) -> Hash {
    let mut h = blake3::Hasher::new();
    h.update(&[DOMAIN_FILE]);
    h.update(&(path.len() as u16).to_le_bytes());
    h.update(path.as_bytes());
    h.update(&size.to_le_bytes());
    h.update(file_root);
    *h.finalize().as_bytes()
}

pub fn to_hex(h: &Hash) -> String {
    let mut s = String::with_capacity(64);
    for b in h {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// Vrai si `source` contient exactement la suite de morceaux `expected`
/// (longueur claire, identifiant), et rien après. La lecture s'arrête au
/// premier morceau différent ; la mémoire est bornée par le plus grand morceau
/// attendu. Aucun découpage n'est refait : les frontières sont celles de
/// l'archive, ce qui rend la comparaison indépendante des paramètres CDC.
pub fn stream_matches<R, I>(mut source: R, expected: I) -> io::Result<bool>
where
    R: Read,
    I: IntoIterator<Item = (u32, Hash)>,
{
    let mut buf = Vec::new();
    for (len, id) in expected {
        buf.resize(len as usize, 0);
        match source.read_exact(&mut buf) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(false),
            Err(e) => return Err(e),
        }
        if chunk_id(&buf) != id {
            return Ok(false);
        }
    }
    let mut one = [0u8; 1];
    loop {
        match source.read(&mut one) {
            Ok(0) => return Ok(true),
            Ok(_) => return Ok(false),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
}

/// Vrai si `source` a exactement le contenu du fichier d'indice `file` de
/// l'archive, comparé morceau par morceau aux empreintes des tables : rien
/// n'est décompressé. Sert à ne pas réécrire un fichier déjà à jour
/// (extraction relancée, synchronisation). Indice hors table : `false`.
pub fn file_content_matches<R: Read>(
    ar: &crate::reader::Archive,
    file: usize,
    source: R,
) -> io::Result<bool> {
    let Some(f) = ar.files().get(file) else {
        return Ok(false);
    };
    let chunks = ar.chunks();
    let mut expected = Vec::with_capacity(f.chunks.len());
    for &i in &f.chunks {
        let Some(c) = chunks.get(i as usize) else {
            return Ok(false);
        };
        expected.push((c.len, c.hash));
    }
    stream_matches(source, expected)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces(parts: &[&[u8]]) -> Vec<(u32, Hash)> {
        parts
            .iter()
            .map(|p| (p.len() as u32, chunk_id(p)))
            .collect()
    }

    #[test]
    fn stream_matches_exact_content_only() {
        let exp = pieces(&[b"abc", b"defg", b""]);
        assert!(stream_matches(&b"abcdefg"[..], exp.clone()).unwrap());
        assert!(
            !stream_matches(&b"abcdefgh"[..], exp.clone()).unwrap(),
            "octet en trop"
        );
        assert!(
            !stream_matches(&b"abcdef"[..], exp.clone()).unwrap(),
            "tronqué"
        );
        assert!(
            !stream_matches(&b"abcdefG"[..], exp.clone()).unwrap(),
            "modifié"
        );
        assert!(
            !stream_matches(&b"abdcefg"[..], exp).unwrap(),
            "même octets, autre ordre"
        );
        assert!(
            stream_matches(&b""[..], Vec::new()).unwrap(),
            "fichier vide"
        );
        assert!(!stream_matches(&b"x"[..], Vec::new()).unwrap());
    }

    #[test]
    fn stream_matches_reports_read_errors() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::new(io::ErrorKind::PermissionDenied, "refusé"))
            }
        }
        let err = stream_matches(Broken, pieces(&[b"a"])).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn single_leaf_is_root() {
        let leaf = chunk_id(b"a");
        assert_eq!(merkle_root(&[leaf]), leaf);
    }

    #[test]
    fn empty_root_is_stable_and_distinct() {
        let e = merkle_root(&[]);
        assert_eq!(e, merkle_root(&[]));
        assert_ne!(e, chunk_id(b""));
    }

    #[test]
    fn order_matters() {
        let a = chunk_id(b"a");
        let b = chunk_id(b"b");
        assert_ne!(merkle_root(&[a, b]), merkle_root(&[b, a]));
    }

    #[test]
    fn incremental_root_matches_reference() {
        let leaves: Vec<Hash> = (0..1025u32)
            .map(|n| chunk_id(&n.to_le_bytes()))
            .collect();
        for n in (0..=257).chain([511, 512, 513, 1023, 1024, 1025]) {
            assert_eq!(
                merkle_root_iter(leaves[..n].iter().copied()),
                Some(merkle_root(&leaves[..n])),
                "nombre de feuilles {n}"
            );
        }
    }

    #[test]
    fn odd_promotion() {
        let l: Vec<Hash> = [b"a", b"b", b"c"].iter().map(|s| chunk_id(*s)).collect();
        let ab = merkle_root(&l[..2]);
        let mut h = blake3::Hasher::new();
        h.update(&[DOMAIN_NODE]);
        h.update(&ab);
        h.update(&l[2]);
        assert_eq!(merkle_root(&l), *h.finalize().as_bytes());
    }
}
