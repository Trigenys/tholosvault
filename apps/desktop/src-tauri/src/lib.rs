//! App desktop tholosvault (Tauri 2).
//!
//! L'UI n'implémente aucune logique de format : chaque commande Tauri est un
//! adaptateur mince vers `vault-core` (comme `vault-cli`), testable sans
//! fenêtre (voir `commands`). Cadrage : `docs/produit/cadrage-surfaces.md` §4.

pub mod commands;

/// Enregistre toutes les commandes ; partagé par `run` et les tests (IPC simulé).
pub fn register<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.invoke_handler(tauri::generate_handler![commands::app_info])
}

/// Contexte réel (configuration, capacités, ressources du front) ; les tests
/// IPC l'utilisent pour exercer les mêmes droits que l'app.
pub fn context<R: tauri::Runtime>() -> tauri::Context<R> {
    tauri::generate_context!()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    register(tauri::Builder::default())
        .run(context())
        .expect("échec du démarrage de l'app tholosvault (voir le journal ci-dessus)");
}
