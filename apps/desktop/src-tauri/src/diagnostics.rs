//! Fichier de diagnostic (écran 8 « Réglages et aide », cadrage §4
//! « Journal / Diagnostics ») : état de l'app à joindre à une demande d'aide.
//!
//! Types d'échange (JSON, champs en `snake_case`) :
//!
//! - `diagnostics_report()` → [`DiagnosticReport`] (aperçu avant export) ;
//! - `diagnostics_export(dest)` → [`DiagnosticExport`] : le même contenu,
//!   écrit en JSON lisible dans `dest` (écriture atomique).
//!
//! Sans secrets : le fichier ne contient ni contenu ni liste de fichiers
//! d'archive, ni racine Merkle ; le dossier personnel est remplacé par `~`
//! dans tous les chemins et messages. Il ne contient que ce que la personne
//! voit déjà à l'écran : versions, système, composant d'ouverture, réglages,
//! nom et état de chaque archive de la liste, lecteurs ouverts. Rien n'est
//! envoyé : la personne choisit où l'enregistrer et à qui le transmettre.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{Manager, State};

use crate::commands::{app_info, AppInfo};
use crate::driver::{detect, DriverStatus};
use crate::library::{Library, LibraryItem};
use crate::mount::{MountInfo, Mounts};
use crate::settings::{Settings, SettingsStore};

/// Schéma du fichier : clés ajoutées seulement, jamais renommées.
pub const SCHEMA: &str = "tholos-desktop-diagnostic/1";

/// Remplaçant du dossier personnel dans le fichier.
pub const HOME_PLACEHOLDER: &str = "~";

/// Système de la machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SystemInfo {
    /// `linux`, `windows`, `macos`…
    pub os: String,
    /// `x86_64`, `aarch64`…
    pub arch: String,
    /// `unix` ou `windows`.
    pub family: String,
}

/// Une archive de la liste « Mes archives », sans son contenu.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ArchiveDigest {
    /// Nom du fichier `.vault`.
    pub name: String,
    /// Faux si l'archive est introuvable ou illisible (voir `error`).
    pub readable: bool,
    pub format_version: Option<u16>,
    pub files: Option<u64>,
    pub archive_bytes: Option<u64>,
    pub parity_percent: Option<f64>,
    /// Message d'erreur, dossier personnel masqué.
    pub error: Option<String>,
}

/// Lecteur ouvert, sans son emplacement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MountDigest {
    /// Nom du fichier `.vault`.
    pub name: String,
    pub backend: String,
    pub files: u64,
    pub bytes: u64,
}

/// Contenu du fichier de diagnostic.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DiagnosticReport {
    pub schema: String,
    /// Création du rapport, en secondes depuis l'époque Unix.
    pub generated_at: u64,
    pub app: AppInfo,
    pub system: SystemInfo,
    pub driver: DriverStatus,
    /// Réglages (emplacement des lecteurs masqué) ; absent s'ils sont illisibles.
    pub settings: Option<Settings>,
    pub settings_error: Option<String>,
    /// Archives de la liste, dans l'ordre d'ajout ; vide si la liste est illisible.
    pub archives: Vec<ArchiveDigest>,
    pub library_error: Option<String>,
    pub mounts: Vec<MountDigest>,
    /// Ce qui a été retiré du rapport, en une phrase.
    pub privacy: String,
}

/// Résultat d'un export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiagnosticExport {
    /// Fichier écrit (tel que demandé).
    pub path: String,
    pub bytes: u64,
}

/// Masque le dossier personnel dans un texte (chemins, messages).
#[derive(Debug, Clone, Default)]
pub struct Redactor {
    home: Option<String>,
}

impl Redactor {
    /// `home` : dossier personnel à masquer ; `None` : rien à masquer.
    pub fn new(home: Option<&Path>) -> Self {
        let home = home
            .map(|h| {
                h.to_string_lossy()
                    .trim_end_matches(['/', '\\'])
                    .to_string()
            })
            // Un dossier personnel racine (« / ») masquerait tout : ignoré.
            .filter(|h| h.len() > 1);
        Self { home }
    }

    pub fn apply(&self, text: &str) -> String {
        match &self.home {
            Some(h) => text.replace(h.as_str(), HOME_PLACEHOLDER),
            None => text.to_string(),
        }
    }
}

fn name_of(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "archive".into())
}

fn archive_digest(item: &LibraryItem, r: &Redactor) -> ArchiveDigest {
    let o = item.overview.as_ref();
    ArchiveDigest {
        name: item.name.clone(),
        readable: o.is_some(),
        format_version: o.map(|o| o.format_version),
        files: o.map(|o| o.files),
        archive_bytes: o.map(|o| o.archive_bytes),
        parity_percent: o.map(|o| o.parity_percent),
        error: item.error.as_deref().map(|e| r.apply(e)),
    }
}

fn mount_digest(m: &MountInfo) -> MountDigest {
    MountDigest {
        name: name_of(&m.path),
        backend: m.backend.clone(),
        files: m.files,
        bytes: m.bytes,
    }
}

/// Assemble le rapport sans état Tauri ; `home` est masqué partout.
pub fn build_report(
    library: &Library,
    mounts: &Mounts,
    settings: &SettingsStore,
    home: Option<&Path>,
) -> DiagnosticReport {
    let r = Redactor::new(home);
    let (settings, settings_error) = match settings.get() {
        Ok(mut s) => {
            s.mount_dir = s.mount_dir.map(|d| r.apply(&d));
            (Some(s), None)
        }
        Err(e) => (None, Some(r.apply(&e))),
    };
    let (archives, library_error) = match library.list() {
        Ok(items) => (items.iter().map(|i| archive_digest(i, &r)).collect(), None),
        Err(e) => (Vec::new(), Some(r.apply(&e))),
    };
    let mut driver = detect();
    driver.detail = driver.detail.map(|d| r.apply(&d));
    DiagnosticReport {
        schema: SCHEMA.into(),
        generated_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        app: app_info(),
        system: SystemInfo {
            os: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
            family: std::env::consts::FAMILY.into(),
        },
        driver,
        settings,
        settings_error,
        archives,
        library_error,
        mounts: mounts.list().iter().map(mount_digest).collect(),
        privacy:
            "Ni contenu ni liste de fichiers des archives ; dossier personnel remplacé par « ~ » ; \
                  aucun envoi automatique."
                .into(),
    }
}

/// Écrit le rapport en JSON lisible dans `dest` (remplacé s'il existe : le
/// sélecteur « Enregistrer sous » a déjà demandé confirmation).
pub fn export_report(report: &DiagnosticReport, dest: &str) -> Result<DiagnosticExport, String> {
    let path = Path::new(dest);
    if dest.trim().is_empty() {
        return Err("choisissez où enregistrer le fichier de diagnostic.".into());
    }
    if path.is_dir() {
        return Err(format!(
            "« {dest} » est un dossier : choisissez un nom de fichier (par exemple tholosvault-diagnostic.json)."
        ));
    }
    let mut body =
        serde_json::to_vec_pretty(report).map_err(|e| format!("rapport non sérialisable : {e}"))?;
    body.push(b'\n');
    crate::store::write_atomic(path, &body).map_err(|e| {
        format!(
            "impossible d'enregistrer le fichier de diagnostic dans « {dest} » ({e}) : choisissez \
             un dossier où vous pouvez écrire."
        )
    })?;
    Ok(DiagnosticExport {
        path: dest.to_string(),
        bytes: body.len() as u64,
    })
}

fn home<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Option<std::path::PathBuf> {
    app.path().home_dir().ok()
}

/// Aperçu du fichier de diagnostic.
#[tauri::command]
pub fn diagnostics_report<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    library: State<'_, Library>,
    mounts: State<'_, Mounts>,
    settings: State<'_, SettingsStore>,
) -> DiagnosticReport {
    build_report(&library, &mounts, &settings, home(&app).as_deref())
}

/// Enregistre le fichier de diagnostic dans `dest`.
#[tauri::command]
pub fn diagnostics_export<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    library: State<'_, Library>,
    mounts: State<'_, Mounts>,
    settings: State<'_, SettingsStore>,
    dest: String,
) -> Result<DiagnosticExport, String> {
    let report = build_report(&library, &mounts, &settings, home(&app).as_deref());
    export_report(&report, &dest)
}
