//! Détection du composant d'ouverture (pilote de montage) pour l'écran
//! « Premier lancement » (2) et « Réglages et aide » (8) de la maquette :
//! adaptateur mince vers `vault_mount::probe`, sans effet de bord.
//!
//! Type d'échange (JSON, champs en `snake_case`) : `mount_driver_status()`
//! renvoie [`DriverStatus`], jamais d'erreur : l'absence de pilote est un
//! état à afficher, pas un échec. `driver_open_install_page()` ouvre la page
//! d'installation officielle dans le navigateur (« Installer (1 minute) » de
//! l'écran 2) et renvoie son adresse ; seule une adresse connue de ce module
//! peut être ouverte, jamais une adresse venue de l'interface.
//!
//! | OS | Pilote | Prise en charge |
//! |---|---|---|
//! | Linux | fuse3 (`/dev/fuse` + `fusermount3`) | oui |
//! | Windows | WinFsp | oui |
//! | macOS | macFUSE | non (aucun adaptateur dans `vault-mount`) |

use serde::Serialize;
use tauri_plugin_opener::OpenerExt;
use vault_mount::{Backend, MountError};

/// Page d'installation de WinFsp.
pub const WINFSP_URL: &str = "https://winfsp.dev/rel/";

/// État du pilote de montage sur ce poste.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DriverState {
    /// Pilote présent et utilisable : « Ouvrir comme un lecteur » est possible.
    Ready,
    /// Pilote absent ou inaccessible : à installer (voir `install_hint`).
    Missing,
    /// Aucun adaptateur de montage pour ce système (macOS aujourd'hui).
    Unsupported,
}

/// Bilan de détection, prêt à afficher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DriverStatus {
    pub state: DriverState,
    /// Système détecté (`linux`, `windows`, `macos`…).
    pub os: String,
    /// Pilote attendu sur ce système (`fuse3`, `WinFsp`, `macFUSE`), absent sinon.
    pub driver: Option<String>,
    /// Phrase prête à afficher, sans terme technique.
    pub message: String,
    /// Marche à suivre pour installer le pilote (`missing` seulement).
    pub install_hint: Option<String>,
    /// Page d'installation officielle, si le pilote en a une.
    pub install_url: Option<String>,
    /// Cause technique (section repliée « Détails techniques »).
    pub detail: Option<String>,
}

fn expected_driver(os: &str) -> Option<&'static str> {
    match os {
        "linux" => Some("fuse3"),
        "windows" => Some("WinFsp"),
        "macos" => Some("macFUSE"),
        _ => None,
    }
}

fn install_hint(backend_os: &str) -> (String, Option<String>) {
    match backend_os {
        "windows" => (
            "Installez WinFsp depuis winfsp.dev (installeur officiel, gratuit), puis relancez \
             la détection."
                .into(),
            Some(WINFSP_URL.into()),
        ),
        _ => (
            "Installez fuse3 (ex. `sudo apt install fuse3` ou `sudo dnf install fuse3`), vérifiez \
             que votre compte peut ouvrir /dev/fuse, puis relancez la détection."
                .into(),
            None,
        ),
    }
}

/// Construit le bilan à partir du résultat de `probe` ; séparé pour être
/// testé sur chaque branche, quel que soit le poste de test.
pub fn status_from(os: &str, probe: Result<Backend, MountError>) -> DriverStatus {
    let driver = expected_driver(os).map(str::to_string);
    match probe {
        Ok(backend) => DriverStatus {
            state: DriverState::Ready,
            os: os.into(),
            driver: Some(
                match backend {
                    Backend::Fuse => "fuse3",
                    Backend::WinFsp => "WinFsp",
                }
                .into(),
            ),
            message: "Le composant d'ouverture est installé : vos archives peuvent s'ouvrir \
                      comme un lecteur."
                .into(),
            install_hint: None,
            install_url: None,
            detail: None,
        },
        Err(MountError::DriverUnavailable {
            backend, detail, ..
        }) => {
            let os_of_backend = match backend {
                Backend::WinFsp => "windows",
                Backend::Fuse => "linux",
            };
            let (hint, url) = install_hint(os_of_backend);
            DriverStatus {
                state: DriverState::Missing,
                os: os.into(),
                driver,
                message: "Le composant d'ouverture n'est pas installé : vos archives restent \
                          utilisables (contenu, contrôle, extraction), mais ne peuvent pas \
                          s'ouvrir comme un lecteur."
                    .into(),
                install_hint: Some(hint),
                install_url: url,
                detail: Some(format!("pilote {backend} indisponible : {detail}")),
            }
        }
        Err(e) => {
            let detail = Some(e.to_string());
            let message = if os == "macos" {
                "L'ouverture comme un lecteur n'est pas encore disponible sur macOS : utilisez \
                 « Extraire… » pour récupérer vos fichiers."
            } else {
                "L'ouverture comme un lecteur n'est pas disponible dans cette version de l'app : \
                 utilisez « Extraire… » pour récupérer vos fichiers."
            };
            DriverStatus {
                state: DriverState::Unsupported,
                os: os.into(),
                driver,
                message: message.into(),
                install_hint: None,
                install_url: None,
                detail,
            }
        }
    }
}

/// Détection sur ce poste, sans rien monter.
pub fn detect() -> DriverStatus {
    status_from(std::env::consts::OS, vault_mount::probe())
}

/// Détecte le composant d'ouverture (pilote de montage) ; aucun effet de bord.
#[tauri::command]
pub fn mount_driver_status() -> DriverStatus {
    detect()
}

/// Page d'installation à ouvrir pour `status`, ou la marche à suivre quand il
/// n'y en a pas (composant déjà prêt, fuse3 par le gestionnaire de paquets,
/// macOS non pris en charge).
pub fn install_page(status: &DriverStatus) -> Result<String, String> {
    match (&status.state, &status.install_url) {
        (DriverState::Ready, _) => {
            Err("le composant d'ouverture est déjà installé : rien à faire.".into())
        }
        (DriverState::Missing, Some(url)) => Ok(url.clone()),
        (DriverState::Missing, None) => Err(status
            .install_hint
            .clone()
            .unwrap_or_else(|| status.message.clone())),
        (DriverState::Unsupported, _) => Err(status.message.clone()),
    }
}

/// Ouvre la page d'installation officielle du composant d'ouverture dans le
/// navigateur ; renvoie son adresse.
#[tauri::command]
pub fn driver_open_install_page<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<String, String> {
    let url = install_page(&detect())?;
    app.opener()
        .open_url(url.clone(), None::<&str>)
        .map_err(|_| format!("aucun navigateur n'a répondu : ouvrez {url} à la main."))?;
    Ok(url)
}
