//! App desktop tholosvault (Tauri 2).
//!
//! L'UI n'implémente aucune logique de format : chaque commande Tauri est un
//! adaptateur mince vers `vault-core` (comme `vault-cli`), testable sans
//! fenêtre (voir `commands`). Cadrage : `docs/produit/cadrage-surfaces.md` §4.

pub mod check;
pub mod commands;
pub mod create;
pub mod diagnostics;
pub mod driver;
pub mod first_run;
pub mod history;
pub mod library;
pub mod mount;
pub mod repair;
pub mod reveal;
pub mod settings;
mod store;
pub mod updates;

use tauri::Manager;

pub use check::Checks;
pub use create::Creations;
pub use history::History;
pub use library::Library;
pub use mount::Mounts;
pub use settings::SettingsStore;
pub use updates::UpdateSource;

/// Nom du fichier de la bibliothèque dans le dossier de données de l'app.
pub const LIBRARY_FILE: &str = "library.json";

/// Nom du fichier de l'historique dans le dossier de données de l'app.
pub const HISTORY_FILE: &str = "history.json";

/// Nom du fichier des réglages dans le dossier de données de l'app.
pub const SETTINGS_FILE: &str = "settings.json";

/// Enregistre plugins et commandes ; partagé par `run` et les tests (IPC simulé).
/// Les états `Library` et `SettingsStore` sont fournis par l'appelant ; `Checks` (contrôles en cours),
/// `Creations` (créations en cours), `History` (historique, relié à son fichier par `run`) et
/// `Mounts` (lecteurs ouverts, démontés au mieux à la fermeture de l'app) sont créés ici.
pub fn register<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        .plugin(tauri_plugin_dialog::init())
        // Greffon utilisé côté Rust seulement (`reveal`) : liens JS non interceptés.
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .manage(Checks::default())
        .manage(Creations::default())
        .manage(History::default())
        .manage(Mounts::default())
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::archive_overview,
            commands::list_entries,
            commands::library_list,
            commands::library_add,
            commands::library_remove,
            commands::folder_stats,
            create::archive_create,
            create::archive_create_cancel,
            check::archive_check,
            check::archive_check_cancel,
            repair::archive_repair,
            driver::mount_driver_status,
            driver::driver_open_install_page,
            first_run::first_run_status,
            first_run::first_run_complete,
            mount::archive_mount,
            mount::archive_unmount,
            mount::mounts_list,
            reveal::mount_reveal,
            settings::settings_get,
            settings::settings_update,
            settings::settings_reset,
            diagnostics::diagnostics_report,
            diagnostics::diagnostics_export,
            history::history_list,
            history::history_clear,
            updates::updates_check,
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
            app.manage(SettingsStore::new(dir.join(SETTINGS_FILE)));
            // Dernière release publiée (GitHub) ; les tests fournissent un serveur local.
            app.manage(UpdateSource::default());
            if let Err(e) = app.state::<History>().attach(dir.join(HISTORY_FILE)) {
                eprintln!("tholosvault : {e}");
            }
            Ok(())
        })
        .build(context())
        .expect("échec du démarrage de l'app tholosvault (voir le journal ci-dessus)")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                for e in app.state::<Mounts>().unmount_all() {
                    eprintln!("tholosvault : {e}");
                }
            }
        });
}
