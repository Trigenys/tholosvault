//! Commandes Tauri appelées directement et à travers l'IPC simulé de Tauri,
//! avec le vrai contexte de l'app (configuration et capacités), sur des
//! archives réelles construites par `vault_core::pack_dir`.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{get_ipc_response, mock_builder, MockRuntime, INVOKE_KEY};
use tauri::webview::InvokeRequest;
use tauri::{Manager, WebviewWindow, WebviewWindowBuilder};
use tempfile::TempDir;
use vault_core::{merkle, pack_dir, Archive, PackOptions};
use vault_desktop_lib::{commands, Library, LIBRARY_FILE};

/// Origine locale du front embarqué.
#[cfg(windows)]
const LOCAL_ORIGIN: &str = "http://tauri.localhost";
#[cfg(not(windows))]
const LOCAL_ORIGIN: &str = "tauri://localhost";

/// Dossier de test : une archive `jeux.vault` (3 fichiers dont un doublon).
struct Fixture {
    dir: TempDir,
    archive: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src");
        fs::create_dir_all(src.join("saves/slot1")).unwrap();
        let big: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect();
        fs::write(src.join("readme.txt"), b"bonjour tholosvault\n").unwrap();
        fs::write(src.join("saves/slot1/data.bin"), &big).unwrap();
        fs::write(src.join("saves/copie.bin"), &big).unwrap();
        let archive = dir.path().join("jeux.vault");
        pack_dir(&src, &archive, &PackOptions::default()).unwrap();
        Self { dir, archive }
    }

    fn archive(&self) -> String {
        self.archive.to_string_lossy().into_owned()
    }

    fn library_file(&self) -> PathBuf {
        self.dir.path().join("données").join(LIBRARY_FILE)
    }
}

fn main_window(library_file: &Path) -> WebviewWindow<MockRuntime> {
    let app = vault_desktop_lib::register(mock_builder())
        .build(vault_desktop_lib::context())
        .expect("app de test");
    app.manage(Library::new(library_file.to_path_buf()));
    WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("fenêtre de test")
}

fn invoke_from(
    window: &WebviewWindow<MockRuntime>,
    cmd: &str,
    args: Value,
    origin: &str,
) -> Result<Value, Value> {
    get_ipc_response(
        window,
        InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: origin.parse().unwrap(),
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )
    .map(|body| body.deserialize().expect("réponse JSON"))
}

fn invoke(window: &WebviewWindow<MockRuntime>, cmd: &str, args: Value) -> Result<Value, Value> {
    invoke_from(window, cmd, args, LOCAL_ORIGIN)
}

#[test]
fn app_info_reports_versions_of_the_linked_core() {
    let info = commands::app_info();
    assert_eq!(info.app_version, env!("CARGO_PKG_VERSION"));
    assert_eq!(info.format_version, vault_core::format::FORMAT_VERSION);
    assert!(info.min_format_version <= info.format_version);

    let fx = Fixture::new();
    let window = main_window(&fx.library_file());
    let value = invoke(&window, "app_info", json!({})).expect("app_info");
    assert_eq!(value["format_version"], vault_core::format::FORMAT_VERSION);
}

#[test]
fn remote_origin_cannot_reach_commands() {
    let fx = Fixture::new();
    let window = main_window(&fx.library_file());
    let err = invoke_from(
        &window,
        "archive_overview",
        json!({ "path": fx.archive() }),
        "https://exemple.invalid",
    )
    .unwrap_err();
    assert!(err.to_string().contains("not allowed"), "{err}");
}

#[test]
fn archive_overview_matches_the_core_summary() {
    let fx = Fixture::new();
    let expected = Archive::open(&fx.archive).unwrap().summary();

    let direct = commands::archive_overview(fx.archive()).unwrap();
    assert_eq!(direct.files, 3);
    assert_eq!(direct.logical_bytes, expected.logical_bytes);
    assert_eq!(direct.archive_bytes, expected.archive_bytes);
    assert_eq!(direct.dedup_saved_bytes, expected.dedup_saved_bytes());
    assert!(direct.dedup_saved_bytes > 0, "le doublon est dédupliqué");
    assert_eq!(direct.archive_root, merkle::to_hex(&expected.archive_root));

    let window = main_window(&fx.library_file());
    let value = invoke(&window, "archive_overview", json!({ "path": fx.archive() })).unwrap();
    assert_eq!(value["files"], 3);
    assert_eq!(value["archive_root"], direct.archive_root);
}

#[test]
fn archive_overview_explains_a_file_that_is_not_an_archive() {
    let fx = Fixture::new();
    let bogus = fx.dir.path().join("notes.txt");
    fs::write(&bogus, b"pas une archive").unwrap();
    let err = commands::archive_overview(bogus.to_string_lossy().into_owned()).unwrap_err();
    assert!(err.contains("impossible d'ouvrir"), "{err}");
    assert!(err.contains("tholos verify"), "message actionnable : {err}");

    let window = main_window(&fx.library_file());
    let err = invoke(
        &window,
        "archive_overview",
        json!({ "path": bogus.to_string_lossy() }),
    )
    .unwrap_err();
    assert!(err.to_string().contains("impossible d'ouvrir"), "{err}");
}

#[test]
fn list_entries_returns_the_file_table() {
    let fx = Fixture::new();
    let archive = Archive::open(&fx.archive).unwrap();

    let rows = commands::list_entries(fx.archive()).unwrap();
    let paths: Vec<&str> = rows.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(rows.len(), 3);
    assert!(paths.contains(&"readme.txt"));
    assert!(paths.contains(&"saves/slot1/data.bin"));
    for row in &rows {
        let entry = archive.find(&row.path).unwrap();
        assert_eq!(row.size, entry.size);
        assert_eq!(row.chunks, entry.chunks.len());
        assert_eq!(row.root, merkle::to_hex(&entry.root));
    }

    let window = main_window(&fx.library_file());
    let value = invoke(&window, "list_entries", json!({ "path": fx.archive() })).unwrap();
    assert_eq!(value.as_array().unwrap().len(), 3);
}

#[test]
fn library_add_list_remove_round_trip_over_ipc() {
    let fx = Fixture::new();
    let window = main_window(&fx.library_file());

    assert_eq!(
        invoke(&window, "library_list", json!({})).unwrap(),
        json!([])
    );

    let added = invoke(&window, "library_add", json!({ "path": fx.archive() })).unwrap();
    assert_eq!(added["name"], "jeux.vault");
    assert_eq!(added["overview"]["files"], 3);
    assert!(added["error"].is_null());

    // Idempotent : un second ajout ne duplique pas l'entrée.
    invoke(&window, "library_add", json!({ "path": fx.archive() })).unwrap();
    let listed = invoke(&window, "library_list", json!({})).unwrap();
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert!(fx.library_file().exists(), "bibliothèque persistée");

    // Une nouvelle instance relit le même fichier.
    let again = Library::new(fx.library_file()).list().unwrap();
    assert_eq!(again.len(), 1);

    let path = added["path"].as_str().unwrap().to_string();
    invoke(&window, "library_remove", json!({ "path": path })).unwrap();
    assert_eq!(
        invoke(&window, "library_list", json!({})).unwrap(),
        json!([])
    );
    assert!(fx.archive.exists(), "retirer ne supprime pas l'archive");
}

#[test]
fn library_refuses_non_archives_and_flags_missing_ones() {
    let fx = Fixture::new();
    let library = Library::new(fx.library_file());

    let bogus = fx.dir.path().join("notes.txt");
    fs::write(&bogus, b"pas une archive").unwrap();
    let err = library.add(&bogus.to_string_lossy()).unwrap_err();
    assert!(err.contains("impossible d'ouvrir"), "{err}");
    let err = library.add("/chemin/inexistant.vault").unwrap_err();
    assert!(err.contains("archive introuvable"), "{err}");
    assert!(library.list().unwrap().is_empty());

    // Une archive déplacée reste listée, avec un message au lieu du bilan.
    library.add(&fx.archive()).unwrap();
    fs::rename(&fx.archive, fx.dir.path().join("déplacée.vault")).unwrap();
    let items = library.list().unwrap();
    assert_eq!(items.len(), 1);
    assert!(items[0].overview.is_none());
    assert!(items[0]
        .error
        .as_deref()
        .unwrap()
        .contains("impossible d'ouvrir"));
}

#[test]
fn unreadable_library_file_is_reported_not_overwritten() {
    let fx = Fixture::new();
    let file = fx.library_file();
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, b"{ pas du json").unwrap();
    let library = Library::new(file.clone());
    let err = library.list().unwrap_err();
    assert!(err.contains("bibliothèque illisible"), "{err}");
    assert!(library.add(&fx.archive()).is_err());
    assert_eq!(fs::read(&file).unwrap(), b"{ pas du json");
}

fn create_args(fx: &Fixture, dest: &Path, replace: bool) -> Value {
    json!({ "request": {
        "source": fx.dir.path().join("src").to_string_lossy(),
        "dest": dest.to_string_lossy(),
        "profile": "documents",
        "reservePercent": 10,
        "replace": replace,
    }})
}

#[test]
fn folder_stats_counts_the_source_folder() {
    let fx = Fixture::new();
    let src = fx.dir.path().join("src").to_string_lossy().into_owned();
    let stats = commands::folder_stats(src.clone()).unwrap();
    assert_eq!(stats.files, 3);
    assert_eq!(stats.bytes, 20 + 2 * 300_000);

    let window = main_window(&fx.library_file());
    let value = invoke(&window, "folder_stats", json!({ "path": src })).unwrap();
    assert_eq!(value["files"], 3);
    let err = commands::folder_stats("/dossier/absent".into()).unwrap_err();
    assert!(err.contains("dossier introuvable"), "{err}");
}

#[test]
fn archive_create_builds_registers_and_refuses_to_overwrite() {
    let fx = Fixture::new();
    let dest = fx.dir.path().join("sortie").join("nouvelle.vault");
    fs::create_dir_all(dest.parent().unwrap()).unwrap();
    let window = main_window(&fx.library_file());

    let created = invoke(&window, "archive_create", create_args(&fx, &dest, false)).unwrap();
    assert_eq!(created["files"], 3);
    assert_eq!(created["input_bytes"], 20 + 2 * 300_000);
    assert!(created["parity_bytes"].as_u64().unwrap() > 0);
    assert_eq!(created["item"]["name"], "nouvelle.vault");
    assert!(created["item"]["error"].is_null());

    // L'archive est lisible et porte le profil choisi.
    let archive = Archive::open(&dest).unwrap();
    assert_eq!(archive.summary().files, 3);
    let listed = invoke(&window, "library_list", json!({})).unwrap();
    assert_eq!(
        listed.as_array().unwrap().len(),
        1,
        "ajoutée à la bibliothèque"
    );

    // Un fichier existant n'est pas écrasé sans confirmation.
    let before = fs::read(&dest).unwrap();
    let err = invoke(&window, "archive_create", create_args(&fx, &dest, false)).unwrap_err();
    assert!(err.to_string().contains("existe déjà"), "{err}");
    assert_eq!(fs::read(&dest).unwrap(), before);

    // Remplacement confirmé : même contenu, même octets (construction déterministe),
    // et pas de doublon dans la bibliothèque.
    invoke(&window, "archive_create", create_args(&fx, &dest, true)).unwrap();
    assert_eq!(fs::read(&dest).unwrap(), before);
    let listed = invoke(&window, "library_list", json!({})).unwrap();
    assert_eq!(listed.as_array().unwrap().len(), 1);
}

#[test]
fn archive_create_explains_bad_requests() {
    let fx = Fixture::new();
    let dest = fx.dir.path().join("x.vault");
    let src = fx.dir.path().join("src").to_string_lossy().into_owned();
    let req = |source: &str, profile: &str, reserve: u8| commands::CreateRequest {
        source: source.into(),
        dest: dest.to_string_lossy().into_owned(),
        profile: profile.into(),
        reserve_percent: reserve,
        replace: false,
    };

    let err = commands::build_archive(&req("/dossier/absent", "mixed", 5)).unwrap_err();
    assert!(err.contains("dossier introuvable"), "{err}");
    let err = commands::build_archive(&req(&src, "zip", 5)).unwrap_err();
    assert!(err.contains("type de contenu inconnu"), "{err}");
    let err = commands::build_archive(&req(&src, "mixed", 150)).unwrap_err();
    assert!(err.contains("création de l'archive a échoué"), "{err}");
    let empty = fx.dir.path().join("vide");
    fs::create_dir_all(&empty).unwrap();
    let err = commands::build_archive(&req(&empty.to_string_lossy(), "mixed", 5)).unwrap_err();
    assert!(err.contains("aucun fichier"), "{err}");
    assert!(!dest.exists(), "aucune archive laissée après un refus");
}
