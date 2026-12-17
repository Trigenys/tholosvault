//! Historique en phrases simples (écran 8 de la maquette, « Réglages et
//! aide ») : ce que l'app a fait sur les archives (création, contrôle,
//! réparation, extraction, ouverture comme un lecteur, fermeture), du plus récent au plus
//! ancien, dans le vocabulaire de l'interface.
//!
//! Persisté dans `history.json` (dossier de données de l'app), borné à
//! [`MAX_ENTRIES`] entrées, écrit atomiquement. Aucun contenu de fichier,
//! aucune racine ni empreinte : seulement le chemin de l'archive, son nom, la
//! date et une phrase.
//!
//! Types d'échange (JSON, champs en `snake_case`) :
//!
//! - `history_list(limit?)` → liste de [`HistoryEntry`], la plus récente d'abord ;
//! - `history_clear()` → nombre d'entrées effacées.
//!
//! Un échec d'écriture de l'historique n'échoue jamais l'action elle-même :
//! il est signalé dans le journal de l'app.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::store::write_atomic;

/// Nombre maximal d'entrées conservées (les plus anciennes sont oubliées).
pub const MAX_ENTRIES: usize = 500;

/// Nature d'une entrée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryKind {
    Created,
    CreateCancelled,
    Checked,
    Repaired,
    Extracted,
    ExtractCancelled,
    Opened,
    Closed,
}

/// Une ligne de l'historique.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    /// Date, en secondes depuis l'époque Unix.
    pub at: u64,
    pub kind: HistoryKind,
    /// Archive concernée (chemin tel que demandé).
    pub path: String,
    /// Nom du fichier d'archive, pour l'affichage.
    pub name: String,
    /// Faux si l'action a révélé un problème (archive abîmée, réparation impossible).
    pub ok: bool,
    /// Phrase prête à afficher.
    pub message: String,
}

#[derive(Default, Serialize, Deserialize)]
struct HistoryFile {
    entries: Vec<HistoryEntry>,
}

/// Historique de l'app. Créé vide par `register` ; `attach` le relie à son
/// fichier au démarrage (sans fichier, il reste en mémoire).
#[derive(Default)]
pub struct History {
    file: OnceLock<PathBuf>,
    entries: Mutex<Vec<HistoryEntry>>,
}

impl History {
    /// Relie l'historique à `file` et charge les entrées existantes. Un
    /// fichier illisible est mis de côté (`.illisible`) plutôt qu'écrasé.
    pub fn attach(&self, file: PathBuf) -> Result<(), String> {
        let loaded = load(&file)?;
        if let Ok(mut entries) = self.entries.lock() {
            *entries = loaded;
        }
        self.file
            .set(file)
            .map_err(|_| "historique déjà relié à un fichier".to_string())
    }

    /// Ajoute une entrée datée de maintenant.
    pub fn record(
        &self,
        kind: HistoryKind,
        path: &str,
        ok: bool,
        message: String,
    ) -> Result<HistoryEntry, String> {
        let entry = HistoryEntry {
            at: unix_now(),
            kind,
            path: path.to_string(),
            name: display_name(path),
            ok,
            message,
        };
        let mut entries = self.entries.lock().map_err(|_| busy())?;
        entries.push(entry.clone());
        if entries.len() > MAX_ENTRIES {
            let excess = entries.len() - MAX_ENTRIES;
            entries.drain(..excess);
        }
        self.save(&entries)?;
        Ok(entry)
    }

    /// Entrées, de la plus récente à la plus ancienne, au plus `limit`.
    pub fn list(&self, limit: Option<usize>) -> Result<Vec<HistoryEntry>, String> {
        let entries = self.entries.lock().map_err(|_| busy())?;
        Ok(entries
            .iter()
            .rev()
            .take(limit.unwrap_or(MAX_ENTRIES))
            .cloned()
            .collect())
    }

    /// Efface tout l'historique ; renvoie le nombre d'entrées effacées.
    pub fn clear(&self) -> Result<usize, String> {
        let mut entries = self.entries.lock().map_err(|_| busy())?;
        let n = entries.len();
        entries.clear();
        self.save(&entries)?;
        Ok(n)
    }

    /// Ajoute une entrée sans faire échouer l'action en cours.
    pub fn note(&self, kind: HistoryKind, path: &str, ok: bool, message: String) {
        if let Err(e) = self.record(kind, path, ok, message) {
            eprintln!("tholosvault : {e}");
        }
    }

    fn save(&self, entries: &[HistoryEntry]) -> Result<(), String> {
        let Some(file) = self.file.get() else {
            return Ok(());
        };
        let body = serde_json::to_vec_pretty(&HistoryFile {
            entries: entries.to_vec(),
        })
        .map_err(|e| format!("historique non enregistré : {e}"))?;
        write_atomic(file, &body).map_err(|e| {
            format!(
                "historique non enregistré dans « {} » : {e}. Vérifiez la place disponible.",
                file.display()
            )
        })
    }
}

fn load(file: &Path) -> Result<Vec<HistoryEntry>, String> {
    let body = match fs::read(file) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("historique illisible « {} » : {e}", file.display())),
    };
    match serde_json::from_slice::<HistoryFile>(&body) {
        Ok(h) => Ok(h.entries),
        Err(_) => {
            let mut aside = file.as_os_str().to_os_string();
            aside.push(".illisible");
            let _ = fs::rename(file, PathBuf::from(&aside));
            eprintln!(
                "tholosvault : historique illisible, mis de côté sous « {} »",
                PathBuf::from(aside).display()
            );
            Ok(Vec::new())
        }
    }
}

fn busy() -> String {
    "historique indisponible après une erreur interne : redémarrez l'app".to_string()
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Nom du fichier d'archive, ou le chemin entier s'il n'en a pas.
pub fn display_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string())
}

/// Taille lisible en unités décimales françaises (« 4,2 Mo »).
pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["octets", "ko", "Mo", "Go", "To"];
    if bytes < 1000 {
        return format!("{bytes} {}", if bytes > 1 { "octets" } else { "octet" });
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit]).replace('.', ",")
}

/// « 1 fichier », « 3 fichiers ».
pub fn files_phrase(n: u64) -> String {
    format!("{n} fichier{}", if n > 1 { "s" } else { "" })
}

/// Historique, du plus récent au plus ancien (au plus `limit` entrées, 500 par défaut).
#[tauri::command]
pub fn history_list(
    history: State<'_, History>,
    limit: Option<usize>,
) -> Result<Vec<HistoryEntry>, String> {
    history.list(limit)
}

/// Efface l'historique ; renvoie le nombre d'entrées effacées.
#[tauri::command]
pub fn history_clear(history: State<'_, History>) -> Result<usize, String> {
    history.clear()
}
