# apps/desktop — app desktop tholosvault

App Tauri 2 + React + TypeScript (Windows, macOS, Linux). Cadrage : `docs/produit/cadrage-surfaces.md` §4 ;
stack : `docs/produit/stack.md` §2.

**Règle** : l'UI n'implémente aucune logique de format. Chaque commande Tauri (`src-tauri/src/commands.rs`)
est un adaptateur mince vers `vault-core` / `vault-mount`, comme `vault-cli`.

## Structure

| Chemin | Rôle |
|---|---|
| `src/` | Front React (écrans, appels typés dans `src/lib/api.ts`) |
| `src-tauri/` | Crate Rust `vault-desktop` (membre du workspace Cargo), binaire `tholosvault` |
| `src-tauri/capabilities/` | Droits de la fenêtre : noyau Tauri seulement, aucune origine distante |
| `src-tauri/tests/` | Commandes appelées directement et à travers l'IPC simulé de Tauri |

Base : `create-tauri-app` 4.7.5, modèle `react-ts`, gestionnaire `pnpm`. Icônes : celles du modèle,
à remplacer par l'identité tholosvault.

## Écrans

| Écran (§4.1) | État |
|---|---|
| Coquille (navigation, versions du cœur en pied de page) | fait |
| Bibliothèque, Ouvrir, Détail · Contenu | à faire |
| Vérifier, Créer, Réparer, Monter / Démonter | à faire |
| Paramètres, Journal / Diagnostics, Onboarding pilote | à faire |

## Prérequis

- Rust stable (MSRV de la crate : 1.92, imposée par `tauri` 2.13), Node 22, pnpm 10.
- Linux : `libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`
  (voir les prérequis Tauri 2). Windows : WebView2 (présent sur Windows 10/11). macOS : Xcode CLT.

## Commandes

Depuis la racine du dépôt :

```sh
pnpm install                         # dépendances du front (espace pnpm)
pnpm --filter desktop dev            # front seul sur http://localhost:1420
pnpm --filter desktop tauri dev      # app complète, rechargement à chaud
pnpm --filter desktop test           # tests de rendu (Vitest + Testing Library, IPC simulé)
pnpm --filter desktop build          # front de production dans apps/desktop/dist
cargo test -p vault-desktop          # commandes Tauri (exige le front construit)
pnpm --filter desktop tauri build    # installeurs (non signés en MVP, décision D9)
```

`cargo build` / `cargo test` de la crate embarque `apps/desktop/dist` : construire le front avant.

## CI

Job `desktop` (Linux, Windows) dans `.github/workflows/ci.yml`, déclenché par le gate `desktop` de
l'analyse d'impact (`.github/appfactory-impact.json`) : changements sous `apps/desktop/`, fichiers pnpm
racine, ou cœur (`vault-core`, `Cargo.lock`). Le job `rust` exclut `vault-desktop`.
