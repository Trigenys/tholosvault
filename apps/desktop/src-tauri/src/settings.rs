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
use tauri::{Manager, State};
use vault_core::{ContentProfile, RESERVE_CHOICES};

/// Schéma du fichier : clés ajoutées seulement, jamais renommées.
pub const SCHEMA: &str = "tholos-desktop-settings/1";

/// Lettres de lecteur proposables sous Windows (A: à D: : disquettes et
/// disque système, comme l'écran « Ouvrir comme un lecteur »).
pub const DRIVE_LETTERS: &str = "EFGHIJKLMNOPQRSTUVWXYZ";

/// « Vitesse » (section « Performances » de l'écran 8) : part de l'ordinateur
/// consacrée aux calculs parallèles de l'app (aujourd'hui, le calcul de la
/// réserve de secours à la création d'une archive).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speed {
    /// « Automatique » : tous les cœurs sauf un, laissé à l'interface et au système.
    #[default]
    Auto,
    /// « Économiser l'ordinateur » : la moitié des cœurs.
    Economy,
    /// « Le plus vite possible » : tous les cœurs.
    Fastest,
}

impl Speed {
    /// Nombre de fils de calcul pour `available` cœurs (au moins un).
    pub fn worker_threads(self, available: usize) -> usize {
        let n = available.max(1);
        match self {
            Speed::Auto => (n - 1).max(1),
            Speed::Economy => (n / 2).max(1),
            Speed::Fastest => n,
        }
    }

    /// Exécute `work` avec le nombre de fils de calcul de ce réglage (pool
    /// rayon dédié, celui qu'utilise le cœur pour la réserve de secours).
    /// Si le pool ne peut être créé, `work` tourne avec le pool global.
    pub fn run<T: Send>(self, work: impl FnOnce() -> T + Send) -> T {
        let available = std::thread::available_parallelism().map_or(1, |n| n.get());
        match rayon::ThreadPoolBuilder::new()
            .num_threads(self.worker_threads(available))
            .thread_name(|i| format!("tholos-calcul-{i}"))
            .build()
        {
            Ok(pool) => pool.install(work),
            Err(e) => {
                eprintln!("tholosvault : réglage de vitesse non appliqué ({e}).");
                work()
            }
        }
    }
}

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
    /// « Lettre proposée » (Windows) : lettre essayée en premier quand la
    /// personne laisse « Automatique » à l'ouverture comme un lecteur ;
    /// `None` : « La première libre ». Ignorée hors Windows.
    pub preferred_drive_letter: Option<String>,
    /// « Vitesse » (section « Performances »).
    pub speed: Speed,
    /// « Chercher les mises à jour au démarrage » : activé par défaut (maquette).
    /// Aucune recherche n'est faite dans cette version (binaires publiés sur
    /// GitHub Releases) : le réglage enregistre le choix.
    pub check_updates_at_startup: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            default_profile: ContentProfile::default().as_str().to_string(),
            default_reserve_percent: 5,
            mount_dir: None,
            usage_statistics: false,
            preferred_drive_letter: None,
            speed: Speed::default(),
            check_updates_at_startup: true,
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
        if let Some(letter) = &self.preferred_drive_letter {
            if normalize_letter(letter).is_none() {
                return Err(format!(
                    "lettre de lecteur « {letter} » non proposée : choisissez une lettre de E: à Z:, \
                     ou « La première libre »."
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

/// `"e"`, `"E:"`, `"E:\\"` → `"E:"` ; `None` hors de E: à Z:.
pub fn normalize_letter(letter: &str) -> Option<String> {
    let t = letter.trim().trim_end_matches(['\\', '/']);
    let t = t.strip_suffix(':').unwrap_or(t);
    let mut chars = t.chars();
    let c = chars.next()?.to_ascii_uppercase();
    (chars.next().is_none() && DRIVE_LETTERS.contains(c)).then(|| format!("{c}:"))
}

/// Réglage de vitesse en vigueur ; « Automatique » si les réglages manquent
/// ou sont illisibles (une création ne doit pas échouer pour ce réglage).
pub fn current_speed<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Speed {
    app.try_state::<SettingsStore>()
        .and_then(|s| s.get().ok())
        .map(|s| s.speed)
        .unwrap_or_default()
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
    pub fn update(&self, mut settings: Settings) -> Result<Settings, String> {
        settings.validate()?;
        // Forme unique enregistrée : « E: ».
        settings.preferred_drive_letter = settings
            .preferred_drive_letter
            .as_deref()
            .and_then(normalize_letter);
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
