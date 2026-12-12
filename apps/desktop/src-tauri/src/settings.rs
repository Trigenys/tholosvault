//! Réglages persistants (écran 8 « Réglages et aide » de la maquette), rangés
//! en JSON dans le dossier de données de l'app (`settings.json`).
//!
//! Types d'échange (JSON, champs en `snake_case`) :
//!
//! - `settings_get()` → [`Settings`] (valeurs par défaut si le fichier n'existe pas) ;
//! - `settings_update(settings)` → [`Settings`] enregistrés, après validation ;
//! - `settings_reset()` → [`Settings`] par défaut, enregistrés.
//!
//! Un réglage invalide est refusé avec un message actionnable et le fichier
//! n'est pas modifié. Un fichier illisible est signalé, jamais écrasé
//! silencieusement (comme la bibliothèque).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::State;
use vault_core::{ContentProfile, RESERVE_CHOICES};

/// Schéma du fichier : clés ajoutées seulement, jamais renommées.
pub const SCHEMA: &str = "tholos-desktop-settings/1";

/// Réglages de l'app. Toute clé absente du fichier prend sa valeur par défaut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Type de contenu proposé par « Nouvelle archive » (`mixed`, `documents`, `compressed`).
    pub default_profile: String,
    /// Réserve de secours proposée par « Nouvelle archive », en % (3, 5 ou 10).
    pub default_reserve_percent: u8,
    /// Dossier où l'app crée les lecteurs (Linux, macOS) ; `None` : cache de
    /// l'app. Ignoré sous Windows (lettres de lecteur).
    pub mount_dir: Option<String>,
    /// Statistiques d'usage anonymes : désactivées par défaut, activées
    /// seulement par la personne (cadrage §4.3). Aucune n'est collectée ni
    /// envoyée dans cette version : le réglage enregistre le choix.
    pub usage_statistics: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            default_profile: ContentProfile::default().as_str().to_string(),
            default_reserve_percent: 5,
            mount_dir: None,
            usage_statistics: false,
        }
    }
}

impl Settings {
    /// Vérifie chaque réglage ; le premier refus est renvoyé, prêt à afficher.
    pub fn validate(&self) -> Result<(), String> {
        self.default_profile.parse::<ContentProfile>()?;
        if !RESERVE_CHOICES.contains(&self.default_reserve_percent) {
            return Err(format!(
                "réserve de secours de {} % non proposée : choisissez 3, 5 ou 10 %.",
                self.default_reserve_percent
            ));
        }
        if let Some(dir) = &self.mount_dir {
            let p = Path::new(dir);
            if dir.trim().is_empty() || !p.is_absolute() {
                return Err(format!(
                    "emplacement des lecteurs « {dir} » invalide : choisissez un dossier complet \
                     (par exemple dans votre dossier personnel), ou revenez à l'emplacement par défaut."
                ));
            }
            if p.exists() && !p.is_dir() {
                return Err(format!(
                    "« {dir} » est un fichier : choisissez un dossier pour les lecteurs."
                ));
            }
        }
        Ok(())
    }

    /// Dossier parent des lecteurs créés par l'app : le réglage, sinon
    /// `lecteurs/` dans le cache de l'app (`default_root`).
    pub fn mount_root(&self, default_root: &Path) -> PathBuf {
        match &self.mount_dir {
            Some(d) => PathBuf::from(d),
            None => default_root.to_path_buf(),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct SettingsFile {
    schema: String,
    #[serde(flatten)]
    settings: Settings,
}

/// Réglages persistés dans `file` ; lectures et écritures sérialisées.
pub struct SettingsStore {
    file: PathBuf,
    lock: Mutex<()>,
}

impl SettingsStore {
    pub fn new(file: PathBuf) -> Self {
        Self {
            file,
            lock: Mutex::new(()),
        }
    }

    /// Fichier des réglages (affiché dans « Détails techniques »).
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// Réglages enregistrés, ou par défaut si aucun ne l'a encore été.
    pub fn get(&self) -> Result<Settings, String> {
        let _guard = self.lock.lock().map_err(|_| poisoned())?;
        self.load()
    }

    /// Valide puis enregistre `settings` (remplacement complet).
    pub fn update(&self, settings: Settings) -> Result<Settings, String> {
        settings.validate()?;
        let _guard = self.lock.lock().map_err(|_| poisoned())?;
        self.save(&settings)?;
        Ok(settings)
    }

    /// Revient aux réglages par défaut, même si le fichier était illisible.
    pub fn reset(&self) -> Result<Settings, String> {
        let _guard = self.lock.lock().map_err(|_| poisoned())?;
        let settings = Settings::default();
        self.save(&settings)?;
        Ok(settings)
    }

    fn load(&self) -> Result<Settings, String> {
        match fs::read(&self.file) {
            Ok(bytes) => serde_json::from_slice::<SettingsFile>(&bytes)
                .map(|f| f.settings)
                .map_err(|e| {
                    format!(
                        "réglages illisibles ({e}) : {}. Utilisez « Rétablir les réglages par défaut » \
                         ou renommez ce fichier.",
                        self.file.display()
                    )
                }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(format!(
                "lecture des réglages impossible ({e}) : {}",
                self.file.display()
            )),
        }
    }

    fn save(&self, settings: &Settings) -> Result<(), String> {
        let body = serde_json::to_vec_pretty(&SettingsFile {
            schema: SCHEMA.to_string(),
            settings: settings.clone(),
        })
        .map_err(|e| format!("réglages non sérialisables : {e}"))?;
        crate::store::write_atomic(&self.file, &body).map_err(|e| {
            format!(
                "enregistrement des réglages impossible ({e}) : {}. Vérifiez les droits d'écriture du dossier.",
                self.file.display()
            )
        })
    }
}

fn poisoned() -> String {
    "réglages indisponibles après une erreur interne : redémarrez l'app".to_string()
}

/// Réglages actuels.
#[tauri::command]
pub fn settings_get(store: State<'_, SettingsStore>) -> Result<Settings, String> {
    store.get()
}

/// Enregistre les réglages après validation ; renvoie ce qui a été enregistré.
#[tauri::command]
pub fn settings_update(
    store: State<'_, SettingsStore>,
    settings: Settings,
) -> Result<Settings, String> {
    store.update(settings)
}

/// Rétablit les réglages par défaut.
#[tauri::command]
pub fn settings_reset(store: State<'_, SettingsStore>) -> Result<Settings, String> {
    store.reset()
}
