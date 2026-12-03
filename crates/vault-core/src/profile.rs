//! Profils de contenu : réglages de construction déduits du type de contenu
//! déclaré par la personne (assistant « Nouvelle archive » de l'app desktop),
//! réutilisables par toute surface. Le profil ne change que le niveau zstd ;
//! le format écrit reste identique et le niveau est inscrit dans l'en-tête.

use std::fmt;
use std::str::FromStr;

use crate::codec;
use crate::parity::ParityOptions;
use crate::writer::PackOptions;

/// Budgets de réserve de secours (parité, en %) proposés aux surfaces grand public.
pub const RESERVE_CHOICES: [u8; 3] = [3, 5, 10];

/// Type de contenu à archiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ContentProfile {
    /// Contenu varié : niveau par défaut du format.
    #[default]
    Mixed,
    /// Documents, code, données texte : très compressibles, niveau élevé.
    Documents,
    /// Photos, vidéos, musique, jeux déjà compressés : la compression gagne peu,
    /// niveau bas pour aller vite (la déduplication reste entière).
    Compressed,
}

impl ContentProfile {
    pub const ALL: [ContentProfile; 3] = [Self::Mixed, Self::Documents, Self::Compressed];

    /// Niveau zstd retenu pour ce profil.
    pub fn level(self) -> i32 {
        match self {
            Self::Mixed => codec::DEFAULT_LEVEL,
            Self::Documents => 19,
            Self::Compressed => 3,
        }
    }

    /// Identifiant stable (IPC, CLI, fichiers de réglages).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mixed => "mixed",
            Self::Documents => "documents",
            Self::Compressed => "compressed",
        }
    }

    /// Options de construction pour ce profil et ce budget de réserve de secours.
    pub fn pack_options(self, reserve_percent: u8) -> PackOptions {
        PackOptions {
            level: self.level(),
            parity: ParityOptions {
                percent: reserve_percent,
                ..ParityOptions::default()
            },
            ..PackOptions::default()
        }
    }
}

impl fmt::Display for ContentProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ContentProfile {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|p| p.as_str() == s)
            .ok_or_else(|| {
                format!(
                    "type de contenu inconnu « {s} » (attendu : mixed, documents ou compressed)"
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_round_trip() {
        for p in ContentProfile::ALL {
            assert_eq!(p.as_str().parse::<ContentProfile>().unwrap(), p);
        }
        assert!("zip".parse::<ContentProfile>().is_err());
    }

    #[test]
    fn levels_stay_within_zstd_range_and_mixed_is_the_default() {
        assert_eq!(ContentProfile::default().level(), codec::DEFAULT_LEVEL);
        let range = zstd::compression_level_range();
        for p in ContentProfile::ALL {
            assert!(range.contains(&p.level()), "{p}");
        }
        assert!(ContentProfile::Compressed.level() < ContentProfile::Documents.level());
    }

    #[test]
    fn pack_options_carry_reserve_and_validate() {
        for percent in RESERVE_CHOICES {
            let opts = ContentProfile::Documents.pack_options(percent);
            assert_eq!(opts.parity.percent, percent);
            assert_eq!(opts.level, 19);
            opts.parity.validate().unwrap();
            opts.chunk.validate().unwrap();
        }
    }
}
