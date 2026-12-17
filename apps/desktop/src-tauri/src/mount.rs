//! « Ouvrir comme un lecteur » (écran 7 de la maquette) : montage en lecture
//! seule, adaptateur mince vers `vault_mount` (comme `tholos mount`).
//!
//! Types d'échange (JSON, champs en `snake_case`) :
//!
//! - `archive_mount(request)` avec [`MountRequest`]
//!   (`{"path": "…", "mountpoint": null}`) → [`MountInfo`] ;
//! - `archive_unmount(path)` → [`UnmountOutcome`] ;
//! - `mounts_list()` → liste de [`MountInfo`] (archives ouvertes).
//!
//! Les montages vivent dans l'état [`Mounts`] de l'app : la sortie de l'app
//! les ferme tous ([`Mounts::unmount_all`] sur `RunEvent::Exit`). Lecture seule toujours : le format
//! n'a pas d'écriture en place (hors périmètre, ADR requis).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::Manager;
use vault_mount::{MountError, MountHandle, MountOptions, VaultFs};

/// Sous-dossier des points de montage créés par l'app (hors Windows).
pub const MOUNT_DIR: &str = "lecteurs";

/// Demande d'ouverture comme un lecteur.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MountRequest {
    /// Archive à ouvrir.
    pub path: String,
    /// Dossier vide (ou lettre `X:` sous Windows) ; `None` : choisi par l'app
    /// (première lettre libre à partir de `T:` sous Windows, dossier
    /// `lecteurs/<nom>` dans le cache de l'app ailleurs).
    #[serde(default)]
    pub mountpoint: Option<String>,
}

/// Archive ouverte comme un lecteur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MountInfo {
    /// Archive (chemin tel que demandé).
    pub path: String,
    /// Emplacement du lecteur (dossier, ou lettre sous Windows).
    pub mountpoint: String,
    /// Toujours vrai : aucune écriture dans l'archive.
    pub read_only: bool,
    /// Pilote utilisé (`FUSE`, `WinFsp`).
    pub backend: String,
    /// Fichiers (dossiers exclus) de l'archive.
    pub files: u64,
    /// Octets visibles dans le lecteur (taille logique).
    pub bytes: u64,
    /// Ouverture, en secondes depuis l'époque Unix.
    pub mounted_at: u64,
}

/// Bilan d'une fermeture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UnmountOutcome {
    pub path: String,
    pub mountpoint: String,
    /// Dossier de montage créé par l'app et retiré après fermeture.
    pub removed_mountpoint: bool,
    pub message: String,
}

struct Active {
    info: MountInfo,
    session: Session,
    /// Dossier créé par l'app : retiré après la fermeture.
    created_dir: Option<PathBuf>,
}

enum Session {
    /// Session servie par l'app.
    Live(MountHandle),
    /// Démontage refusé par le noyau (fichiers ouverts) : le pilote a lâché la
    /// session, qui sert encore jusqu'au démontage du point de montage. Une
    /// nouvelle tentative passe par `fusermount3 -u` (Linux seulement : sous
    /// Windows, le démontage WinFsp n'échoue pas).
    Detached,
}

impl Session {
    fn is_alive(&self, mountpoint: &str) -> bool {
        match self {
            Session::Live(h) => h.is_alive(),
            Session::Detached => is_mounted(Path::new(mountpoint)),
        }
    }
}

/// Le point de montage est-il encore monté ? Linux : `/proc/self/mountinfo`
/// (champ 5, espaces encodés `\040`) ; ailleurs : dossier non vide.
fn is_mounted(mountpoint: &Path) -> bool {
    #[cfg(target_os = "linux")]
    {
        let Ok(info) = fs::read_to_string("/proc/self/mountinfo") else {
            return !is_empty_dir(mountpoint);
        };
        let target = fs::canonicalize(mountpoint).unwrap_or_else(|_| mountpoint.to_path_buf());
        info.lines()
            .filter_map(|l| l.split(' ').nth(4))
            .any(|m| Path::new(&m.replace("\\040", " ")) == target)
    }
    #[cfg(not(target_os = "linux"))]
    {
        !is_empty_dir(mountpoint)
    }
}

fn is_empty_dir(p: &Path) -> bool {
    fs::read_dir(p).is_ok_and(|mut d| d.next().is_none())
}

/// Archives ouvertes comme lecteurs, par chemin d'archive.
#[derive(Default)]
pub struct Mounts {
    active: Mutex<BTreeMap<String, Active>>,
}

impl Mounts {
    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Active>> {
        // Un panic ailleurs ne doit pas rendre les lecteurs impossibles à fermer.
        self.active.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Lecteurs ouverts ; ceux dont la session s'est arrêtée (démontage
    /// extérieur, `fusermount3 -u`) sont oubliés.
    pub fn list(&self) -> Vec<MountInfo> {
        let mut map = self.lock();
        let dead: Vec<String> = map
            .iter()
            .filter(|(_, a)| !a.session.is_alive(&a.info.mountpoint))
            .map(|(k, _)| k.clone())
            .collect();
        for k in dead {
            if let Some(a) = map.remove(&k) {
                if let Session::Live(h) = a.session {
                    let _ = h.unmount();
                }
                if let Some(dir) = a.created_dir {
                    let _ = fs::remove_dir(dir);
                }
            }
        }
        map.values().map(|a| a.info.clone()).collect()
    }

    /// Ouvre `req.path` comme un lecteur. `default_root` : dossier parent des
    /// points de montage choisis par l'app (hors Windows).
    pub fn mount(&self, req: &MountRequest, default_root: &Path) -> Result<MountInfo, String> {
        let archive = Path::new(&req.path);
        if !archive.is_file() {
            return Err(format!(
                "archive introuvable : « {} ». Vérifiez qu'elle n'a pas été déplacée.",
                req.path
            ));
        }
        if let Some(a) = self.lock().get(&req.path) {
            return Err(format!(
                "« {} » est déjà ouverte comme lecteur dans « {} ».",
                req.path, a.info.mountpoint
            ));
        }
        let vfs = VaultFs::open(archive).map_err(|e| {
            format!(
                "« {} » n'est pas lisible comme archive tholosvault ({e}) : contrôlez-la, puis \
                 réparez-la si besoin.",
                req.path
            )
        })?;
        let backend = vault_mount::probe().map_err(|e| driver_message(&e))?;
        let (mountpoint, created_dir) = match &req.mountpoint {
            Some(m) => (PathBuf::from(m), None),
            None => default_mountpoint(archive, default_root)?,
        };
        if created_dir.is_none() {
            check_mountpoint(&mountpoint)?;
        }
        let stats = vfs.statfs();
        // `statfs` compte aussi les dossiers : on expose les seuls fichiers.
        let file_count = vfs.archive().files().len() as u64;
        let handle = match vault_mount::mount(vfs, &mountpoint, &MountOptions::default()) {
            Ok(h) => h,
            Err(e) => {
                if let Some(dir) = &created_dir {
                    let _ = fs::remove_dir(dir);
                }
                return Err(format!(
                    "impossible d'ouvrir l'archive comme un lecteur dans « {} » : {e}. Vérifiez \
                     que l'emplacement est un dossier vide (ou une lettre libre sous Windows).",
                    mountpoint.display()
                ));
            }
        };
        let info = MountInfo {
            path: req.path.clone(),
            mountpoint: mountpoint.to_string_lossy().into_owned(),
            read_only: true,
            backend: backend.to_string(),
            files: file_count,
            bytes: stats.bytes,
            mounted_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        };
        let mut map = self.lock();
        if map.contains_key(&req.path) {
            // Ouverture concurrente de la même archive : la seconde est refermée.
            drop(map);
            let _ = handle.unmount();
            if let Some(dir) = &created_dir {
                let _ = fs::remove_dir(dir);
            }
            return Err(format!(
                "« {} » vient d'être ouverte comme lecteur.",
                req.path
            ));
        }
        map.insert(
            req.path.clone(),
            Active {
                info: info.clone(),
                session: Session::Live(handle),
                created_dir,
            },
        );
        Ok(info)
    }

    /// Ferme le lecteur de l'archive `path`. En cas d'échec (fichiers encore
    /// ouverts), le lecteur reste ouvert et suivi : on peut réessayer.
    pub fn unmount(&self, path: &str) -> Result<UnmountOutcome, String> {
        let mut map = self.lock();
        let active = map.get_mut(path).ok_or_else(|| {
            format!("« {path} » n'est pas ouverte comme lecteur : rien à fermer.")
        })?;
        let mountpoint = active.info.mountpoint.clone();
        let result = match std::mem::replace(&mut active.session, Session::Detached) {
            Session::Live(h) => h.unmount().map_err(|e| e.to_string()),
            Session::Detached => external_unmount(Path::new(&mountpoint)),
        };
        if let Err(e) = result {
            // La session reste `Detached` et listée : nouvelle tentative possible.
            return Err(format!(
                "Impossible de fermer le lecteur « {mountpoint} » ({e}). Fermez les fenêtres et \
                 programmes qui utilisent des fichiers de ce lecteur (explorateur, éditeur, \
                 terminal placé dedans), puis réessayez."
            ));
        }
        let active = map.remove(path).expect("entrée présente sous le verrou");
        drop(map);
        let removed = active
            .created_dir
            .as_deref()
            .is_some_and(|d| fs::remove_dir(d).is_ok());
        Ok(UnmountOutcome {
            path: active.info.path,
            message: format!("Lecteur « {mountpoint} » fermé."),
            mountpoint,
            removed_mountpoint: removed,
        })
    }

    /// Ferme tous les lecteurs (sortie de l'app) ; renvoie les erreurs, sans
    /// s'arrêter à la première. Sans cela, un montage FUSE resterait en place
    /// après la fin du processus (« Transport endpoint is not connected »).
    pub fn unmount_all(&self) -> Vec<String> {
        let paths: Vec<String> = self.lock().keys().cloned().collect();
        paths.iter().filter_map(|p| self.unmount(p).err()).collect()
    }
}

/// Nouvelle tentative de démontage d'une session lâchée par le pilote.
#[cfg(target_os = "linux")]
fn external_unmount(mountpoint: &Path) -> Result<(), String> {
    let tool = std::env::var_os("FUSERMOUNT_PATH").unwrap_or_else(|| "fusermount3".into());
    let out = std::process::Command::new(&tool)
        .arg("-u")
        .arg(mountpoint)
        .output()
        .map_err(|e| format!("{} : {e}", tool.to_string_lossy()))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

#[cfg(not(target_os = "linux"))]
fn external_unmount(_mountpoint: &Path) -> Result<(), String> {
    Err("session déjà relâchée par le pilote ; elle s'arrête à la fermeture de l'app".into())
}

fn driver_message(e: &MountError) -> String {
    match e {
        MountError::DriverUnavailable { .. } => format!(
            "le composant d'ouverture n'est pas installé ({e}). Installez-le (Réglages et aide), \
             ou utilisez « Extraire… »."
        ),
        _ => format!(
            "l'ouverture comme un lecteur n'est pas disponible sur ce système ({e}) : utilisez \
             « Extraire… »."
        ),
    }
}

/// Un dossier fourni doit exister et être vide (une lettre `X:` passe telle quelle).
fn check_mountpoint(m: &Path) -> Result<(), String> {
    if is_drive_letter(m) {
        return Ok(());
    }
    let mut entries = fs::read_dir(m).map_err(|e| {
        format!(
            "emplacement du lecteur inaccessible : « {} » ({e}). Choisissez un dossier vide \
             existant.",
            m.display()
        )
    })?;
    if entries.next().is_some() {
        return Err(format!(
            "le dossier « {} » n'est pas vide : choisissez un dossier vide pour le lecteur.",
            m.display()
        ));
    }
    Ok(())
}

fn is_drive_letter(m: &Path) -> bool {
    let s = m.to_string_lossy();
    let s = s.trim_end_matches(['\\', '/']);
    s.len() == 2 && s.ends_with(':') && s.as_bytes()[0].is_ascii_alphabetic()
}

/// Emplacement choisi par l'app ; le second élément est le dossier créé.
fn default_mountpoint(
    archive: &Path,
    default_root: &Path,
) -> Result<(PathBuf, Option<PathBuf>), String> {
    if cfg!(windows) {
        // T comme tholos, puis la fin de l'alphabet, puis le reste.
        let order = "TUVWXYZDEFGHIJKLMNOPQRS";
        return order
            .chars()
            .map(|c| format!("{c}:"))
            .find(|l| !Path::new(&format!("{l}\\")).exists())
            .map(|l| (PathBuf::from(l), None))
            .ok_or_else(|| {
                "aucune lettre de lecteur libre : fermez un lecteur ou choisissez un dossier vide."
                    .to_string()
            });
    }
    let stem = archive
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "archive".into());
    fs::create_dir_all(default_root).map_err(|e| {
        format!(
            "impossible de créer « {} » ({e}) : choisissez un dossier vide pour le lecteur.",
            default_root.display()
        )
    })?;
    for n in 1..1000u32 {
        let name = if n == 1 {
            stem.clone()
        } else {
            format!("{stem}-{n}")
        };
        let dir = default_root.join(name);
        match fs::create_dir(&dir) {
            Ok(()) => return Ok((dir.clone(), Some(dir))),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                // Dossier vide laissé par une session précédente : réutilisable.
                if is_empty_dir(&dir) {
                    return Ok((dir, None));
                }
            }
            Err(e) => {
                return Err(format!(
                "impossible de créer « {} » ({e}) : choisissez un dossier vide pour le lecteur.",
                dir.display()
            ))
            }
        }
    }
    Err("trop de lecteurs ouverts pour cette archive : fermez-en un puis réessayez.".into())
}

/// Lettre de lecteur proposée par les réglages, si elle n'est pas prise
/// (`taken`). `None` : réglage « La première libre », lettre prise ou
/// réglages illisibles (l'ordre automatique s'applique alors).
pub fn preferred_letter<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    taken: impl Fn(&str) -> bool,
) -> Option<String> {
    let settings = app
        .try_state::<crate::settings::SettingsStore>()?
        .get()
        .ok()?;
    pick_letter(settings.preferred_drive_letter.as_deref(), taken)
}

/// Partie pure de [`preferred_letter`] : lettre normalisée (`E:`) si elle est valide et libre.
pub fn pick_letter(preferred: Option<&str>, taken: impl Fn(&str) -> bool) -> Option<String> {
    crate::settings::normalize_letter(preferred?).filter(|l| !taken(l))
}

/// Dossier parent des lecteurs : réglage « emplacement des lecteurs », sinon
/// `lecteurs/` dans le cache de l'app. Des réglages illisibles bloquent
/// l'ouverture avec leur message (plutôt qu'un emplacement inattendu).
fn default_root<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<PathBuf, String> {
    let cache = app
        .path()
        .app_cache_dir()
        .map(|d| d.join(MOUNT_DIR))
        .map_err(|e| format!("dossier de l'app introuvable ({e}) : indiquez un dossier vide."))?;
    match app.try_state::<crate::settings::SettingsStore>() {
        Some(store) => Ok(store.get()?.mount_root(&cache)),
        None => Ok(cache),
    }
}

/// Ouvre une archive comme un lecteur, en lecture seule.
#[tauri::command]
pub async fn archive_mount<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    request: MountRequest,
) -> Result<MountInfo, String> {
    let root = default_root(&app)?;
    let mut request = request;
    if cfg!(windows) && request.mountpoint.is_none() {
        // « Lettre proposée » (Réglages) : essayée en premier si elle est libre,
        // sinon l'ordre automatique s'applique.
        request.mountpoint = preferred_letter(&app, |l| Path::new(&format!("{l}\\")).exists());
    }
    let handle = app.clone();
    let info = tauri::async_runtime::spawn_blocking(move || {
        handle.state::<Mounts>().mount(&request, &root)
    })
    .await
    .map_err(|e| format!("l'ouverture a été interrompue : {e}."))??;
    if let Some(history) = app.try_state::<crate::history::History>() {
        history.note(
            crate::history::HistoryKind::Opened,
            &info.path,
            true,
            format!(
                "Ouverte comme un lecteur, en lecture seule ({}).",
                crate::history::files_phrase(info.files)
            ),
        );
    }
    Ok(info)
}

/// Ferme le lecteur d'une archive.
#[tauri::command]
pub async fn archive_unmount<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    path: String,
) -> Result<UnmountOutcome, String> {
    let handle = app.clone();
    let outcome =
        tauri::async_runtime::spawn_blocking(move || handle.state::<Mounts>().unmount(&path))
            .await
            .map_err(|e| format!("la fermeture a été interrompue : {e}."))??;
    if let Some(history) = app.try_state::<crate::history::History>() {
        history.note(
            crate::history::HistoryKind::Closed,
            &outcome.path,
            true,
            "Lecteur fermé.".into(),
        );
    }
    Ok(outcome)
}

/// Archives ouvertes comme lecteurs.
#[tauri::command]
pub fn mounts_list(mounts: tauri::State<'_, Mounts>) -> Vec<MountInfo> {
    mounts.list()
}
