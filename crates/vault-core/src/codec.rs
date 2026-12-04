//! Compression par morceau. Adopté : crate `zstd`. Le déterminisme de l'encodage
//! est un contrat du format (L-001) : la version de zstd et le niveau sont
//! enregistrés dans l'en-tête et vérifiés par test de non-régression.

use crate::error::{Error, Result};

/// Identifiant de codec inscrit dans l'en-tête.
pub const CODEC_ZSTD: u8 = 1;

/// Niveau zstd par défaut (plage recommandée par le rapport : 15 à 19).
pub const DEFAULT_LEVEL: i32 = 15;

/// Version numérique de la bibliothèque zstd liée (ex. 10507 pour 1.5.7).
pub fn zstd_version() -> u32 {
    zstd::zstd_safe::version_number()
}

/// Compresse un morceau en une frame zstd autonome (taille d'origine incluse).
pub fn compress(data: &[u8], level: i32) -> Result<Vec<u8>> {
    zstd::bulk::compress(data, level).map_err(Error::Compress)
}

/// Décompresse une frame vers exactement `expected_len` octets.
pub fn decompress(frame: &[u8], expected_len: usize, index: u32) -> Result<Vec<u8>> {
    let out = zstd::bulk::decompress(frame, expected_len)
        .map_err(|source| Error::Decompress { index, source })?;
    if out.len() != expected_len {
        return Err(Error::Decompress {
            index,
            source: std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "longueur décompressée {} différente de l'attendu {}",
                    out.len(),
                    expected_len
                ),
            ),
        });
    }
    Ok(out)
}

/// Limites explicites pour un consommateur traitant des archives non fiables.
/// Ce contrat ne borne pas les tables, le cache ni le budget global de l'archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodeLimits {
    pub max_compressed: usize,
    pub max_output: usize,
    /// Log2 de la fenêtre maximale ; plage conservatrice portable.
    pub max_window_log: u32,
}

/// RFC 8878 §3.1.1.4 : fenêtre effective du profil, sans allocation.
/// La taille de contenu est déjà vérifiée par zstd-safe.
fn frame_window_size(frame: &[u8], content_size: u64) -> Option<u64> {
    let descriptor = *frame.get(4)?;
    if descriptor & 0x20 != 0 {
        return Some(content_size);
    }
    let window = *frame.get(5)?;
    let base = 1u64 << (10 + (window >> 3));
    Some(base + (base / 8) * u64::from(window & 7))
}

/// Profil strict : une frame autonome avec taille connue, sans suffixe ni
/// frame concaténée. Aucun changement de comportement du décodeur historique.
pub fn decompress_bounded(
    frame: &[u8],
    expected_len: usize,
    index: u32,
    limits: DecodeLimits,
) -> Result<Vec<u8>> {
    use std::io::Read;
    let invalid = |message: &'static str| Error::Decompress {
        index,
        source: std::io::Error::new(std::io::ErrorKind::InvalidData, message),
    };
    let decode_error = |source| Error::Decompress { index, source };
    if limits.max_compressed == 0
        || limits.max_output == 0
        || !(10..=30).contains(&limits.max_window_log)
        || frame.len() > limits.max_compressed
        || expected_len > limits.max_output
    {
        return Err(invalid("budget de décompression dépassé ou invalide"));
    }
    // Une frame zstd standard, pas une frame skippable ou magicless.
    if !frame.starts_with(&[0x28, 0xb5, 0x2f, 0xfd])
        || zstd::zstd_safe::find_frame_compressed_size(frame).ok() != Some(frame.len())
        || zstd::zstd_safe::get_frame_content_size(frame).ok() != Some(Some(expected_len as u64))
    {
        return Err(invalid("frame non canonique ou taille incohérente"));
    }
    // Le plafond applicatif doit être vérifié même si zstd choisit un chemin
    // interne qui n'alloue pas de tampon de fenêtre (ex. mono-segment).
    let window = frame_window_size(frame, expected_len as u64)
        .ok_or_else(|| invalid("descripteur de fenêtre absent"))?;
    if window > (1u64 << limits.max_window_log) {
        return Err(invalid("fenêtre zstd hors budget"));
    }
    // Défense en profondeur : conserver aussi le plafond du décodeur streaming.
    let mut decoder = zstd::stream::read::Decoder::with_buffer(frame).map_err(decode_error)?;
    decoder
        .window_log_max(limits.max_window_log)
        .map_err(decode_error)?;
    let mut out = Vec::new();
    out.try_reserve_exact(expected_len)
        .map_err(|_| invalid("allocation refusée"))?;
    out.resize(expected_len, 0);
    decoder.read_exact(&mut out).map_err(decode_error)?;
    let mut extra = [0u8; 1];
    if decoder.read(&mut extra).map_err(decode_error)? != 0 {
        return Err(invalid("sortie supplémentaire"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_deterministic() {
        let data: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect();
        let a = compress(&data, DEFAULT_LEVEL).unwrap();
        let b = compress(&data, DEFAULT_LEVEL).unwrap();
        assert_eq!(a, b, "même entrée, mêmes octets (L-001)");
        assert!(a.len() < data.len());
        assert_eq!(decompress(&a, data.len(), 0).unwrap(), data);
    }

    fn limits() -> DecodeLimits {
        DecodeLimits {
            max_compressed: 4096,
            max_output: 4096,
            max_window_log: 12,
        }
    }

    #[test]
    fn bounded_decode_accepts_writer_frame() {
        let data = b"contenu scientifique";
        let frame = compress(data, 3).unwrap();
        assert_eq!(
            decompress_bounded(&frame, data.len(), 0, limits()).unwrap(),
            data
        );
    }

    #[test]
    fn bounded_decode_refuses_limits_before_allocation() {
        let frame = compress(b"bonjour", 3).unwrap();
        assert!(decompress_bounded(&frame, usize::MAX, 0, limits()).is_err());
        assert!(decompress_bounded(
            &frame,
            7,
            0,
            DecodeLimits {
                max_compressed: 1,
                ..limits()
            }
        )
        .is_err());
        assert!(decompress_bounded(
            &frame,
            7,
            0,
            DecodeLimits {
                max_window_log: 63,
                ..limits()
            }
        )
        .is_err());
        assert!(decompress_bounded(&frame, 6, 0, limits()).is_err());
    }

    #[test]
    fn bounded_decode_refuses_truncated_or_multiple_frames() {
        let frame = compress(b"bonjour", 3).unwrap();
        for n in 0..frame.len() {
            assert!(decompress_bounded(&frame[..n], 7, 0, limits()).is_err());
        }
        let mut appended = frame.clone();
        appended.extend_from_slice(&frame);
        assert!(decompress_bounded(&appended, 7, 0, limits()).is_err());
        let mut suffixed = frame;
        suffixed.push(0);
        assert!(decompress_bounded(&suffixed, 7, 0, limits()).is_err());
    }

    #[test]
    fn bounded_decode_refuses_window_above_policy() {
        // Une frame mono-segment de 4 KiB exige une fenêtre de 4 KiB.
        let data = vec![7u8; 4096];
        let frame = compress(&data, 3).unwrap();
        assert_ne!(frame[4] & 0x20, 0);
        assert_eq!(frame_window_size(&frame, 4096), Some(4096));
        assert_eq!(
            decompress_bounded(&frame, data.len(), 0, limits()).unwrap(),
            data
        );
        assert!(decompress_bounded(
            &frame,
            data.len(),
            0,
            DecodeLimits {
                max_window_log: 10,
                ..limits()
            }
        )
        .is_err());
    }

    #[test]
    fn frame_window_descriptor_boundaries() {
        // RFC 8878: 10 + exponent, puis 1/8 de base par mantisse.
        let mut header = [0x28, 0xb5, 0x2f, 0xfd, 0, 0];
        for (byte, expected) in [(0, 1024), (7, 1920), (8, 2048), (17, 4608)] {
            header[5] = byte;
            assert_eq!(frame_window_size(&header, 17), Some(expected));
        }
        header[5] = 255;
        assert_eq!(frame_window_size(&header, 17), Some(15u64 << 38));
        assert_eq!(frame_window_size(&header[..5], 17), None);
        header[4] = 0x20;
        assert_eq!(frame_window_size(&header[..5], 4096), Some(4096));
        assert_eq!(frame_window_size(&header[..4], 4096), None);
    }

    #[test]
    fn wrong_length_is_an_error() {
        let frame = compress(b"bonjour", 3).unwrap();
        assert!(decompress(&frame, 3, 0).is_err());
    }
}
