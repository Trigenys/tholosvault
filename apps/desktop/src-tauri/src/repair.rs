//! « Réparer » (écran 6 de la maquette) : reconstruction par la réserve de
//! secours locale (parité Reed-Solomon), adaptateur mince vers
//! `vault_core::repair_file`. Source « autre copie » : V1, hors de cette commande.
//!
//! Types d'échange (JSON, champs en `snake_case`) :
//!
//! - entrée : `archive_repair(request)` avec [`RepairRequest`]
//!   (`{"path": "…", "backup": true}`) ;
//! - résultat : [`RepairOutcome`] ; une erreur (`Err`) n'est renvoyée que si
//!   l'archive est inaccessible ou si l'écriture échoue. Une archive trop
//!   abîmée donne un bilan `unrepairable`, pas une erreur.
//!
//! La réparation n'est pas annulable : le cœur écrit une copie temporaire
//! puis la renomme, l'archive d'origine reste intacte jusqu'au renommage.

use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::State;
use vault_core::{repair_file, scan_file, Archive, Damage, Error};

use crate::history::{History, HistoryKind};
use crate::library::{CheckSource, LastCheck, Library};

/// Demande de réparation.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RepairRequest {
    /// Archive à réparer.
    pub path: String,
    /// Copier l'archive à côté avant toute écriture (« copie de sécurité préalable »).
    #[serde(default)]
    pub backup: bool,
}

/// Issue d'une réparation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RepairStatus {
    /// Rien n'était abîmé : aucune écriture, aucune copie.
    NothingToDo,
    /// Dégâts reconstruits ; l'archive est de nouveau en bon état.
    Repaired,
    /// Dégâts au-delà de la réserve de secours (ou archive sans réserve) : aucune écriture.
    Unrepairable,
}

/// Bilan de l'écran « Réparer ».
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RepairOutcome {
    pub status: RepairStatus,
    /// Parties (morceaux) abîmées avant réparation ; vide si l'index était illisible.
    pub damaged_chunks: Vec<u32>,
    /// Fichiers réparés (atteints avant, sains après).
    pub repaired_files: Vec<String>,
    /// Fichiers non récupérables avec la réserve de secours.
    pub unrecoverable_files: Vec<String>,
    /// Blocs (données et réserve) réécrits.
    pub patched_shards: u64,
    /// Copies de l'index de fin restaurées (0 à 2).
    pub trailer_copies_restored: u8,
    /// Contenu intègre après l'opération.
    pub healthy_after: bool,
    /// Chemin de la copie de sécurité, si elle a été faite.
    pub backup_path: Option<String>,
    /// Phrase prête à afficher.
    pub message: String,
}

/// Dégâts avant réparation : bilan complet si l'archive s'ouvre, sinon bilan
/// par shards seul (en-tête ou tables illisibles, réparables par la parité).
struct Before {
    damage: Damage,
    damaged_chunks: Vec<u32>,
    affected_files: Vec<String>,
}

fn inspect(path: &Path, shown: &str) -> Result<Before, String> {
    if let Ok(archive) = Archive::open(path) {
        let v = archive.verify();
        let mut affected: Vec<String> = archive
            .files_using_chunks(&v.bad_chunks)
            .into_iter()
            .map(str::to_string)
            .collect();
        for f in &v.bad_files {
            if !affected.contains(f) {
                affected.push(f.clone());
            }
        }
        // `verify` renseigne toujours `damage` ; à défaut, bilan par shards ci-dessous.
        // `archive` (vue mmap) est relâchée en sortant du bloc, avant toute écriture (I-001).
        if let Some(damage) = v.damage {
            return Ok(Before {
                damage,
                damaged_chunks: v.bad_chunks,
                affected_files: affected,
            });
        }
    }
    let damage = scan_file(path).map_err(|e| {
        format!(
            "« {shown} » n'est pas lisible comme archive tholosvault ({e}) : \
             aucune réparation possible depuis ce fichier ; utilisez une autre copie."
        )
    })?;
    Ok(Before {
        damage,
        damaged_chunks: Vec::new(),
        affected_files: Vec::new(),
    })
}

/// Chemin libre pour la copie de sécurité : `nom.avant-reparation.ext`, puis
/// `nom.avant-reparation-2.ext`, etc. Jamais d'écrasement.
fn backup_copy(path: &Path) -> Result<PathBuf, String> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "archive".into());
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    for n in 1..1000u32 {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!("-{n}")
        };
        let candidate = dir.join(format!("{stem}.avant-reparation{suffix}{ext}"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut out) => {
                let copy = fs::File::open(path)
                    .and_then(|mut src| io::copy(&mut src, &mut out))
                    .and_then(|_| out.sync_all());
                return match copy {
                    Ok(()) => Ok(candidate),
                    Err(e) => {
                        let _ = fs::remove_file(&candidate);
                        Err(format!(
                            "copie de sécurité impossible ({e}) vers « {} » : vérifiez la place \
                             disponible, ou relancez sans copie de sécurité. Rien n'a été modifié.",
                            candidate.display()
                        ))
                    }
                };
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(format!(
                    "copie de sécurité impossible ({e}) dans « {} » : vérifiez les droits \
                     d'écriture du dossier. Rien n'a été modifié.",
                    dir.display()
                ))
            }
        }
    }
    Err("trop de copies de sécurité à côté de l'archive : faites le ménage puis réessayez.".into())
}

fn unrepairable_message(damage: &Damage, files: usize) -> String {
    match damage.overflow {
        Some((_, erased, max)) => format!(
            "La réserve de secours ne suffit pas : {erased} blocs abîmés au même endroit pour {max} \
             reconstructibles. {files} fichier(s) non récupérable(s) : restaurez-les depuis une autre \
             copie de l'archive. Rien n'a été modifié."
        ),
        None => format!(
            "Cette archive n'a pas de réserve de secours : {files} fichier(s) non récupérable(s) ici. \
             Restaurez-les depuis une autre copie. Rien n'a été modifié."
        ),
    }
}

/// Réparation bloquante, sans état Tauri.
pub fn run_repair(req: &RepairRequest) -> Result<RepairOutcome, String> {
    let path = Path::new(&req.path);
    if !path.is_file() {
        return Err(format!(
            "archive introuvable : « {} ». Vérifiez qu'elle n'a pas été déplacée.",
            req.path
        ));
    }
    let before = inspect(path, &req.path)?;
    let mut outcome = RepairOutcome {
        status: RepairStatus::NothingToDo,
        damaged_chunks: before.damaged_chunks.clone(),
        repaired_files: Vec::new(),
        unrecoverable_files: Vec::new(),
        patched_shards: 0,
        trailer_copies_restored: 0,
        healthy_after: true,
        backup_path: None,
        message: String::new(),
    };
    if !before.damage.needs_repair() && before.damaged_chunks.is_empty() {
        outcome.message = "Archive en bon état : rien à réparer.".into();
        return Ok(outcome);
    }
    if !before.damage.repairable {
        outcome.status = RepairStatus::Unrepairable;
        outcome.healthy_after = false;
        outcome.unrecoverable_files = before.affected_files.clone();
        outcome.message = unrepairable_message(&before.damage, before.affected_files.len());
        return Ok(outcome);
    }
    if req.backup {
        outcome.backup_path = Some(backup_copy(path)?.to_string_lossy().into_owned());
    }
    let report = match repair_file(path) {
        Ok(r) => r,
        // Dégâts apparus entre l'inspection et l'écriture : même bilan qu'en amont.
        Err(Error::Unrepairable { .. } | Error::NoParity) => {
            outcome.status = RepairStatus::Unrepairable;
            outcome.healthy_after = false;
            outcome.unrecoverable_files = before.affected_files.clone();
            outcome.message = unrepairable_message(&before.damage, before.affected_files.len());
            return Ok(outcome);
        }
        Err(e) => {
            return Err(format!(
                "la réparation a échoué : {e}. L'archive d'origine n'a pas été remplacée ; \
                 vérifiez la place disponible et les droits d'écriture, puis réessayez."
            ))
        }
    };
    let still_bad: Vec<String> = match Archive::open(path) {
        Ok(a) => {
            let mut files: Vec<String> = a
                .files_using_chunks(&report.verify_after.bad_chunks)
                .into_iter()
                .map(str::to_string)
                .collect();
            files.extend(report.verify_after.bad_files.iter().cloned());
            files
        }
        Err(_) => before.affected_files.clone(),
    };
    outcome.repaired_files = before
        .affected_files
        .iter()
        .filter(|f| !still_bad.contains(f))
        .cloned()
        .collect();
    outcome.unrecoverable_files = still_bad;
    outcome.patched_shards = report.patched_shards;
    outcome.trailer_copies_restored = report.trailer_copies_restored;
    outcome.healthy_after = report.verify_after.is_ok();
    if outcome.healthy_after {
        outcome.status = RepairStatus::Repaired;
        outcome.message = format!(
            "Réparation terminée : {} fichier(s) réparé(s), archive de nouveau en bon état.",
            outcome.repaired_files.len()
        );
    } else {
        outcome.status = RepairStatus::Unrepairable;
        outcome.message = format!(
            "Réparation partielle : {} fichier(s) restent non récupérables ; restaurez-les depuis \
             une autre copie de l'archive.",
            outcome.unrecoverable_files.len()
        );
    }
    Ok(outcome)
}

impl RepairOutcome {
    /// Résultat à ranger dans la bibliothèque : la réparation contrôle tout
    /// l'archive, elle vaut « Dernier contrôle ».
    pub fn to_last_check(&self, path: &str) -> LastCheck {
        let (damaged, affected) = match self.status {
            RepairStatus::NothingToDo | RepairStatus::Repaired => (0, 0),
            RepairStatus::Unrepairable => (
                self.damaged_chunks.len() as u64,
                self.unrecoverable_files.len() as u64,
            ),
        };
        LastCheck::now(
            path,
            CheckSource::Repair,
            self.healthy_after,
            self.healthy_after,
            damaged,
            affected,
        )
    }
}

/// Répare une archive par sa réserve de secours, hors du fil de l'UI ; le
/// bilan est rangé dans la bibliothèque si l'archive y figure.
#[tauri::command]
pub async fn archive_repair(
    library: State<'_, Library>,
    history: State<'_, History>,
    request: RepairRequest,
) -> Result<RepairOutcome, String> {
    let path = request.path.clone();
    let outcome = tauri::async_runtime::spawn_blocking(move || run_repair(&request))
        .await
        .map_err(|e| format!("la réparation a été interrompue : {e}."))??;
    if let Err(e) = library.record_check(&path, outcome.to_last_check(&path)) {
        eprintln!("tholosvault : {e}");
    }
    history.note(
        HistoryKind::Repaired,
        &path,
        outcome.healthy_after,
        format!("Réparation : {}", outcome.message),
    );
    Ok(outcome)
}
