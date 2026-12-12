//! Bibliothèque : liste des archives connues de l'app, rangée en JSON dans le
//! dossier de données de l'app. Elle ne garde que des chemins : les chiffres
//! affichés sont relus à chaque fois dans l'archive (tables seules, L-002).
//! Seul le résultat du dernier contrôle (ou de la dernière réparation) y est
//! rangé, pour la colonne « Dernier contrôle » et l'état « En bon état » /
//! « À réparer » de « Mes archives », sans relire l'archive en entier.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::commands::{overview, ArchiveOverview};

/// Schéma du fichier : clés ajoutées seulement, jamais renommées.
const SCHEMA: &str = "tholos-desktop-library/1";

#[derive(Debug, Default, Serialize, Deserialize)]
struct LibraryFile {
    schema: String,
    archives: Vec<String>,
    /// Dernier contrôle par archive (clé ajoutée : absente des fichiers antérieurs).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    checks: BTreeMap<String, LastCheck>,
}

/// Opération qui a produit le dernier contrôle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckSource {
    /// « Contrôler », mode rapide (échantillon).
    QuickCheck,
    /// « Contrôler », mode complet.
    FullCheck,
    /// « Réparer » (contrôle complet avant, et après s'il y a eu écriture).
    Repair,
}

/// Résultat du dernier contrôle d'une archive, tel que rangé dans la bibliothèque.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastCheck {
    /// Fin du contrôle, en secondes depuis l'époque Unix.
    pub at: u64,
    pub source: CheckSource,
    /// Contenu intègre à la fin de l'opération.
    pub healthy: bool,
    /// Dégâts éventuels reconstructibles par la réserve de secours.
    pub repairable: bool,
    /// Parties abîmées restantes.
    pub damaged_chunks: u64,
    /// Fichiers touchés restants.
    pub affected_files: u64,
    /// Taille et date de modification (ms Unix) du fichier contrôlé : s'ils
    /// ont changé depuis (archive remplacée, réparée ailleurs), le contrôle ne
    /// la décrit plus (`stale` dans [`LibraryItem`]). Une altération silencieuse
    /// du disque ne change ni l'une ni l'autre : seul un nouveau contrôle la voit.
    pub file_len: u64,
    pub file_modified_ms: u64,
}

impl LastCheck {
    /// Résultat horodaté maintenant ; taille et date relues dans le fichier.
    pub fn now(
        path: &str,
        source: CheckSource,
        healthy: bool,
        repairable: bool,
        damaged_chunks: u64,
        affected_files: u64,
    ) -> Self {
        let (file_len, file_modified_ms) = file_stamp(path).unwrap_or((0, 0));
        Self {
            at: unix_now(),
            source,
            healthy,
            repairable,
            damaged_chunks,
            affected_files,
            file_len,
            file_modified_ms,
        }
    }
}

/// État affiché dans « Mes archives ».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveStatus {
    /// Dernier contrôle sain, archive inchangée depuis : « En bon état ».
    Healthy,
    /// Dernier contrôle avec dégâts, archive inchangée depuis : « À réparer ».
    NeedsRepair,
    /// Jamais contrôlée, ou modifiée depuis le dernier contrôle.
    Unchecked,
    /// Introuvable ou illisible (voir `error`).
    Unreadable,
}

/// Une archive de la bibliothèque, lisible ou non.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LibraryItem {
    pub path: String,
    pub name: String,
    /// Bilan de l'archive ; absent si elle est introuvable ou illisible.
    pub overview: Option<ArchiveOverview>,
    /// Message actionnable quand l'archive ne s'ouvre plus.
    pub error: Option<String>,
    /// Dernier contrôle ou dernière réparation connus.
    pub last_check: Option<LastCheck>,
    /// Vrai si le fichier a changé depuis `last_check` (taille ou date).
    pub stale: bool,
    pub status: ArchiveStatus,
}

/// Bibliothèque persistée dans `file` ; les écritures sont sérialisées.
pub struct Library {
    file: PathBuf,
    lock: Mutex<()>,
}

impl Library {
    pub fn new(file: PathBuf) -> Self {
        Self {
            file,
            lock: Mutex::new(()),
        }
    }

    /// Archives connues, dans l'ordre d'ajout, chacune relue dans son fichier.
    pub fn list(&self) -> Result<Vec<LibraryItem>, String> {
        let _guard = self.lock.lock().map_err(|_| poisoned())?;
        let data = self.load()?;
        Ok(data
            .archives
            .iter()
            .map(|p| item(p, data.checks.get(p)))
            .collect())
    }

    /// Ajoute une archive après l'avoir ouverte ; sans effet si elle est déjà là.
    pub fn add(&self, path: &str) -> Result<LibraryItem, String> {
        let canonical = fs::canonicalize(path).map_err(|e| {
            format!("archive introuvable : « {path} » ({e}). Vérifiez le chemin ou choisissez un autre fichier.")
        })?;
        let canonical = canonical.to_string_lossy().into_owned();
        overview(&canonical)?;
        let _guard = self.lock.lock().map_err(|_| poisoned())?;
        let mut data = self.load()?;
        if !data.archives.contains(&canonical) {
            data.archives.push(canonical.clone());
            self.save(&data)?;
        }
        Ok(item(&canonical, data.checks.get(&canonical)))
    }

    /// Range le résultat d'un contrôle ou d'une réparation de `path`. Sans
    /// effet (et `Ok(false)`) si l'archive n'est pas dans la bibliothèque :
    /// contrôler n'ajoute rien à « Mes archives ».
    pub fn record_check(&self, path: &str, check: LastCheck) -> Result<bool, String> {
        let Ok(canonical) = fs::canonicalize(path) else {
            return Ok(false);
        };
        let canonical = canonical.to_string_lossy().into_owned();
        let _guard = self.lock.lock().map_err(|_| poisoned())?;
        let mut data = self.load()?;
        if !data.archives.contains(&canonical) {
            return Ok(false);
        }
        data.checks.insert(canonical, check);
        self.save(&data)?;
        Ok(true)
    }

    /// Retire une archive de la liste ; le fichier `.vault` n'est jamais touché.
    pub fn remove(&self, path: &str) -> Result<(), String> {
        let _guard = self.lock.lock().map_err(|_| poisoned())?;
        let mut data = self.load()?;
        let before = data.archives.len();
        data.archives.retain(|p| p != path);
        let had_check = data.checks.remove(path).is_some();
        if data.archives.len() != before || had_check {
            self.save(&data)?;
        }
        Ok(())
    }

    fn load(&self) -> Result<LibraryFile, String> {
        match fs::read(&self.file) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| {
                format!(
                    "bibliothèque illisible ({e}) : {}. Renommez ce fichier pour repartir d'une bibliothèque vide.",
                    self.file.display()
                )
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(LibraryFile::default()),
            Err(e) => Err(format!(
                "lecture de la bibliothèque impossible ({e}) : {}",
                self.file.display()
            )),
        }
    }

    /// Écriture atomique : fichier temporaire voisin puis renommage.
    fn save(&self, data: &LibraryFile) -> Result<(), String> {
        let write = || -> std::io::Result<()> {
            let body = serde_json::to_vec_pretty(&LibraryFile {
                schema: SCHEMA.to_string(),
                archives: data.archives.clone(),
                checks: data.checks.clone(),
            })?;
            crate::store::write_atomic(&self.file, &body)
        };
        write().map_err(|e| {
            format!(
                "enregistrement de la bibliothèque impossible ({e}) : {}. Vérifiez les droits d'écriture du dossier.",
                self.file.display()
            )
        })
    }
}

fn item(path: &str, check: Option<&LastCheck>) -> LibraryItem {
    let name = Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string());
    let (overview, error) = match overview(path) {
        Ok(o) => (Some(o), None),
        Err(e) => (None, Some(e)),
    };
    let stale = check.is_some_and(|c| file_stamp(path) != Some((c.file_len, c.file_modified_ms)));
    let status = match check {
        _ if error.is_some() => ArchiveStatus::Unreadable,
        Some(_) if stale => ArchiveStatus::Unchecked,
        Some(c) if c.healthy => ArchiveStatus::Healthy,
        Some(_) => ArchiveStatus::NeedsRepair,
        None => ArchiveStatus::Unchecked,
    };
    LibraryItem {
        path: path.to_string(),
        name,
        overview,
        error,
        last_check: check.cloned(),
        stale,
        status,
    }
}

/// Taille et date de modification (millisecondes Unix) du fichier.
fn file_stamp(path: &str) -> Option<(u64, u64)> {
    let meta = fs::metadata(path).ok()?;
    let modified = meta
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_millis() as u64;
    Some((meta.len(), modified))
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn poisoned() -> String {
    "bibliothèque indisponible après une erreur interne : redémarrez l'app".to_string()
}
