//! « Nouvelle archive » (écran 3 de la maquette) : construction avec
//! progression par étape et annulation, adaptateur mince vers
//! `vault_core::writer::pack_dir_progress`. La construction reste atomique :
//! annuler ne laisse aucun fichier partiel et ne touche pas une archive
//! existante sous le même nom.
//!
//! Types d'échange (JSON, champs en `snake_case`, comme le reste de l'app) :
//!
//! - entrée : `archive_create(request, on_event?)` avec `request` =
//!   [`CreateRequest`] (`source`, `dest`, `profile`, `reservePercent`,
//!   `replace`) et `on_event` canal facultatif (l'appel sans canal reste
//!   valable) ; `archive_create_cancel(dest)` ;
//! - événements [`CreateEvent`] (`{"event": "started" | "progress" | "step" | "finished" | "cancelled", …}`) ;
//! - résultat : [`CreatedArchive`], ou `null` si la création a été annulée.

use std::collections::HashMap;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::Serialize;
use tauri::ipc::{Channel, JavaScriptChannelId};
use tauri::{Manager, State};
use vault_core::writer::{pack_dir_progress, PackEvent, PackStep};
use vault_core::{scan_dir, ContentProfile, PackSummary};

use crate::commands::{source_dir, CreateRequest, CreatedArchive};
use crate::history::{files_phrase, human_bytes, History, HistoryKind};
use crate::library::Library;

/// Nombre maximal d'événements `progress` par création (hors dernier) :
/// borne le trafic IPC quel que soit le nombre de morceaux.
pub const MAX_PROGRESS_EVENTS: u64 = 200;

/// Étape affichée par l'assistant pendant la création.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CreateStep {
    /// Lecture, découpage et compression des fichiers.
    Reading,
    /// Écriture des tables (index, liste des fichiers).
    Tables,
    /// Calcul de la réserve de secours ; non annulable en cours de calcul.
    Reserve,
    /// Finalisation et mise en place du fichier.
    Finishing,
}

impl CreateStep {
    fn from_core(step: PackStep) -> Self {
        match step {
            PackStep::Tables => Self::Tables,
            PackStep::Parity => Self::Reserve,
            PackStep::Finishing => Self::Finishing,
        }
    }
}

/// Événement envoyé pendant la création.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum CreateEvent {
    /// Parcours terminé : contenu à archiver et étapes prévues
    /// (`reserve` absente si la réserve de secours est à 0 %).
    Started {
        files: u64,
        bytes: u64,
        steps: Vec<CreateStep>,
    },
    /// Lecture en cours (étape `reading`) : cumul des fichiers terminés et des octets lus.
    Progress {
        files_done: u64,
        files: u64,
        bytes_done: u64,
        bytes: u64,
    },
    /// Début d'une étape après la lecture.
    Step { step: CreateStep },
    /// Fin, avec le bilan de construction.
    Finished { summary: CreateSummary },
    /// Annulée à la demande : aucun fichier créé ni remplacé.
    Cancelled { bytes_done: u64 },
}

/// Bilan de construction (avant ajout à la bibliothèque).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CreateSummary {
    pub files: u64,
    pub input_bytes: u64,
    pub archive_bytes: u64,
    pub parity_bytes: u64,
    pub elapsed_ms: u64,
}

/// Créations en cours, par fichier de destination, pour l'annulation.
#[derive(Default)]
pub struct Creations {
    running: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl Creations {
    fn start(&self, dest: &str) -> Result<Arc<AtomicBool>, String> {
        let mut running = self.running.lock().map_err(|_| busy())?;
        if running.contains_key(dest) {
            return Err(format!(
                "une création vers « {dest} » est déjà en cours : attendez sa fin ou annulez-la."
            ));
        }
        let flag = Arc::new(AtomicBool::new(false));
        running.insert(dest.to_string(), flag.clone());
        Ok(flag)
    }

    fn finish(&self, dest: &str) {
        if let Ok(mut running) = self.running.lock() {
            running.remove(dest);
        }
    }

    /// Demande l'arrêt de la création vers `dest` ; faux s'il n'y en a pas.
    pub fn cancel(&self, dest: &str) -> bool {
        match self.running.lock() {
            Ok(running) => running
                .get(dest)
                .map(|f| f.store(true, Ordering::Relaxed))
                .is_some(),
            Err(_) => false,
        }
    }
}

fn busy() -> String {
    "création indisponible après une erreur interne : redémarrez l'app".to_string()
}

/// Contrôles de la demande, avant toute écriture.
fn validate(req: &CreateRequest) -> Result<(ContentProfile, PathBuf, PathBuf), String> {
    let profile: ContentProfile = req.profile.parse()?;
    let src = source_dir(&req.source)?;
    let dest = PathBuf::from(&req.dest);
    if dest.as_os_str().is_empty() {
        return Err("choisissez où enregistrer l'archive.".into());
    }
    if dest.is_dir() {
        return Err(format!(
            "« {} » est un dossier : choisissez un nom de fichier pour l'archive.",
            req.dest
        ));
    }
    if dest.exists() && !req.replace {
        return Err(format!(
            "« {} » existe déjà. Choisissez un autre nom ou confirmez le remplacement.",
            req.dest
        ));
    }
    let stats =
        scan_dir(&src).map_err(|e| format!("impossible de parcourir « {} » : {e}.", req.source))?;
    if stats.files == 0 {
        return Err(format!(
            "le dossier « {} » ne contient aucun fichier à archiver.",
            req.source
        ));
    }
    Ok((profile, src, dest))
}

/// Création bloquante, sans état Tauri : `emit` reçoit les événements,
/// `cancel` est consulté à chaque morceau lu et à chaque étape.
/// `Ok(None)` si annulée (rien n'a été créé ni remplacé).
pub fn run_create(
    req: &CreateRequest,
    cancel: &AtomicBool,
    emit: &mut dyn FnMut(CreateEvent),
) -> Result<Option<PackSummary>, String> {
    let (profile, src, dest) = validate(req)?;
    let opts = profile.pack_options(req.reserve_percent);
    let with_reserve = opts.parity.is_enabled();
    let start = Instant::now();
    let (mut files, mut bytes, mut bytes_done) = (0u64, 0u64, 0u64);
    let mut next_emit = 0u64;
    let mut step = 1u64;
    let built = pack_dir_progress(&src, &dest, &opts, |event| {
        match event {
            PackEvent::Scanned { files: f, bytes: b } => {
                (files, bytes) = (f, b);
                step = b.div_ceil(MAX_PROGRESS_EVENTS).max(1);
                let mut steps = vec![CreateStep::Reading, CreateStep::Tables];
                if with_reserve {
                    steps.push(CreateStep::Reserve);
                }
                steps.push(CreateStep::Finishing);
                emit(CreateEvent::Started {
                    files,
                    bytes,
                    steps,
                });
            }
            PackEvent::Progress {
                files_done,
                bytes_done: done,
            } => {
                bytes_done = done;
                // Un événement par tranche d'octets, plus le dernier fichier.
                if done >= next_emit || files_done == files {
                    next_emit = done.saturating_add(step);
                    emit(CreateEvent::Progress {
                        files_done,
                        files,
                        bytes_done: done,
                        bytes: bytes.max(done),
                    });
                }
            }
            PackEvent::Step(s) => emit(CreateEvent::Step {
                step: CreateStep::from_core(s),
            }),
        }
        if cancel.load(Ordering::Relaxed) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })
    .map_err(|e| {
        format!(
            "la création de l'archive a échoué : {e}. Aucun fichier existant n'a été modifié ; \
             vérifiez la place disponible et les droits d'écriture, puis réessayez."
        )
    })?;
    match built {
        Some(s) => {
            emit(CreateEvent::Finished {
                summary: CreateSummary {
                    files: s.files,
                    input_bytes: s.input_bytes,
                    archive_bytes: s.archive_bytes,
                    parity_bytes: s.parity_bytes,
                    elapsed_ms: start.elapsed().as_millis() as u64,
                },
            });
            Ok(Some(s))
        }
        None => {
            emit(CreateEvent::Cancelled { bytes_done });
            Ok(None)
        }
    }
}

/// Crée une archive puis l'ajoute à la bibliothèque. La construction tourne
/// hors du fil de l'UI ; la progression part sur `on_event` s'il est fourni.
/// Un fichier existant n'est remplacé que sur demande, et seulement une fois
/// la nouvelle archive complète (écriture atomique du cœur). Renvoie `null`
/// si la personne a annulé.
#[tauri::command]
pub async fn archive_create<R: tauri::Runtime>(
    webview: tauri::Webview<R>,
    library: State<'_, Library>,
    creations: State<'_, Creations>,
    history: State<'_, History>,
    request: CreateRequest,
    on_event: Option<JavaScriptChannelId>,
) -> Result<Option<CreatedArchive>, String> {
    let speed = crate::settings::current_speed(webview.app_handle());
    let channel: Option<Channel<CreateEvent>> = on_event.map(|id| id.channel_on(webview));
    let flag = creations.start(&request.dest)?;
    let req = request.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        // Réglage « Vitesse » : nombre de fils du calcul de la réserve de secours.
        speed.run(move || {
            // Un canal fermé (fenêtre rechargée) n'arrête pas la création.
            let mut emit = |e: CreateEvent| {
                if let Some(c) = &channel {
                    let _ = c.send(e);
                }
            };
            run_create(&req, &flag, &mut emit)
        })
    })
    .await
    .map_err(|e| format!("la création de l'archive a été interrompue : {e}."));
    creations.finish(&request.dest);
    let Some(summary) = result?? else {
        history.note(
            HistoryKind::CreateCancelled,
            &request.dest,
            true,
            "Création annulée : aucun fichier n'a été créé ni remplacé.".into(),
        );
        return Ok(None);
    };
    history.note(
        HistoryKind::Created,
        &request.dest,
        true,
        format!(
            "Archive créée : {}, {} au départ, {} sur le disque, réserve de secours comprise.",
            files_phrase(summary.files),
            human_bytes(summary.input_bytes),
            human_bytes(summary.archive_bytes)
        ),
    );
    let item = library.add(&request.dest)?;
    Ok(Some(CreatedArchive {
        files: summary.files,
        input_bytes: summary.input_bytes,
        archive_bytes: summary.archive_bytes,
        parity_bytes: summary.parity_bytes,
        item,
    }))
}

/// Demande l'arrêt de la création vers `dest` ; faux si aucune ne tourne.
#[tauri::command]
pub fn archive_create_cancel(creations: State<'_, Creations>, dest: String) -> bool {
    creations.cancel(&dest)
}
