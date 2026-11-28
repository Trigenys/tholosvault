# Publier une version de tholosvault

Statut : chaîne de release en cours de construction (étape 1 sur 4). Cadrage : MVP = lien GitHub
Releases, binaires non signés (décision D9 de `docs/produit/cadrage-surfaces.md`).

## Étapes de la chaîne

| # | Étape | État |
|---|---|---|
| 1 | Versionnage sémantique et `CHANGELOG.md` (Release Please via AppFactory) | ce document |
| 2 | Binaires `tholos` Linux x86_64, Windows x86_64, macOS arm64 attachés à la release | à faire |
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

## Versions des crates

Les crates sont déjà en `0.1.0`, la version de la première release : rien à aligner pour `v0.1.0`.
Pour les versions suivantes, aligner `version` des crates publiées (et `Cargo.lock`) relève de
l'étape 2 (choix : plugin `cargo-workspace` de Release Please ou version lue du tag au build).

## Publier v0.1.0

1. Fusionner la PR qui introduit ce workflow (commit de fusion).
2. Attendre la PR de release « chore(main): release 0.1.0 » ouverte par Release Please.
3. La relire puis la fusionner : le tag `v0.1.0` et la release GitHub sont créés.

Tant que l'étape 2 n'est pas livrée, la release ne contient que les notes et le code source.
