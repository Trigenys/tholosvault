// Pas de console supplémentaire sous Windows en release (repris de create-tauri-app).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    vault_desktop_lib::run()
}
