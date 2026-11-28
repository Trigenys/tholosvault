//! Découpage content-defined. Adopté : `fastcdc` (variante 2020, normalisation).
//! Le découpage est déterministe pour des paramètres donnés ; les paramètres sont
//! enregistrés dans l'en-tête de l'archive (voir `format::Header`).

use std::io::{self, Read};
use std::ops::Range;

use crate::error::{Error, Result};

/// Paramètres FastCDC en octets. Par défaut 64 KiB / 128 KiB / 256 KiB,
/// plage retenue par le rapport de recherche pour le tier « chaud ».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkParams {
    pub min: u32,
    pub avg: u32,
    pub max: u32,
}

impl Default for ChunkParams {
    fn default() -> Self {
        Self {
            min: 64 * 1024,
            avg: 128 * 1024,
            max: 256 * 1024,
        }
    }
}

impl ChunkParams {
    pub fn validate(&self) -> Result<()> {
        use fastcdc::v2020::{MAXIMUM_MAX, MINIMUM_MIN};
        if (self.min as usize) < MINIMUM_MIN {
            return Err(Error::BadChunkParams("min trop petit (< 64 octets)"));
        }
        if (self.max as usize) > MAXIMUM_MAX {
            return Err(Error::BadChunkParams("max trop grand (> 1 GiB)"));
        }
        if !(self.min <= self.avg && self.avg <= self.max) {
            return Err(Error::BadChunkParams("il faut min <= avg <= max"));
        }
        Ok(())
    }
}

/// Découpe `data` en plages contiguës couvrant tout le tampon, dans l'ordre.
/// Un tampon vide produit zéro plage.
pub fn split(data: &[u8], params: ChunkParams) -> Vec<Range<usize>> {
    if data.is_empty() {
        return Vec::new();
    }
    fastcdc::v2020::FastCDC::new(
        data,
        params.min as usize,
        params.avg as usize,
        params.max as usize,
    )
    .map(|c| c.offset..c.offset + c.length)
    .collect()
}

/// Découpe un flux en morceaux, dans l'ordre, sans jamais garder plus d'un
/// tampon de `params.max` octets en mémoire. Les coupes sont exactement celles
/// de [`split`] sur le même contenu (même algorithme, même normalisation) :
/// archiver en flux ou depuis un tampon produit les mêmes octets (L-001).
/// Un flux vide ne produit aucun morceau.
pub fn split_reader<R: Read>(
    source: R,
    params: ChunkParams,
) -> impl Iterator<Item = io::Result<Vec<u8>>> {
    fastcdc::v2020::StreamCDC::new(
        source,
        params.min as usize,
        params.avg as usize,
        params.max as usize,
    )
    .map(|r| {
        r.map(|c| c.data).map_err(|e| match e {
            fastcdc::v2020::Error::IoError(io) => io,
            other => io::Error::other(other.to_string()),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pseudo_random(len: usize, seed: u64) -> Vec<u8> {
        let mut x = seed | 1;
        (0..len)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x & 0xff) as u8
            })
            .collect()
    }

    #[test]
    fn covers_whole_buffer_in_order() {
        let data = pseudo_random(3 * 1024 * 1024, 7);
        let ranges = split(&data, ChunkParams::default());
        assert!(ranges.len() > 4);
        let mut cursor = 0;
        for r in &ranges {
            assert_eq!(r.start, cursor);
            cursor = r.end;
        }
        assert_eq!(cursor, data.len());
    }

    #[test]
    fn respects_bounds_except_last() {
        let p = ChunkParams::default();
        let data = pseudo_random(4 * 1024 * 1024, 11);
        let ranges = split(&data, p);
        for r in &ranges[..ranges.len() - 1] {
            let len = (r.end - r.start) as u32;
            assert!(len >= p.min && len <= p.max, "longueur {len}");
        }
    }

    #[test]
    fn deterministic() {
        let data = pseudo_random(1024 * 1024, 3);
        assert_eq!(
            split(&data, ChunkParams::default()),
            split(&data, ChunkParams::default())
        );
    }

    #[test]
    fn empty_is_empty() {
        assert!(split(&[], ChunkParams::default()).is_empty());
    }

    /// Lecteur qui ne rend qu'au plus `step` octets par appel (lectures courtes).
    struct Trickle<'a> {
        data: &'a [u8],
        step: usize,
    }

    impl Read for Trickle<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = self.step.min(buf.len()).min(self.data.len());
            buf[..n].copy_from_slice(&self.data[..n]);
            self.data = &self.data[n..];
            Ok(n)
        }
    }

    fn stream_pieces(data: &[u8], p: ChunkParams, step: usize) -> Vec<Vec<u8>> {
        split_reader(Trickle { data, step }, p)
            .collect::<io::Result<Vec<_>>>()
            .unwrap()
    }

    #[test]
    fn stream_cuts_equal_buffer_cuts() {
        let p = ChunkParams::default();
        for (len, seed) in [
            (1usize, 1u64),
            (1000, 2),
            (p.min as usize - 1, 3),
            (p.min as usize, 4),
            (p.max as usize, 5),
            (p.max as usize + 1, 6),
            (3 * 1024 * 1024 + 17, 7),
        ] {
            let data = pseudo_random(len, seed);
            let expected: Vec<Vec<u8>> = split(&data, p)
                .into_iter()
                .map(|r| data[r].to_vec())
                .collect();
            for step in [usize::MAX, 4096, 7] {
                assert_eq!(
                    stream_pieces(&data, p, step),
                    expected,
                    "longueur {len}, lectures de {step} octets"
                );
            }
        }
    }

    #[test]
    fn stream_of_nothing_is_empty() {
        assert!(stream_pieces(&[], ChunkParams::default(), 4096).is_empty());
    }

    #[test]
    fn stream_read_error_is_reported() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::new(io::ErrorKind::PermissionDenied, "refusé"))
            }
        }
        let first = split_reader(Broken, ChunkParams::default()).next();
        let err = first.expect("une erreur est rendue").unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
    }
}
