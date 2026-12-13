//! « Contrôler l'archive » (écran 5 de la maquette) : vérification rapide ou
//! complète, adaptateur mince vers `Archive::verify_quick_with` /
//! `Archive::verify_with`. La progression et l'état des morceaux partent par
//! un canal Tauri (`tauri::ipc::Channel`) ; le contrôle est annulable.
//!
//! Types d'échange (JSON, champs en `snake_case`, comme le reste de l'app) :
//!
//! - entrée : `archive_check(path, mode, on_event)` avec `mode` = `"quick"`
//!   ou `"full"` ; `archive_check_cancel(path)` ;
//! - événements [`CheckEvent`] (`{"event": "started" | "progress" | "finished" | "cancelled", …}`) ;
//! - résultat : [`CheckReport`], ou `null` si le contrôle a été annulé.

use std::collections::HashMap;
use std::ops::ControlFlow;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::State;
use vault_core::Archive;

use crate::commands::open;
use crate::history::{History, HistoryKind};
use crate::library::{CheckSource, LastCheck, Library};

/// Morceaux tirés par la vérification rapide (même valeur que `tholos verify --quick`).
pub const QUICK_SAMPLE: usize = 64;

/// Nombre maximal d'événements `progress` par contrôle (hors dernier lot) :
/// borne le trafic IPC quel que soit le nombre de morceaux.
pub const MAX_PROGRESS_EVENTS: u64 = 200;

/// Mode de contrôle choisi par la personne.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckMode {
    /// Tables, CRC des shards de parité et échantillon de morceaux.
    Quick,
    /// Tous les morceaux décompressés et comparés à leur empreinte.
    Full,
}

/// Événement de progression envoyé pendant le contrôle.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum CheckEvent {
    /// Début : `chunk_count` dimensionne la carte des morceaux, `planned`
    /// est le nombre de morceaux qui seront contrôlés (échantillon en mode
    /// rapide ; peut augmenter si la vérification bascule en complète).
    Started {
        mode: CheckMode,
        chunk_count: u64,
        planned: u64,
    },
    /// Lot de morceaux contrôlés : `checked` liste leurs indices (ordre de
    /// contrôle), `damaged` ceux qui sont abîmés parmi eux.
    Progress {
        done: u64,
        planned: u64,
        checked: Vec<u32>,
        damaged: Vec<u32>,
    },
    /// Fin, avec le bilan complet.
    Finished { report: CheckReport },
    /// Annulé à la demande : aucun bilan, l'archive n'a pas été modifiée.
    Cancelled { done: u64 },
}

/// Bilan d'un contrôle (données de l'écran « Contrôler l'archive »).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CheckReport {
    pub mode: CheckMode,
    /// Vrai si la vérification rapide a dû tout contrôler (shard de données abîmé).
    pub escalated: bool,
    pub chunk_count: u64,
    pub chunks_checked: u64,
    /// Indices des morceaux abîmés.
    pub damaged_chunks: Vec<u32>,
    /// Fichiers atteints par un morceau abîmé ou dont la racine ne correspond pas.
    pub affected_files: Vec<String>,
    pub archive_root_ok: bool,
    /// Contenu intègre.
    pub healthy: bool,
    /// Vrai si l'archive est saine ou si tout dégât est reconstructible par la réserve de secours.
    pub repairable: bool,
    /// Archive porteuse d'une réserve de secours (parité).
    pub has_parity: bool,
    pub damaged_parity_shards: u64,
    pub damaged_trailer_copies: u8,
    pub elapsed_ms: u64,
    /// Phrase prête à afficher.
    pub message: String,
}

/// Contrôles en cours, par chemin d'archive, pour l'annulation.
#[derive(Default)]
pub struct Checks {
    running: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl Checks {
    fn start(&self, path: &str) -> Result<Arc<AtomicBool>, String> {
        let mut running = self.running.lock().map_err(|_| busy())?;
        if running.contains_key(path) {
            return Err(format!(
                "un contrôle de « {path} » est déjà en cours : attendez sa fin ou annulez-le."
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

    /// Demande l'arrêt du contrôle de `path` ; faux s'il n'y en a pas.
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
    "contrôle indisponible après une erreur interne : redémarrez l'app".to_string()
}

/// Regroupe les rappels par morceau en lots d'au plus `batch` morceaux.
struct Batcher<'a> {
    emit: &'a mut dyn FnMut(CheckEvent),
    batch: u64,
    planned: u64,
    done: u64,
    checked: Vec<u32>,
    damaged: Vec<u32>,
}

impl Batcher<'_> {
    fn push(&mut self, index: u32, ok: bool) {
        self.done += 1;
        self.planned = self.planned.max(self.done);
        self.checked.push(index);
        if !ok {
            self.damaged.push(index);
        }
        if self.checked.len() as u64 >= self.batch {
            self.flush();
        }
    }

    fn flush(&mut self) {
        if self.checked.is_empty() {
            return;
        }
        (self.emit)(CheckEvent::Progress {
            done: self.done,
            planned: self.planned,
            checked: std::mem::take(&mut self.checked),
            damaged: std::mem::take(&mut self.damaged),
        });
    }
}

/// Contrôle bloquant, sans état Tauri : `emit` reçoit les événements,
/// `cancel` est consulté après chaque morceau. `Ok(None)` si annulé.
pub fn run_check(
    path: &str,
    mode: CheckMode,
    cancel: &AtomicBool,
    emit: &mut dyn FnMut(CheckEvent),
) -> Result<Option<CheckReport>, String> {
    let archive = open(path)?;
    let start = Instant::now();
    let chunk_count = archive.chunks().len() as u64;
    let planned = match mode {
        CheckMode::Quick => archive.quick_sample_len(QUICK_SAMPLE) as u64,
        CheckMode::Full => chunk_count,
    };
    emit(CheckEvent::Started {
        mode,
        chunk_count,
        planned,
    });
    let mut batcher = Batcher {
        emit,
        batch: chunk_count.div_ceil(MAX_PROGRESS_EVENTS).max(1),
        planned,
        done: 0,
        checked: Vec::new(),
        damaged: Vec::new(),
    };
    let mut on_chunk = |i: u32, ok: bool| {
        batcher.push(i, ok);
        if cancel.load(Ordering::Relaxed) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    };
    let verified = match mode {
        CheckMode::Quick => archive.verify_quick_with(QUICK_SAMPLE, &mut on_chunk),
        CheckMode::Full => archive.verify_with(&mut on_chunk),
    };
    batcher.flush();
    let done = batcher.done;
    let Some(v) = verified else {
        (batcher.emit)(CheckEvent::Cancelled { done });
        return Ok(None);
    };
    let report = build_report(&archive, mode, &v, start.elapsed().as_millis() as u64);
    (batcher.emit)(CheckEvent::Finished {
        report: report.clone(),
    });
    Ok(Some(report))
}

fn build_report(
    archive: &Archive,
    mode: CheckMode,
    v: &vault_core::VerifyReport,
    elapsed_ms: u64,
) -> CheckReport {
    let chunk_count = archive.chunks().len() as u64;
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
    let damage = v.damage.as_ref();
    let damaged_parity_shards = damage.map_or(0, |d| d.bad_parity_shards.len() as u64);
    let damaged_trailer_copies = damage.map_or(0, |d| d.bad_trailer_copies);
    let needs_repair = damage.is_some_and(|d| d.needs_repair());
    let healthy = v.is_ok();
    let repairable = v.repairable();
    let message = if healthy && !needs_repair {
        match mode {
            CheckMode::Full => "Archive en bon état : toutes les parties ont été contrôlées.".into(),
            CheckMode::Quick => {
                "Archive en bon état (contrôle rapide). Le contrôle complet relit toutes les parties."
                    .into()
            }
        }
    } else if healthy {
        "Contenu intact, mais la réserve de secours est abîmée : lancez « Réparer » pour la reconstruire.".into()
    } else if repairable {
        format!(
            "{} partie(s) abîmée(s), {} fichier(s) touché(s). La réserve de secours suffit : lancez « Réparer ».",
            v.bad_chunks.len(),
            affected.len()
        )
    } else {
        format!(
            "{} partie(s) abîmée(s), {} fichier(s) touché(s). La réserve de secours ne suffit pas : \
             restaurez ces fichiers depuis une autre copie de l'archive.",
            v.bad_chunks.len(),
            affected.len()
        )
    };
    CheckReport {
        mode,
        escalated: mode == CheckMode::Quick
            && v.chunks_checked > archive.quick_sample_len(QUICK_SAMPLE) as u64,
        chunk_count,
        chunks_checked: v.chunks_checked,
        damaged_chunks: v.bad_chunks.clone(),
        affected_files: affected,
        archive_root_ok: v.archive_root_ok,
        healthy,
        repairable,
        has_parity: archive.has_parity(),
        damaged_parity_shards,
        damaged_trailer_copies,
        elapsed_ms,
        message,
    }
}

impl CheckReport {
    /// Résultat à ranger dans la bibliothèque (« Dernier contrôle »).
    pub fn to_last_check(&self, path: &str) -> LastCheck {
        LastCheck::now(
            path,
            match self.mode {
                CheckMode::Quick => CheckSource::QuickCheck,
                CheckMode::Full => CheckSource::FullCheck,
            },
            self.healthy,
            self.repairable,
            self.damaged_chunks.len() as u64,
            self.affected_files.len() as u64,
        )
    }
}

/// Contrôle une archive hors du fil de l'UI ; progression sur `on_event`.
/// Renvoie le bilan, ou `null` si la personne a annulé. Un bilan est rangé
/// dans la bibliothèque si l'archive y figure (un contrôle annulé, non).
#[tauri::command]
pub async fn archive_check(
    checks: State<'_, Checks>,
    library: State<'_, Library>,
    history: State<'_, History>,
    path: String,
    mode: CheckMode,
    on_event: Channel<CheckEvent>,
) -> Result<Option<CheckReport>, String> {
    if !Path::new(&path).is_file() {
        return Err(format!(
            "archive introuvable : « {path} ». Vérifiez qu'elle n'a pas été déplacée ou retirez-la de la liste."
        ));
    }
    let flag = checks.start(&path)?;
    let key = path.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        // Un canal fermé (fenêtre rechargée) n'arrête pas le contrôle : le bilan reste renvoyé.
        let mut emit = |e: CheckEvent| {
            let _ = on_event.send(e);
        };
        run_check(&path, mode, &flag, &mut emit)
    })
    .await
    .map_err(|e| format!("le contrôle a été interrompu : {e}."));
    checks.finish(&key);
    let report = result??;
    if let Some(r) = &report {
        let what = match r.mode {
            CheckMode::Quick => "Contrôle rapide",
            CheckMode::Full => "Contrôle complet",
        };
        history.note(
            HistoryKind::Checked,
            &key,
            r.healthy,
            format!("{what} : {}", r.message),
        );
        // Bilan renvoyé même si la bibliothèque ne peut être écrite : le
        // prochain contrôle réessaiera de le ranger.
        if let Err(e) = library.record_check(&key, r.to_last_check(&key)) {
            eprintln!("tholosvault : {e}");
        }
    }
    Ok(report)
}

/// Demande l'arrêt du contrôle en cours sur `path` ; faux si aucun ne tourne.
#[tauri::command]
pub fn archive_check_cancel(checks: State<'_, Checks>, path: String) -> bool {
    checks.cancel(&path)
}
