//! « Extraire… » (écran 4 de la maquette, « Contenu d'une archive ») :
//! recopie de tout ou partie d'une archive dans un dossier, avec progression
//! et annulation. Adaptateur mince vers `vault-core`, même comportement que
//! `tholos extract` :
//!
//! - **en flux** : chaque fichier est écrit morceau par morceau (chaque
//!   morceau vérifié par son empreinte avant écriture, `Archive::read_chunk`),
//!   la mémoire reste bornée par un morceau ;
//! - **jamais de fichier tronqué** : écriture dans un fichier voisin
//!   `<nom>.tholos-part`, renommé seulement une fois complet ; un morceau
//!   abîmé ou une annulation suppriment ce fichier temporaire et laissent la
//!   cible intacte ;
//! - **idempotent** : un fichier déjà présent, de même taille et dont chaque
//!   morceau a l'empreinte attendue (`vault_core::merkle::file_content_matches`),
//!   n'est pas réécrit. Relancer une extraction interrompue ne refait que ce
//!   qui manque ou diffère ;
//! - **chemins sûrs** : chaque chemin d'archive passe par
//!   `vault_core::path::components` (aucune sortie du dossier choisi).
//!
//! Types d'échange (JSON, champs en `snake_case`, comme le reste de l'app) :
//!
//! - entrée : `archive_extract(path, dest, selection, on_event)` : `dest` est
//!   le dossier de destination (créé s'il manque), `selection` la liste des
//!   chemins à extraire tels que listés par `list_entries` (fichier, ou dossier
//!   sans barre initiale ; liste vide : toute l'archive) ;
//!   `archive_extract_cancel(path)` ;
//! - événements [`ExtractEvent`] (`{"event": "started" | "progress" | "finished" | "cancelled", …}`) ;
//! - résultat : [`ExtractReport`], ou `null` si l'extraction a été annulée.

use std::collections::HashMap;
use std::fs;
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::State;
use vault_core::Archive;

use crate::commands::open;
use crate::history::{files_phrase, human_bytes, History, HistoryKind};

/// Suffixe des fichiers en cours d'écriture (le même que `tholos extract`).
pub const PART_SUFFIX: &str = ".tholos-part";

/// Nombre maximal d'événements `progress` par extraction (hors dernier) :
/// borne le trafic IPC quelle que soit la taille de l'archive.
pub const MAX_PROGRESS_EVENTS: u64 = 200;

/// Événement de progression envoyé pendant l'extraction.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum ExtractEvent {
    /// Début : nombre de fichiers retenus et octets à produire.
    Started { files_total: u64, bytes_total: u64 },
    /// Avancement : `current` est le fichier en cours (chemin d'archive).
    /// `bytes_done` compte aussi les fichiers déjà à jour (relus, pas réécrits).
    Progress {
        files_done: u64,
        files_total: u64,
        bytes_done: u64,
        bytes_total: u64,
        current: String,
    },
    /// Fin, avec le bilan complet.
    Finished { report: ExtractReport },
    /// Annulé à la demande : les fichiers déjà terminés restent en place
    /// (complets et vérifiés), le fichier en cours n'a pas été créé.
    Cancelled { files_done: u64, bytes_done: u64 },
}

/// Fichier qui n'a pas pu être extrait.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExtractFailure {
    /// Chemin dans l'archive.
    pub path: String,
    /// Raison, prête à afficher.
    pub reason: String,
}

/// Bilan d'une extraction.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExtractReport {
    /// Dossier de destination.
    pub dest: String,
    /// Fichiers retenus par la sélection.
    pub files_total: u64,
    /// Fichiers écrits.
    pub extracted: u64,
    /// Fichiers déjà présents avec le bon contenu : rien n'a été réécrit.
    pub up_to_date: u64,
    /// Fichiers non extraits (partie abîmée, droit d'écriture…).
    pub failed: Vec<ExtractFailure>,
    /// Octets écrits.
    pub bytes_written: u64,
    pub elapsed_ms: u64,
    /// Vrai si tous les fichiers retenus sont en place.
    pub ok: bool,
    /// Phrase prête à afficher.
    pub message: String,
}

/// Extractions en cours, par chemin d'archive, pour l'annulation.
#[derive(Default)]
pub struct Extractions {
    running: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl Extractions {
    fn start(&self, path: &str) -> Result<Arc<AtomicBool>, String> {
        let mut running = self.running.lock().map_err(|_| busy())?;
        if running.contains_key(path) {
            return Err(format!(
                "une extraction de « {path} » est déjà en cours : attendez sa fin ou arrêtez-la."
            ));
        }
        let flag = Arc::new(AtomicBool::new(false));
        running.insert(path.to_string(), flag.clone());
        Ok(flag)
    }

    fn finish(&self, path: &str) {
        if let Ok(mut running) = self.running.lock() {
            running.remove(path);
        }
    }

    /// Demande l'arrêt de l'extraction de `path` ; faux s'il n'y en a pas.
    pub fn cancel(&self, path: &str) -> bool {
        match self.running.lock() {
            Ok(running) => running
                .get(path)
                .map(|f| f.store(true, Ordering::Relaxed))
                .is_some(),
            Err(_) => false,
        }
    }
}

fn busy() -> String {
    "extraction indisponible après une erreur interne : redémarrez l'app".to_string()
}

/// Suivi de l'avancement, émis au plus [`MAX_PROGRESS_EVENTS`] fois.
struct Progress<'a> {
    emit: &'a mut dyn FnMut(ExtractEvent),
    step: u64,
    next: u64,
    files_done: u64,
    files_total: u64,
    bytes_done: u64,
    bytes_total: u64,
}

impl Progress<'_> {
    fn advance(&mut self, bytes: u64, current: &str) {
        self.bytes_done += bytes;
        if self.bytes_done >= self.next {
            self.next = self.bytes_done + self.step;
            self.send(current);
        }
    }

    fn file_done(&mut self, current: &str) {
        self.files_done += 1;
        if self.files_done == self.files_total {
            self.send(current);
        }
    }

    fn send(&mut self, current: &str) {
        (self.emit)(ExtractEvent::Progress {
            files_done: self.files_done,
            files_total: self.files_total,
            bytes_done: self.bytes_done,
            bytes_total: self.bytes_total,
            current: current.to_string(),
        });
    }
}

/// Issue de l'extraction d'un fichier.
enum Outcome {
    Written(u64),
    UpToDate,
    Cancelled,
}

/// Extraction bloquante, sans état Tauri : `emit` reçoit les événements,
/// `cancel` est consulté après chaque morceau. `Ok(None)` si annulé.
pub fn run_extract(
    path: &str,
    dest: &str,
    selection: &[String],
    cancel: &AtomicBool,
    emit: &mut dyn FnMut(ExtractEvent),
) -> Result<Option<ExtractReport>, String> {
    let archive = open(path)?;
    let out_dir = dest_dir(dest)?;
    let sel: Vec<&str> = selection.iter().map(String::as_str).collect();
    let chosen = archive.select(&sel).map_err(|e| {
        format!(
            "sélection refusée : {e}. Choisissez des fichiers ou des dossiers affichés dans le contenu de l'archive."
        )
    })?;
    let start = Instant::now();
    let bytes_total: u64 = chosen.iter().map(|&i| archive.files()[i].size).sum();
    emit(ExtractEvent::Started {
        files_total: chosen.len() as u64,
        bytes_total,
    });
    let mut progress = Progress {
        emit,
        step: bytes_total.div_ceil(MAX_PROGRESS_EVENTS).max(1),
        next: 0,
        files_done: 0,
        files_total: chosen.len() as u64,
        bytes_done: 0,
        bytes_total,
    };
    let (mut extracted, mut up_to_date, mut bytes_written) = (0u64, 0u64, 0u64);
    let mut failed = Vec::new();
    for &idx in &chosen {
        let rel = archive.files()[idx].path.clone();
        match extract_one(&archive, idx, &out_dir, cancel, &mut progress) {
            Ok(Outcome::Written(n)) => {
                extracted += 1;
                bytes_written += n;
            }
            Ok(Outcome::UpToDate) => up_to_date += 1,
            Ok(Outcome::Cancelled) => {
                let (files_done, bytes_done) = (progress.files_done, progress.bytes_done);
                (progress.emit)(ExtractEvent::Cancelled {
                    files_done,
                    bytes_done,
                });
                return Ok(None);
            }
            Err(reason) => failed.push(ExtractFailure {
                path: rel.clone(),
                reason,
            }),
        }
        progress.file_done(&rel);
        if cancel.load(Ordering::Relaxed) && progress.files_done < progress.files_total {
            let (files_done, bytes_done) = (progress.files_done, progress.bytes_done);
            (progress.emit)(ExtractEvent::Cancelled {
                files_done,
                bytes_done,
            });
            return Ok(None);
        }
    }
    let report = ExtractReport {
        dest: dest.to_string(),
        files_total: chosen.len() as u64,
        message: message(extracted, up_to_date, bytes_written, &failed),
        ok: failed.is_empty(),
        extracted,
        up_to_date,
        failed,
        bytes_written,
        elapsed_ms: start.elapsed().as_millis() as u64,
    };
    (progress.emit)(ExtractEvent::Finished {
        report: report.clone(),
    });
    Ok(Some(report))
}

fn message(extracted: u64, up_to_date: u64, bytes: u64, failed: &[ExtractFailure]) -> String {
    let mut m = format!(
        "{} extrait{} ({})",
        files_phrase(extracted),
        if extracted > 1 { "s" } else { "" },
        human_bytes(bytes)
    );
    if up_to_date > 0 {
        m.push_str(&format!(", {} déjà à jour", files_phrase(up_to_date)));
    }
    m.push('.');
    if !failed.is_empty() {
        m.push_str(&format!(
            " {} non extrait{} : lancez « Contrôler » puis « Réparer », puis relancez l'extraction \
             (les fichiers déjà en place ne seront pas recopiés).",
            files_phrase(failed.len() as u64),
            if failed.len() > 1 { "s" } else { "" }
        ));
    }
    m
}

/// Dossier de destination : chemin complet, créé s'il manque, jamais un fichier.
fn dest_dir(dest: &str) -> Result<PathBuf, String> {
    let dir = PathBuf::from(dest);
    if dest.trim().is_empty() || !dir.is_absolute() {
        return Err(format!(
            "dossier de destination « {dest} » invalide : choisissez un dossier complet."
        ));
    }
    if dir.exists() && !dir.is_dir() {
        return Err(format!(
            "« {dest} » est un fichier : choisissez un dossier où extraire."
        ));
    }
    fs::create_dir_all(&dir).map_err(|e| {
        format!("impossible de créer le dossier « {dest} » : {e}. Choisissez un dossier où vous pouvez écrire.")
    })?;
    Ok(dir)
}

fn extract_one(
    ar: &Archive,
    idx: usize,
    out_dir: &Path,
    cancel: &AtomicBool,
    progress: &mut Progress<'_>,
) -> Result<Outcome, String> {
    let entry = &ar.files()[idx];
    let rel = entry.path.as_str();
    let dest = safe_join(out_dir, rel)?;
    if is_up_to_date(ar, idx, &dest)? {
        progress.advance(entry.size, rel);
        return Ok(Outcome::UpToDate);
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("dossier « {} » non créé : {e}", parent.display()))?;
    }
    let mut part = dest.clone().into_os_string();
    part.push(PART_SUFFIX);
    let part = PathBuf::from(part);
    let written = write_part(ar, idx, &part, cancel, progress);
    match written {
        Ok(Some(n)) => {
            fs::rename(&part, &dest).map_err(|e| {
                let _ = fs::remove_file(&part);
                format!("« {} » non remplacé : {e}", dest.display())
            })?;
            Ok(Outcome::Written(n))
        }
        Ok(None) => {
            let _ = fs::remove_file(&part);
            Ok(Outcome::Cancelled)
        }
        Err(e) => {
            let _ = fs::remove_file(&part);
            Err(e)
        }
    }
}

/// Écrit le fichier `idx` dans `part`, morceau par morceau ; `Ok(None)` si
/// l'arrêt a été demandé.
fn write_part(
    ar: &Archive,
    idx: usize,
    part: &Path,
    cancel: &AtomicBool,
    progress: &mut Progress<'_>,
) -> Result<Option<u64>, String> {
    let entry = &ar.files()[idx];
    let file = fs::File::create(part)
        .map_err(|e| format!("écriture impossible dans « {} » : {e}", part.display()))?;
    let mut w = BufWriter::new(file);
    let mut written = 0u64;
    for &chunk in &entry.chunks {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let data = ar
            .read_chunk(chunk)
            .map_err(|_| "une partie de ce fichier est abîmée dans l'archive".to_string())?;
        w.write_all(&data)
            .map_err(|e| format!("écriture interrompue : {e}. Vérifiez la place disponible"))?;
        written += data.len() as u64;
        progress.advance(data.len() as u64, &entry.path);
    }
    w.flush()
        .map_err(|e| format!("écriture interrompue : {e}. Vérifiez la place disponible"))?;
    Ok(Some(written))
}

/// Vrai si `dest` est un fichier régulier (pas un lien) de la taille attendue
/// et dont le contenu correspond, morceau par morceau, aux empreintes de
/// l'archive (même règle que `tholos extract`).
fn is_up_to_date(ar: &Archive, idx: usize, dest: &Path) -> Result<bool, String> {
    let meta = match fs::symlink_metadata(dest) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(format!("« {} » illisible : {e}", dest.display())),
    };
    if !meta.is_file() || meta.len() != ar.files()[idx].size {
        return Ok(false);
    }
    let file =
        fs::File::open(dest).map_err(|e| format!("« {} » illisible : {e}", dest.display()))?;
    vault_core::merkle::file_content_matches(ar, idx, BufReader::new(file))
        .map_err(|e| format!("comparaison de « {} » impossible : {e}", dest.display()))
}

/// Refuse les chemins qui sortiraient du dossier choisi (règle de `vault_core::path`).
fn safe_join(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let parts = vault_core::path::components(rel)
        .map_err(|e| format!("chemin refusé dans l'archive : {e}"))?;
    let mut out = root.to_path_buf();
    out.extend(parts);
    Ok(out)
}

/// Extrait tout ou partie d'une archive hors du fil de l'UI ; progression sur
/// `on_event`. Renvoie le bilan, ou `null` si la personne a arrêté
/// l'extraction (les fichiers déjà terminés restent en place).
#[tauri::command]
pub async fn archive_extract(
    extractions: State<'_, Extractions>,
    history: State<'_, History>,
    path: String,
    dest: String,
    selection: Vec<String>,
    on_event: Channel<ExtractEvent>,
) -> Result<Option<ExtractReport>, String> {
    if !Path::new(&path).is_file() {
        return Err(format!(
            "archive introuvable : « {path} ». Vérifiez qu'elle n'a pas été déplacée ou retirez-la de la liste."
        ));
    }
    let flag = extractions.start(&path)?;
    let key = path.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        // Un canal fermé (fenêtre rechargée) n'arrête pas l'extraction.
        let mut emit = |e: ExtractEvent| {
            let _ = on_event.send(e);
        };
        run_extract(&path, &dest, &selection, &flag, &mut emit)
    })
    .await
    .map_err(|e| format!("l'extraction a été interrompue : {e}."));
    extractions.finish(&key);
    let report = result??;
    match &report {
        Some(r) => history.note(
            HistoryKind::Extracted,
            &key,
            r.ok,
            format!("Extraction vers « {} » : {}", r.dest, r.message),
        ),
        None => history.note(
            HistoryKind::ExtractCancelled,
            &key,
            true,
            "Extraction arrêtée : les fichiers déjà terminés sont complets, aucun fichier partiel n'a été laissé."
                .into(),
        ),
    }
    Ok(report)
}

/// Demande l'arrêt de l'extraction en cours de `path` ; faux si aucune ne tourne.
#[tauri::command]
pub fn archive_extract_cancel(extractions: State<'_, Extractions>, path: String) -> bool {
    extractions.cancel(&path)
}
