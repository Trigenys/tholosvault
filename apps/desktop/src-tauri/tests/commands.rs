//! Commandes Tauri appelées directement et à travers l'IPC simulé de Tauri,
//! avec le vrai contexte de l'app (configuration et capacités).

use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{get_ipc_response, mock_builder, MockRuntime, INVOKE_KEY};
use tauri::webview::InvokeRequest;
use tauri::{WebviewWindow, WebviewWindowBuilder};
use vault_desktop_lib::commands;

/// Origine locale du front embarqué.
#[cfg(windows)]
const LOCAL_ORIGIN: &str = "http://tauri.localhost";
#[cfg(not(windows))]
const LOCAL_ORIGIN: &str = "tauri://localhost";

fn main_window() -> WebviewWindow<MockRuntime> {
    let app = vault_desktop_lib::register(mock_builder())
        .build(vault_desktop_lib::context())
        .expect("app de test");
    WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("fenêtre de test")
}

fn invoke(
    window: &WebviewWindow<MockRuntime>,
    cmd: &str,
    origin: &str,
) -> Result<serde_json::Value, serde_json::Value> {
    get_ipc_response(
        window,
        InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: origin.parse().unwrap(),
            body: InvokeBody::default(),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )
    .map(|body| body.deserialize().expect("réponse JSON"))
}

#[test]
fn app_info_reports_versions_of_the_linked_core() {
    let info = commands::app_info();
    assert_eq!(info.app_version, env!("CARGO_PKG_VERSION"));
    assert_eq!(info.format_version, vault_core::format::FORMAT_VERSION);
    assert!(info.min_format_version <= info.format_version);
}

#[test]
fn app_info_is_registered_and_answers_over_ipc() {
    let window = main_window();
    let value = invoke(&window, "app_info", LOCAL_ORIGIN).expect("app_info");
    assert_eq!(value["format_version"], vault_core::format::FORMAT_VERSION);
    assert_eq!(value["app_version"], env!("CARGO_PKG_VERSION"));
}

#[test]
fn remote_origin_cannot_reach_commands() {
    let window = main_window();
    let err = invoke(&window, "app_info", "https://exemple.invalid").unwrap_err();
    assert!(err.to_string().contains("not allowed"), "{err}");
}
