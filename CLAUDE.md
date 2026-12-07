# VAULT — consignes projet

- Nom public : **tholosvault** (éditeur Trigenys Group, CLI `tholos`, ADR-0002) ; VAULT = nom de travail interne (crates `vault-*`).
- Produit : format d'archive montable (CDC + zstd + Merkle BLAKE3 + parité RS), cœur Rust unique `vault-core`.
- Langue : documentation et messages en français ; identifiants de code en anglais.
- Stack retenue : Rust (core, CLI, mount, API Axum), Tauri 2 + React (desktop), Astro (landing),
  Next.js (console web), Flutter + flutter_rust_bridge (mobile, plus tard). Détail : `docs/produit/stack.md`.
- Monorepo : Cargo workspace (`crates/`) + pnpm workspace (`apps/`, `packages/`).
- Toute logique de format vit dans `vault-core` ; les apps sont des adaptateurs minces.
- Références : `docs/produit/cadrage-surfaces.md` (surfaces, priorités MVP/V1), `docs/recherche/` (rapport,
  thèses H1–H8). Toute entrée hors périmètre déclaré (écriture en place, GPU au décodage, neuronal) passe par un ADR dans `docs/adr/`.
- Standard RAIDER (voir consignes globales). Leçons : `docs/engineering/lessons-learned.md`.
- `PASSATION.md` : ajout seulement, entrée horodatée par `date`.
- Aucune mention d'assistant ou d'IA dans les commits, PR, code ou docs.
- CI : adopter `EagleFox31/appfactory-project-automation` (impact-aware CI, releases) avant d'écrire des workflows maison.

## Pilotage des projets et versions (TEOS APL)

Pour une reprise de projet, de version ou de jalon, consulter le [référentiel APL v0.1 épinglé](https://github.com/Trigenys/trigenys-engineering-os/blob/56d6ec647c0c2cdd061483d0aad0b5a9f6d1214d/skills/project-management/references/adaptive-project-lifecycle.md) et le skill project-management s'il est disponible. Signaler toute référence inaccessible. Le cadrage produit, les ADR et le [programme R&D existant](docs/recherche/programme-rd-tholos.md) restent les sources de vérité dans leurs périmètres respectifs. Reprendre le prochain résultat critique autorisé, sans roadmap concurrente. Borner chaque hypothèse par comparateur, corpus, seuil, budget et critère d'arrêt ; conserver les résultats négatifs et réutiliser les preuves valides. Distinguer durée de benchmark et effort de développement observé ; ne pas inventer d'estimation ou de recette. Ne pas modifier le format ni promouvoir une version sans la porte TV-RD-030 et l'ADR applicables. Aucune opération payante, destructive ou de production sans autorisation.
