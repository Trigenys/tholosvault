# Publier une version de tholosvault

Statut : chaîne de release en cours de construction (étapes 1 et 2 sur 4). Cadrage : MVP = lien GitHub
Releases, binaires non signés (décision D9 de `docs/produit/cadrage-surfaces.md`).

## Étapes de la chaîne

| # | Étape | État |
|---|---|---|
| 1 | Versionnage sémantique et `CHANGELOG.md` (Release Please via AppFactory) | fait |
| 2 | Binaires `tholos` Linux x86_64, Windows x86_64, macOS arm64 attachés à la release | fait (job `binaries`) |
| 3 | Sommes SHA-256, notes de version, installation documentée (README, `docs/`) | à faire |
| 4 | Binaire de l'app desktop dans la release | quand la desktop existe |

## Fonctionnement (étape 1)

- `.github/workflows/release.yml` appelle `reusable-release.yml` d'`EagleFox31/appfactory-project-automation`,
  épinglé par SHA. Aucun workflow de release maison.
- Mode manifeste : la politique vit dans `release-please-config.json`, la dernière version publiée dans
  `.release-please-manifest.json` (vide avant la première release ; `initial-version` vaut `0.1.0`).
- À chaque poussée sur `main`, Release Please ouvre ou met à jour une **PR de release** qui contient
  `CHANGELOG.md` et `version.txt`. **Fusionner cette PR crée le tag `vX.Y.Z` et la release GitHub.**
  C'est le seul geste de publication ; aucun tag n'est créé à la main.
- Tag sans composant : `v0.1.0` (pas `tholosvault-v0.1.0`).

## Messages de commit

Release Please ne compte que les commits au format Conventional Commits. Les messages restent en
français, à l'impératif, précédés d'un type :

| Préfixe | Effet avant 1.0 | Section du changelog |
|---|---|---|
| `feat: ajouter …` | version mineure (0.1.0 → 0.2.0) | Fonctionnalités |
| `fix: corriger …` | correctif (0.1.0 → 0.1.1) | Corrections |
| `perf:`, `docs:`, `ci:` | correctif s'ils sont seuls | Performances, Documentation, Intégration et livraison |
| `refactor:`, `test:`, `chore:` | aucun | masquées |
| `feat!:` ou pied `BREAKING CHANGE:` | version mineure tant que < 1.0 (`bump-minor-pre-major`) | — |

Les commits antérieurs sans préfixe sont ignorés par Release Please : la première PR de release
part du commit `ci:` qui introduit ce workflow. Fusionner les PR par commit de fusion (pratique
actuelle du dépôt) ; en cas de fusion par écrasement, le titre de la PR doit porter le préfixe.

Pour forcer une version précise une seule fois, ajouter le pied `Release-As: X.Y.Z` à un commit.

## Prérequis côté dépôt (une fois)

- Réglages → Actions → General → Workflow permissions : cocher
  « Allow GitHub Actions to create and approve pull requests » (sinon Release Please ne peut pas
  ouvrir la PR de release avec `GITHUB_TOKEN`).
- Facultatif : un jeton de release (secret `APPFACTORY_RELEASE_TOKEN`) pour que la CI tourne sur la
  PR de release. Sans lui, GitHub n'exécute pas les workflows déclenchés par `GITHUB_TOKEN` ; la PR
  de release ne modifie que `CHANGELOG.md`, `version.txt` et le manifeste. Ce secret n'est pas requis
  pour publier.

## Binaires de la release (étape 2)

Quand Release Please publie une release (`release_created`), le workflow `Release` enchaîne :

1. `target` : résout le tag (`vX.Y.Z`), la version et le commit exact (`release_sha`) ;
2. `binaries` : sur chaque cible, construit `tholos` (`cargo build --release --locked`) sur ce commit,
   vérifie que `tholos --version` annonce la version de la release, empaquette le binaire avec
   `LICENSE` et `README.md`, puis l'attache à la release (`gh release upload --clobber`).

| Cible | Runner | Archive attachée |
|---|---|---|
| Linux x86_64 (`x86_64-unknown-linux-gnu`) | `ubuntu-latest` | `tholos-vX.Y.Z-x86_64-unknown-linux-gnu.tar.gz` |
| Windows x86_64 (`x86_64-pc-windows-msvc`) | `windows-latest` | `tholos-vX.Y.Z-x86_64-pc-windows-msvc.zip` |
| macOS arm64 (`aarch64-apple-darwin`) | `macos-14` | `tholos-vX.Y.Z-aarch64-apple-darwin.tar.gz` |

Binaires non signés (D9). Sous Windows, `tholos` démarre sans WinFsp (liaison différée) ; seul
`tholos mount` exige le pilote. Sous macOS, le montage n'est pas encore pris en charge.

**Reconstruire les binaires d'une release existante** (échec d'une cible, runner indisponible) :
Actions → Release → Run workflow, champ `rebuild-tag` = `v0.1.0`. Le job reconstruit sur le tag et
remplace les archives déjà attachées ; il ne crée ni tag ni release.

Choix (reuse-first) : AppFactory ne fournit pas de workflow réutilisable pour un binaire Rust en
ligne de commande (`release-tauri-desktop.yml` ne couvre que l'installeur Windows d'une app Tauri,
il servira à l'étape 4). cargo-dist a été écarté : son workflow généré se déclenche sur la poussée
du tag et crée lui-même la release, alors qu'ici le tag est créé par Release Please avec
`GITHUB_TOKEN`, ce qui ne déclenche aucun autre workflow ; il dupliquerait aussi la création de
release. Décision : **Adapt** — le schéma du job `build` d'AppFactory (`needs: release`, commit
exact, `gh release upload`) porté sur une matrice de trois runners natifs.

## Versions des crates

Les crates sont en `0.1.0`, la version de la première release : rien à aligner pour `v0.1.0`.
Pour les versions suivantes, **avant de fusionner la PR de release**, aligner `version` de
`crates/vault-cli/Cargo.toml` (et `Cargo.lock`, par `cargo update -p vault-cli`) sur la version
proposée. Sinon le contrôle de version du job `binaries` échoue et aucun binaire n'est attaché ;
corriger alors la version sur `main`, puis relancer avec `rebuild-tag` n'est **pas** possible (le tag
pointe l'ancien commit) : il faut publier un correctif `X.Y.Z+1`.

## Publier v0.1.0

1. Fusionner la PR qui introduit ce workflow (commit de fusion).
2. Attendre la PR de release « chore(main): release 0.1.0 » ouverte par Release Please.
3. La relire puis la fusionner : le tag `v0.1.0` et la release GitHub sont créés.

Les binaires sont attachés quelques minutes après la création de la release (job `binaries`).
**Fusionner le workflow de l'étape 2 avant la PR de release** : sinon `v0.1.0` est publiée sans
binaires (rattrapable ensuite avec `rebuild-tag`).
