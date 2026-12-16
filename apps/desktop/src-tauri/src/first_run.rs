//! « Premier lancement » (écran 2 de la maquette) : savoir si l'accueil a déjà
//! été parcouru. Un marqueur `first_run.json` est rangé à côté des réglages,
//! dans le dossier de données de l'app.
//!
//! Types d'échange (JSON, champs en `snake_case`) :
//!
//! - `first_run_status()` → [`FirstRunStatus`] ;
//! - `first_run_complete()` → [`FirstRunStatus`] (`completed` vrai), idempotent.
//!
//! L'accueil n'est pas proposé à une personne qui a déjà des archives dans sa
//! bibliothèque (version antérieure de l'app). Un marqueur illisible est
//! traité comme absent : revoir l'accueil est sans danger, et le terminer
//! réécrit le marqueur. Le marqueur est distinct des réglages : « Rétablir
//! les réglages par défaut » ne relance pas l'accueil.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::library::Library;
use crate::settings::SettingsStore;

/// Nom du marqueur, dans le dossier des réglages.
pub const FIRST_RUN_FILE: &str = "first_run.json";

/// Schéma du marqueur : clés ajoutées seulement, jamais renommées.
pub const SCHEMA: &str = "tholos-desktop-first-run/1";

/// Où en est l'accueil.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FirstRunStatus {
    /// Vrai : l'accueil a été terminé (ou la bibliothèque n'est pas vide) ;
    /// l'app ouvre directement « Mes archives ».
    pub completed: bool,
    /// Fin de l'accueil, en secondes depuis l'époque Unix (`None` si jamais terminé).
    pub completed_at: Option<u64>,
}

#[derive(Serialize, Deserialize)]
struct Marker {
    schema: String,
    completed_at: u64,
}

/// Emplacement du marqueur, à côté du fichier des réglages.
pub fn marker_file(settings_file: &Path) -> PathBuf {
    settings_file
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(FIRST_RUN_FILE)
}

fn read_marker(file: &Path) -> Option<u64> {
    let bytes = fs::read(file).ok()?;
    serde_json::from_slice::<Marker>(&bytes)
        .ok()
        .map(|m| m.completed_at)
}

/// État de l'accueil : marqueur présent, ou bibliothèque déjà garnie.
/// `library_has_archives` : `None` si la bibliothèque est illisible (l'accueil
/// est alors proposé, il ne touche pas à la bibliothèque).
pub fn status(marker: &Path, library_has_archives: Option<bool>) -> FirstRunStatus {
    let completed_at = read_marker(marker);
    FirstRunStatus {
        completed: completed_at.is_some() || library_has_archives == Some(true),
        completed_at,
    }
}

/// Termine l'accueil : écrit le marqueur s'il manque (la date de la première
/// fin est conservée).
pub fn complete(marker: &Path) -> Result<FirstRunStatus, String> {
    if let Some(at) = read_marker(marker) {
        return Ok(FirstRunStatus {
            completed: true,
            completed_at: Some(at),
        });
    }
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let body = serde_json::to_vec_pretty(&Marker {
        schema: SCHEMA.to_string(),
        completed_at: at,
    })
    .map_err(|e| format!("marqueur d'accueil non sérialisable : {e}"))?;
    crate::store::write_atomic(marker, &body).map_err(|e| {
        format!(
            "fin de l'accueil non enregistrée ({e}) : {}. Vérifiez les droits d'écriture du \
             dossier ; l'accueil sera proposé au prochain lancement.",
            marker.display()
        )
    })?;
    Ok(FirstRunStatus {
        completed: true,
        completed_at: Some(at),
    })
}

/// État de l'accueil (écran 2).
#[tauri::command]
pub fn first_run_status(
    settings: State<'_, SettingsStore>,
    library: State<'_, Library>,
) -> FirstRunStatus {
    let has_archives = library.list().ok().map(|l| !l.is_empty());
    status(&marker_file(settings.file()), has_archives)
}

/// Marque l'accueil comme terminé (« Continuer » de la dernière étape, ou « Passer »).
#[tauri::command]
pub fn first_run_complete(settings: State<'_, SettingsStore>) -> Result<FirstRunStatus, String> {
    complete(&marker_file(settings.file()))
}
