//! Commandes Tauri : fonctions ordinaires appelables depuis les tests, sans IPC.

use serde::Serialize;

/// Versions affichées par l'app (pied de page, Paramètres, diagnostics).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppInfo {
    /// Version de l'app desktop.
    pub app_version: String,
    /// Version de format écrite par ce cœur.
    pub format_version: u16,
    /// Plus ancienne version de format lisible.
    pub min_format_version: u16,
}

/// Versions de l'app, du cœur et du format.
#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        format_version: vault_core::format::FORMAT_VERSION,
        min_format_version: vault_core::format::MIN_FORMAT_VERSION,
    }
}
