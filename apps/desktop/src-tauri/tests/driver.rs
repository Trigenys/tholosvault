//! Détection du composant d'ouverture : chaque branche de `status_from`, puis
//! `mount_driver_status` à travers l'IPC simulé, comparée à `vault_mount::probe`
//! sur le poste de test (pilote présent ou non).

mod common;

use common::{invoke, main_window};
use serde_json::{json, Value};
use vault_desktop_lib::driver::{detect, status_from, DriverState, WINFSP_URL};
use vault_mount::{Backend, MountError};

fn unavailable(backend: Backend) -> MountError {
    MountError::DriverUnavailable {
        backend,
        detail: "absent pour le test".into(),
        hint: "conseil du cœur",
    }
}

#[test]
fn ready_driver_needs_no_install() {
    let s = status_from("linux", Ok(Backend::Fuse));
    assert_eq!(s.state, DriverState::Ready);
    assert_eq!(s.driver.as_deref(), Some("fuse3"));
    assert!(s.install_hint.is_none() && s.install_url.is_none() && s.detail.is_none());

    let w = status_from("windows", Ok(Backend::WinFsp));
    assert_eq!(w.state, DriverState::Ready);
    assert_eq!(w.driver.as_deref(), Some("WinFsp"));
}

#[test]
fn missing_winfsp_points_to_the_official_installer() {
    let s = status_from("windows", Err(unavailable(Backend::WinFsp)));
    assert_eq!(s.state, DriverState::Missing);
    assert_eq!(s.driver.as_deref(), Some("WinFsp"));
    assert_eq!(s.install_url.as_deref(), Some(WINFSP_URL));
    assert!(s.install_hint.unwrap().contains("winfsp.dev"));
    assert!(s.detail.unwrap().contains("absent pour le test"));
    assert!(s.message.contains("restent utilisables"));
}

#[test]
fn missing_fuse_gives_package_commands() {
    let s = status_from("linux", Err(unavailable(Backend::Fuse)));
    assert_eq!(s.state, DriverState::Missing);
    assert_eq!(s.driver.as_deref(), Some("fuse3"));
    assert!(s.install_url.is_none());
    assert!(s.install_hint.unwrap().contains("apt install fuse3"));
}

#[test]
fn macos_is_reported_unsupported_with_a_fallback() {
    let s = status_from(
        "macos",
        Err(MountError::NotCompiled {
            hint: "aucun adaptateur",
        }),
    );
    assert_eq!(s.state, DriverState::Unsupported);
    assert_eq!(s.driver.as_deref(), Some("macFUSE"));
    assert!(s.message.contains("macOS") && s.message.contains("Extraire"));
    assert!(s.install_hint.is_none());
}

#[test]
fn status_is_serialized_in_snake_case() {
    let v =
        serde_json::to_value(status_from("windows", Err(unavailable(Backend::WinFsp)))).unwrap();
    assert_eq!(v["state"], "missing");
    assert_eq!(v["install_url"], WINFSP_URL);
    for key in ["os", "driver", "message", "install_hint", "detail"] {
        assert!(v.get(key).is_some(), "champ {key} absent : {v}");
    }
}

#[test]
fn command_through_ipc_matches_the_local_probe() {
    let dir = tempfile::tempdir().unwrap();
    let window = main_window(dir.path());
    let v: Value = invoke(&window, "mount_driver_status", json!({})).expect("détection");
    assert_eq!(v, serde_json::to_value(detect()).unwrap());
    assert_eq!(v["os"], std::env::consts::OS);
    let expected = match vault_mount::probe() {
        Ok(_) => "ready",
        Err(MountError::DriverUnavailable { .. }) => "missing",
        Err(_) => "unsupported",
    };
    assert_eq!(v["state"], expected, "{v}");
}
