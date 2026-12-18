//! « Chercher les mises à jour » (écran 8 « Réglages et aide » : « Version
//! 0.1.0 · à jour »). Les versions sont publiées sur GitHub Releases (cadrage
//! D9) : la commande lit la dernière release publiée et la compare à la
//! version de l'app. Elle ne télécharge ni n'installe rien.
//!
//! Type d'échange (JSON, champs en `snake_case`) :
//!
//! - `updates_check()` → [`UpdateCheck`] : `current` (version de l'app),
//!   `latest` (dernière version publiée, `null` si aucune), `state`
//!   ([`UpdateState`] : `up_to_date`, `available`, `no_release`),
//!   `release_url` (page à ouvrir pour télécharger).
//!
//! Vie privée : une seule requête HTTPS anonyme vers l'API publique de GitHub,
//! en-tête `User-Agent: tholosvault-desktop/<version>` seulement (exigé par
//! GitHub). Ni identifiant, ni nom d'archive, ni réglage n'est envoyé. L'appel
//! n'a lieu que si le front le demande (réglage « Chercher les mises à jour au
//! démarrage », activé par défaut, ou geste de la personne).
//!
//! Erreurs : phrases actionnables (pas de connexion, limite de GitHub atteinte,
//! réponse illisible), avec la page des versions à consulter à la main.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::State;

/// Dernière release publiée du dépôt (API publique, sans jeton).
pub const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/Trigenys/tholosvault/releases/latest";

/// Page des versions, proposée quand la recherche échoue ou qu'aucune n'est publiée.
pub const RELEASES_PAGE: &str = "https://github.com/Trigenys/tholosvault/releases";

/// Délai maximal d'une recherche : l'app ne reste jamais suspendue au réseau.
pub const TIMEOUT: Duration = Duration::from_secs(10);

/// Adresse interrogée ; remplaçable par les tests (serveur local).
#[derive(Debug, Clone)]
pub struct UpdateSource {
    url: String,
}

impl UpdateSource {
    pub fn new(url: impl Into<String>) -> Self {
        Self { url: url.into() }
    }

    pub fn url(&self) -> &str {
        &self.url
    }
}

impl Default for UpdateSource {
    fn default() -> Self {
        Self::new(LATEST_RELEASE_API)
    }
}

/// Résultat d'une recherche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateState {
    /// L'app est à la dernière version publiée (ou plus récente).
    UpToDate,
    /// Une version plus récente est publiée.
    Available,
    /// Aucune version n'est encore publiée.
    NoRelease,
}

/// Réponse de `updates_check`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateCheck {
    /// Version de l'app, par exemple `0.1.0`.
    pub current: String,
    /// Dernière version publiée, sans le `v` du tag ; `None` si aucune.
    pub latest: Option<String>,
    pub state: UpdateState,
    /// Page de la release (ou de la liste des versions) à ouvrir pour télécharger.
    pub release_url: String,
}

/// Champs lus dans la réponse de l'API GitHub (les autres sont ignorés).
#[derive(Deserialize)]
struct LatestRelease {
    tag_name: String,
    html_url: Option<String>,
}

/// Version `MAJ.MIN.CORR[-pré]`, `v` initial toléré. Une préversion précède
/// la version publiée de même numéro (règle semver) ; deux préversions se
/// comparent par leur texte.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Version {
    numbers: (u64, u64, u64),
    /// `None` (publiée) est plus grand que `Some(_)` (préversion).
    release: ReleaseRank,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum ReleaseRank {
    Pre(String),
    Final,
}

fn parse_version(text: &str) -> Option<Version> {
    let t = text.trim();
    let t = t.strip_prefix('v').unwrap_or(t);
    let t = t.split('+').next()?;
    let (core, pre) = match t.split_once('-') {
        Some((c, p)) if !p.is_empty() => (c, Some(p)),
        Some(_) => return None,
        None => (t, None),
    };
    let mut parts = core.split('.').map(|n| n.parse::<u64>().ok());
    let numbers = (parts.next()??, parts.next()??, parts.next()??);
    if parts.next().is_some() {
        return None;
    }
    Some(Version {
        numbers,
        release: pre.map_or(ReleaseRank::Final, |p| ReleaseRank::Pre(p.to_string())),
    })
}

/// Interprète la réponse de l'API (code HTTP et corps) pour la version `current`.
/// Séparée du réseau pour être testée sur chaque cas.
pub fn evaluate(current: &str, status: u16, body: &[u8]) -> Result<UpdateCheck, String> {
    let manual = format!("consultez {RELEASES_PAGE} pour vérifier à la main");
    let no_release = || UpdateCheck {
        current: current.to_string(),
        latest: None,
        state: UpdateState::NoRelease,
        release_url: RELEASES_PAGE.to_string(),
    };
    match status {
        200 => {}
        // GitHub répond 404 tant qu'aucune release n'est publiée.
        404 => return Ok(no_release()),
        403 | 429 => {
            return Err(format!(
                "GitHub limite les recherches de mises à jour pour le moment : réessayez dans une heure, \
                 ou {manual}."
            ))
        }
        other => {
            return Err(format!(
                "GitHub a répondu {other} à la recherche de mises à jour : réessayez plus tard, ou {manual}."
            ))
        }
    }
    let release: LatestRelease = serde_json::from_slice(body).map_err(|_| {
        format!("réponse de GitHub illisible pour la recherche de mises à jour : {manual}.")
    })?;
    let latest = parse_version(&release.tag_name).ok_or_else(|| {
        format!(
            "dernière version publiée « {} » non reconnue : {manual}.",
            release.tag_name
        )
    })?;
    let mine = parse_version(current).ok_or_else(|| {
        format!("version de l'app « {current} » non reconnue : réinstallez l'app depuis {RELEASES_PAGE}.")
    })?;
    let tag = release.tag_name.trim();
    Ok(UpdateCheck {
        current: current.to_string(),
        latest: Some(tag.strip_prefix('v').unwrap_or(tag).to_string()),
        state: if latest > mine {
            UpdateState::Available
        } else {
            UpdateState::UpToDate
        },
        release_url: release
            .html_url
            .filter(|u| u.starts_with("https://github.com/"))
            .unwrap_or_else(|| RELEASES_PAGE.to_string()),
    })
}

/// Interroge `url` et interprète la réponse pour la version `current`.
pub async fn check_at(url: &str, current: &str) -> Result<UpdateCheck, String> {
    // reqwest est compilé sans fournisseur cryptographique (workspace) : ring,
    // comme vault-fetch-http. Déjà installé : sans effet.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let offline = || {
        format!(
            "impossible de joindre GitHub pour chercher les mises à jour : vérifiez la connexion \
             à Internet, ou consultez {RELEASES_PAGE} plus tard."
        )
    };
    let client = reqwest::Client::builder()
        .user_agent(format!("tholosvault-desktop/{current}"))
        .timeout(TIMEOUT)
        .build()
        .map_err(|_| offline())?;
    let response = client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|_| offline())?;
    let status = response.status().as_u16();
    let body = response.bytes().await.map_err(|_| offline())?;
    evaluate(current, status, &body)
}

/// Cherche une version plus récente que celle de l'app.
#[tauri::command]
pub async fn updates_check(source: State<'_, UpdateSource>) -> Result<UpdateCheck, String> {
    check_at(source.url(), env!("CARGO_PKG_VERSION")).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_order_like_semver() {
        let v = |s| parse_version(s).unwrap();
        assert!(v("v0.2.0") > v("0.1.0"));
        assert!(v("0.1.10") > v("0.1.9"));
        assert!(v("1.0.0") > v("1.0.0-rc.1"));
        assert!(v("1.0.0-rc.2") > v("1.0.0-rc.1"));
        assert_eq!(v("v0.1.0"), v("0.1.0+build.5"));
        for bad in ["", "v", "0.1", "0.1.0.0", "a.b.c", "0.1.0-", "latest"] {
            assert!(parse_version(bad).is_none(), "{bad}");
        }
    }
}
