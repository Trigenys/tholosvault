//! Commandes Tauri : adaptateurs minces vers `vault-core`, fonctions ordinaires
//! appelables depuis les tests. Les erreurs sont des messages en français,
//! actionnables, affichés tels quels par l'UI.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::State;
use vault_core::{merkle, scan_dir, Archive};

use crate::library::{Library, LibraryItem};

/// Versions affichées par l'app (pied de page, Paramètres, diagnostics).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppInfo {
    /// Version de l'app desktop.
    pub app_version: String,
    /// Version de format écrite par ce cœur.
    pub format_version: u16,
    /// Plus ancienne version de format lisible.
    pub min_format_version: u16,
}

/// Versions de l'app, du cœur et du format.
#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        format_version: vault_core::format::FORMAT_VERSION,
        min_format_version: vault_core::format::MIN_FORMAT_VERSION,
    }
}

/// Bilan d'une archive pour la Bibliothèque et le Détail (`Archive::summary`,
/// sans décompression).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ArchiveOverview {
    pub format_version: u16,
    pub files: u64,
    pub logical_bytes: u64,
    pub archive_bytes: u64,
    pub unique_chunks: u64,
    pub dedup_saved_bytes: u64,
    pub parity_bytes: u64,
    pub parity_percent: f64,
    /// Taille logique / taille d'archive ; absent pour une archive vide.
    pub ratio: Option<f64>,
    /// Racine Merkle de l'archive, en hexadécimal.
    pub archive_root: String,
}

/// Un fichier de l'archive, tel que listé par la table des fichiers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EntryRow {
    /// Chemin relatif, séparateur `/`.
    pub path: String,
    pub size: u64,
    /// Nombre de morceaux référencés.
    pub chunks: usize,
    /// Racine Merkle du fichier, en hexadécimal.
    pub root: String,
}

pub(crate) fn open(path: &str) -> Result<Archive, String> {
    Archive::open(Path::new(path)).map_err(|e| {
        format!(
            "impossible d'ouvrir « {path} » : {e}. Vérifiez qu'il s'agit d'une archive tholosvault ; \
             si elle est abîmée, lancez « tholos verify » puis « tholos repair »."
        )
    })
}

pub(crate) fn overview(path: &str) -> Result<ArchiveOverview, String> {
    let s = open(path)?.summary();
    Ok(ArchiveOverview {
        format_version: s.format_version,
        files: s.files,
        logical_bytes: s.logical_bytes,
        archive_bytes: s.archive_bytes,
        unique_chunks: s.unique_chunks,
        dedup_saved_bytes: s.dedup_saved_bytes(),
        parity_bytes: s.parity_bytes,
        parity_percent: s.parity_percent(),
        ratio: s.ratio(),
        archive_root: merkle::to_hex(&s.archive_root),
    })
}

/// Ouvre une archive et renvoie son bilan.
#[tauri::command]
pub fn archive_overview(path: String) -> Result<ArchiveOverview, String> {
    overview(&path)
}

/// Fichiers de l'archive, dans l'ordre de la table (arborescence construite par l'UI).
#[tauri::command]
pub fn list_entries(path: String) -> Result<Vec<EntryRow>, String> {
    let archive = open(&path)?;
    Ok(archive
        .files()
        .iter()
        .map(|f| EntryRow {
            path: f.path.clone(),
            size: f.size,
            chunks: f.chunks.len(),
            root: merkle::to_hex(&f.root),
        })
        .collect())
}

/// Archives de la bibliothèque, relues une à une.
#[tauri::command]
pub fn library_list(library: State<'_, Library>) -> Result<Vec<LibraryItem>, String> {
    library.list()
}

/// Ajoute une archive à la bibliothèque (« Ouvrir ») après l'avoir ouverte.
#[tauri::command]
pub fn library_add(library: State<'_, Library>, path: String) -> Result<LibraryItem, String> {
    library.add(&path)
}

/// Retire une archive de la bibliothèque sans toucher au fichier.
#[tauri::command]
pub fn library_remove(library: State<'_, Library>, path: String) -> Result<(), String> {
    library.remove(&path)
}

/// Contenu d'un dossier avant archivage (récapitulatif de l'assistant).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FolderStats {
    pub files: u64,
    pub bytes: u64,
}

/// Compte les fichiers d'un dossier comme le ferait la construction.
#[tauri::command]
pub fn folder_stats(path: String) -> Result<FolderStats, String> {
    let dir = source_dir(&path)?;
    let s = scan_dir(&dir).map_err(|e| format!("impossible de parcourir « {path} » : {e}."))?;
    Ok(FolderStats {
        files: s.files,
        bytes: s.bytes,
    })
}

/// Demande de création d'une archive (assistant « Nouvelle archive »).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRequest {
    /// Dossier à archiver.
    pub source: String,
    /// Fichier d'archive à écrire.
    pub dest: String,
    /// Type de contenu (`mixed`, `documents`, `compressed`).
    pub profile: String,
    /// Réserve de secours, en % (3, 5 ou 10 dans l'app).
    pub reserve_percent: u8,
    /// Remplacer `dest` s'il existe (confirmé par la personne).
    #[serde(default)]
    pub replace: bool,
}

/// Résultat d'une création : bilan de construction et entrée de bibliothèque.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CreatedArchive {
    pub files: u64,
    pub input_bytes: u64,
    pub archive_bytes: u64,
    pub parity_bytes: u64,
    pub item: LibraryItem,
}

pub(crate) fn source_dir(path: &str) -> Result<PathBuf, String> {
    let dir = PathBuf::from(path);
    if !dir.is_dir() {
        return Err(format!(
            "dossier introuvable : « {path} ». Choisissez un dossier existant."
        ));
    }
    Ok(dir)
}

/// Construit l'archive (bloquant, sans progression ni annulation) ; partie
/// sans état de `archive_create` (voir `create::run_create`).
pub fn build_archive(req: &CreateRequest) -> Result<vault_core::PackSummary, String> {
    let never = std::sync::atomic::AtomicBool::new(false);
    crate::create::run_create(req, &never, &mut |_| {})
        .map(|s| s.expect("aucune annulation demandée"))
}
