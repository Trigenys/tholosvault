//! Aides partagées par les tests des commandes longues (contrôle, réparation) :
//! archives réelles construites par `vault_core::pack_dir`, dégâts ciblés,
//! fenêtre de test et appel par l'IPC simulé avec les vraies capacités.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{get_ipc_response, mock_builder, MockRuntime, INVOKE_KEY};
use tauri::webview::InvokeRequest;
use tauri::{Manager, WebviewWindow, WebviewWindowBuilder};
use tempfile::TempDir;
use vault_core::{pack_dir, Archive, ChunkParams, PackOptions, ParityOptions};
use vault_desktop_lib::{Library, SettingsStore, LIBRARY_FILE, SETTINGS_FILE};

#[cfg(windows)]
pub const LOCAL_ORIGIN: &str = "http://tauri.localhost";
#[cfg(not(windows))]
pub const LOCAL_ORIGIN: &str = "tauri://localhost";

/// Archive de plusieurs centaines de morceaux (plus que l'échantillon rapide).
pub fn packed(parity: bool) -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    fs::create_dir_all(src.join("photos")).unwrap();
    fs::write(src.join("photos/gros.bin"), noise()).unwrap();
    fs::write(src.join("lisez-moi.txt"), b"bonjour tholosvault\n").unwrap();
    // Morceaux de 32 Kio en moyenne : ~128 morceaux, plus que l'échantillon rapide.
    let opts = PackOptions {
        chunk: ChunkParams {
            min: 16 * 1024,
            avg: 32 * 1024,
            max: 64 * 1024,
        },
        parity: if parity {
            ParityOptions::default()
        } else {
            ParityOptions::disabled()
        },
        ..PackOptions::default()
    };
    let archive = dir.path().join("photos.vault");
    pack_dir(&src, &archive, &opts).unwrap();
    (dir, archive)
}

/// Abîme le milieu de la frame du dernier morceau ; renvoie son indice.
pub fn damage_last_chunk(path: &Path) -> u32 {
    let (idx, offset) = {
        let ar = Archive::open(path).unwrap();
        let (i, c) = ar
            .chunks()
            .iter()
            .enumerate()
            .max_by_key(|(_, c)| c.offset)
            .unwrap();
        (i as u32, c.offset + c.compressed_len as u64 / 2)
    };
    let mut b = fs::read(path).unwrap();
    b[offset as usize] ^= 0x5a;
    fs::write(path, b).unwrap();
    idx
}

pub fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

pub fn main_window(dir: &Path) -> WebviewWindow<MockRuntime> {
    let app = vault_desktop_lib::register(mock_builder())
        .build(vault_desktop_lib::context())
        .expect("app de test");
    app.manage(Library::new(dir.join(LIBRARY_FILE)));
    app.manage(SettingsStore::new(dir.join(SETTINGS_FILE)));
    WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("fenêtre de test")
}

pub fn invoke(window: &WebviewWindow<MockRuntime>, cmd: &str, args: Value) -> Result<Value, Value> {
    get_ipc_response(
        window,
        InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: LOCAL_ORIGIN.parse().unwrap(),
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )
    .map(|body| body.deserialize().expect("réponse JSON"))
}

/// Contenu attendu de `photos/gros.bin` dans l'archive de [`packed`].
pub fn noise() -> Vec<u8> {
    let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
    (0..4 * 1024 * 1024)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect()
}
