//! App desktop tholosvault (Tauri 2).
//!
//! L'UI n'implémente aucune logique de format : chaque commande Tauri est un
//! adaptateur mince vers `vault-core` (comme `vault-cli`), testable sans
//! fenêtre (voir `commands`). Cadrage : `docs/produit/cadrage-surfaces.md` §4.

pub mod check;
pub mod commands;
pub mod driver;
pub mod library;
pub mod repair;

use tauri::Manager;

pub use check::Checks;
pub use library::Library;

/// Nom du fichier de la bibliothèque dans le dossier de données de l'app.
pub const LIBRARY_FILE: &str = "library.json";

/// Enregistre plugins et commandes ; partagé par `run` et les tests (IPC simulé).
/// L'état `Library` est fourni par l'appelant ; `Checks` (contrôles en cours) est créé ici.
pub fn register<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        .plugin(tauri_plugin_dialog::init())
        .manage(Checks::default())
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::archive_overview,
            commands::list_entries,
            commands::library_list,
            commands::library_add,
            commands::library_remove,
            commands::folder_stats,
            commands::archive_create,
            check::archive_check,
            check::archive_check_cancel,
            repair::archive_repair,
            driver::mount_driver_status,
        ])
}

/// Contexte réel (configuration, capacités, ressources du front) ; les tests
/// IPC l'utilisent pour exercer les mêmes droits que l'app.
pub fn context<R: tauri::Runtime>() -> tauri::Context<R> {
    tauri::generate_context!()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    register(tauri::Builder::default())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            app.manage(Library::new(dir.join(LIBRARY_FILE)));
            Ok(())
        })
        .run(context())
        .expect("échec du démarrage de l'app tholosvault (voir le journal ci-dessus)");
}
