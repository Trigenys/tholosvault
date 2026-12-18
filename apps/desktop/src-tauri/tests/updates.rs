//! « Chercher les mises à jour » : chaque réponse de l'API GitHub interprétée
//! (`evaluate`), puis `updates_check` à travers l'IPC simulé contre un serveur
//! HTTP local qui joue l'API (aucun accès à Internet pendant les tests).
//! Commande sans archive : elle ne lit que la version de l'app.

mod common;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;

use common::{invoke, main_window};
use serde_json::{json, Value};
use tauri::Manager;
use vault_desktop_lib::updates::{evaluate, UpdateState, RELEASES_PAGE};
use vault_desktop_lib::UpdateSource;

const CURRENT: &str = env!("CARGO_PKG_VERSION");

fn release(tag: &str) -> Vec<u8> {
    json!({
        "tag_name": tag,
        "html_url": format!("https://github.com/Trigenys/tholosvault/releases/tag/{tag}"),
        "draft": false,
        "prerelease": false,
    })
    .to_string()
    .into_bytes()
}

#[test]
fn newer_release_is_reported_with_its_page() {
    let r = evaluate("0.1.0", 200, &release("v0.2.0")).unwrap();
    assert_eq!(r.state, UpdateState::Available);
    assert_eq!(r.current, "0.1.0");
    assert_eq!(r.latest.as_deref(), Some("0.2.0"));
    assert_eq!(
        r.release_url,
        "https://github.com/Trigenys/tholosvault/releases/tag/v0.2.0"
    );
}

#[test]
fn same_or_older_release_is_up_to_date() {
    for tag in ["v0.1.0", "v0.0.9", "v0.1.0-rc.1"] {
        let r = evaluate("0.1.0", 200, &release(tag)).unwrap();
        assert_eq!(r.state, UpdateState::UpToDate, "{tag}");
    }
}

#[test]
fn no_published_release_is_not_an_error() {
    let r = evaluate("0.1.0", 404, b"{\"message\":\"Not Found\"}").unwrap();
    assert_eq!(r.state, UpdateState::NoRelease);
    assert_eq!(r.latest, None);
    assert_eq!(r.release_url, RELEASES_PAGE);
}

#[test]
fn failures_are_actionable_sentences() {
    let limited = evaluate("0.1.0", 403, b"{}").unwrap_err();
    assert!(limited.contains("réessayez dans une heure"), "{limited}");
    assert!(limited.contains(RELEASES_PAGE));
    let server = evaluate("0.1.0", 502, b"").unwrap_err();
    assert!(
        server.contains("502") && server.contains(RELEASES_PAGE),
        "{server}"
    );
    let garbled = evaluate("0.1.0", 200, b"<html>").unwrap_err();
    assert!(garbled.contains("illisible"), "{garbled}");
    let odd_tag = evaluate("0.1.0", 200, &release("nightly")).unwrap_err();
    assert!(odd_tag.contains("« nightly » non reconnue"), "{odd_tag}");
}

#[test]
fn foreign_release_link_falls_back_to_the_releases_page() {
    let body =
        json!({ "tag_name": "v9.0.0", "html_url": "https://exemple.invalid/piege" }).to_string();
    let r = evaluate("0.1.0", 200, body.as_bytes()).unwrap();
    assert_eq!(r.state, UpdateState::Available);
    assert_eq!(r.release_url, RELEASES_PAGE);
}

/// Serveur HTTP local d'une seule réponse ; renvoie son adresse et la requête reçue.
fn serve_once(status: &str, body: Vec<u8>) -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "http://{}/repos/Trigenys/tholosvault/releases/latest",
        listener.local_addr().unwrap()
    );
    let (tx, rx) = mpsc::channel();
    let status = status.to_string();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 4096];
        let n = stream.read(&mut buf).unwrap();
        tx.send(String::from_utf8_lossy(&buf[..n]).into_owned())
            .unwrap();
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all(head.as_bytes()).unwrap();
        stream.write_all(&body).unwrap();
    });
    (url, rx)
}

fn check_through_ipc(url: &str) -> Result<Value, Value> {
    let dir = tempfile::tempdir().unwrap();
    let window = main_window(dir.path());
    window.app_handle().manage(UpdateSource::new(url));
    invoke(&window, "updates_check", json!({}))
}

#[test]
fn updates_check_reads_the_latest_release_anonymously() {
    let (url, request) = serve_once("200 OK", release("v99.0.0"));
    let r = check_through_ipc(&url).unwrap();
    assert_eq!(r["state"], "available");
    assert_eq!(r["current"], CURRENT);
    assert_eq!(r["latest"], "99.0.0");

    // Une seule requête GET, sans cookie ni jeton ; l'agent ne dit que l'app et sa version.
    let req = request.recv().unwrap().to_ascii_lowercase();
    assert!(
        req.starts_with("get /repos/trigenys/tholosvault/releases/latest "),
        "{req}"
    );
    assert!(
        req.contains(&format!("user-agent: tholosvault-desktop/{CURRENT}")),
        "{req}"
    );
    assert!(
        !req.contains("authorization") && !req.contains("cookie"),
        "{req}"
    );
}

#[test]
fn updates_check_before_the_first_release() {
    let (url, _request) = serve_once("404 Not Found", b"{\"message\":\"Not Found\"}".to_vec());
    let r = check_through_ipc(&url).unwrap();
    assert_eq!(r["state"], "no_release");
    assert_eq!(r["latest"], Value::Null);
}

#[test]
fn updates_check_offline_says_what_to_do() {
    // Port fermé : connexion refusée immédiatement.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let err = check_through_ipc(&format!("http://127.0.0.1:{port}/latest")).unwrap_err();
    let msg = err.as_str().unwrap();
    assert!(msg.contains("vérifiez la connexion"), "{msg}");
    assert!(msg.contains(RELEASES_PAGE), "{msg}");
}

/// Contre l'API réelle de GitHub (réseau requis) : `cargo test -p vault-desktop
/// --test updates -- --ignored`. Avant la première release : `no_release`.
#[test]
#[ignore = "réseau : interroge l'API publique de GitHub"]
fn updates_check_against_github() {
    let r = tauri::async_runtime::block_on(vault_desktop_lib::updates::check_at(
        vault_desktop_lib::updates::LATEST_RELEASE_API,
        CURRENT,
    ))
    .expect("API GitHub joignable");
    assert_eq!(r.current, CURRENT);
    eprintln!("{r:?}");
}
