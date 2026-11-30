//! Bibliothèque : liste des archives connues de l'app, rangée en JSON dans le
//! dossier de données de l'app. Elle ne garde que des chemins : les chiffres
//! affichés sont relus à chaque fois dans l'archive (tables seules, L-002).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::commands::{overview, ArchiveOverview};

/// Schéma du fichier : clés ajoutées seulement, jamais renommées.
const SCHEMA: &str = "tholos-desktop-library/1";

#[derive(Debug, Default, Serialize, Deserialize)]
struct LibraryFile {
    schema: String,
    archives: Vec<String>,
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
        Ok(self.load()?.archives.iter().map(|p| item(p)).collect())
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
        Ok(item(&canonical))
    }

    /// Retire une archive de la liste ; le fichier `.vault` n'est jamais touché.
    pub fn remove(&self, path: &str) -> Result<(), String> {
        let _guard = self.lock.lock().map_err(|_| poisoned())?;
        let mut data = self.load()?;
        let before = data.archives.len();
        data.archives.retain(|p| p != path);
        if data.archives.len() != before {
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
        let dir = self.file.parent().unwrap_or(Path::new("."));
        let write = || -> std::io::Result<()> {
            fs::create_dir_all(dir)?;
            let body = serde_json::to_vec_pretty(&LibraryFile {
                schema: SCHEMA.to_string(),
                archives: data.archives.clone(),
            })?;
            let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
            tmp.write_all(&body)?;
            tmp.as_file().sync_all()?;
            tmp.persist(&self.file).map_err(|e| e.error)?;
            Ok(())
        };
        write().map_err(|e| {
            format!(
                "enregistrement de la bibliothèque impossible ({e}) : {}. Vérifiez les droits d'écriture du dossier.",
                self.file.display()
            )
        })
    }
}

fn item(path: &str) -> LibraryItem {
    let name = Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string());
    match overview(path) {
        Ok(o) => LibraryItem {
            path: path.to_string(),
            name,
            overview: Some(o),
            error: None,
        },
        Err(e) => LibraryItem {
            path: path.to_string(),
            name,
            overview: None,
            error: Some(e),
        },
    }
}

fn poisoned() -> String {
    "bibliothèque indisponible après une erreur interne : redémarrez l'app".to_string()
}
