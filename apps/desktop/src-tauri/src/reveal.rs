//! « Afficher dans l'Explorateur » (écran 7 de la maquette, archives ouvertes) :
//! ouvre l'emplacement du lecteur d'une archive dans le gestionnaire de
//! fichiers du système, par `tauri-plugin-opener`.
//!
//! Type d'échange (JSON) :
//!
//! - `mount_reveal(path)` → emplacement ouvert (`String` : dossier, ou `T:\`
//!   sous Windows).
//!
//! Seul l'emplacement d'une archive ouverte par l'app peut être affiché :
//! l'interface ne transmet qu'un chemin d'archive, jamais un chemin à ouvrir.
//! Les commandes JavaScript du greffon ne sont pas autorisées (aucune
//! permission `opener:*` dans les capacités).

use tauri::Manager;
use tauri_plugin_opener::OpenerExt;

use crate::mount::Mounts;

/// Emplacement du lecteur de l'archive `path`, s'il est ouvert par l'app.
pub fn drive_location(mounts: &Mounts, path: &str) -> Result<String, String> {
    mounts
        .list()
        .into_iter()
        .find(|m| m.path == path)
        .map(|m| explorer_target(&m.mountpoint))
        .ok_or_else(|| {
            format!(
                "« {path} » n'est pas ouverte comme un lecteur : ouvrez-la d'abord \
                 (« Ouvrir comme lecteur »), puis réessayez."
            )
        })
}

/// Chemin à donner au gestionnaire de fichiers : une lettre seule (`T:`)
/// désigne le dossier courant de ce lecteur sous Windows, sa racine est `T:\`.
pub fn explorer_target(mountpoint: &str) -> String {
    let b = mountpoint.as_bytes();
    if b.len() == 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
        format!("{mountpoint}\\")
    } else {
        mountpoint.to_string()
    }
}

/// Ouvre le lecteur d'une archive ouverte dans le gestionnaire de fichiers.
#[tauri::command]
pub fn mount_reveal<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    path: String,
) -> Result<String, String> {
    let target = drive_location(&app.state::<Mounts>(), &path)?;
    // L'erreur du lanceur (commande système, code de sortie) n'est pas
    // montrée : elle ne dit rien d'utile à la personne (maquette, vocabulaire).
    app.opener()
        .open_path(target.clone(), None::<&str>)
        .map_err(|_| {
            format!("aucun gestionnaire de fichiers n'a répondu : ouvrez « {target} » à la main.")
        })?;
    Ok(target)
}
