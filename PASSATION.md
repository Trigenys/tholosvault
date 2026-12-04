# PASSATION — VAULT

Journal en ajout seulement. Chaque session ajoute une entrée datée en fin de fichier.

## 2026-11-16 12:08 — Cadrage produit et initialisation du dépôt

- Dépôt créé dans `Projets/vault` : squelette monorepo (crates/, apps/, packages/, bench/, docs/), README, CLAUDE.md,
  .gitignore, .editorconfig, modèle ADR, leçons héritées de la recherche (L-001 à L-004).
- Rapport de recherche copié dans `docs/recherche/` (md, pdf, docx).
- `docs/produit/cadrage-surfaces.md` : 5 surfaces (CLI, desktop, landing, web, mobile), pages et parcours, matrice
  surfaces × fonctionnalités, 11 décisions à trancher (D1–D11).
- `docs/produit/stack.md` : Rust core, Tauri 2 + React, Astro, Axum + Next.js, Flutter + flutter_rust_bridge ; briques
  GitHub identifiées (fastcdc-rs, reed-solomon-simd, fuser, winfsp-rs, FSKitSample, dwarfs en Adapt).
- Aucun code applicatif. Prochaines étapes : trancher D1–D11 (D6 licence/modèle et D11 nom avant la landing), adopter
  appfactory-project-automation pour la CI, créer `vault-core` et le protocole `bench/` (H1–H8).

## 2026-11-16 12:22 — Décisions D6/D7, shortlist de noms, rangement des fichiers de session

- D6 et D7 tranchés : open core + Apache-2.0 (`docs/adr/0001-modele-open-core-apache.md`, `LICENSE`). Cadrage et README mis à jour.
- D11 : shortlist vérifiée dans `docs/produit/nom.md` (reco : chunkvault ou vaultfs) ; VAULT reste le nom de travail.
- Fichiers de la session vidéo rangés : source HyperFrames → `apps/landing/video/` (sans rendus ni snapshots, ignorés par git),
  rendu final v5 → `docs/media/VAULT-principe-v5.mp4` (38 Mo, suivi par git : passer à Git LFS si d'autres médias arrivent),
  notes de recherche → `docs/recherche/notes/`. Rapport en doublon et anciens rendus supprimés.
- Reste : D1–D5, D8–D10 ouverts ; CI appfactory ; `vault-core` ; nom public à acheter.

## 2026-11-16 12:29 — Nom public tholosvault

- D11 tranché : nom public **tholosvault**, « by Trigenys », CLI `tholos` (ADR-0002). VAULT reste le nom de travail interne.
- `docs/produit/nom.md` : second tour de vérification (12 noms gréco-latins) ; tholosvault entièrement libre, .com inclus.
- À faire : acheter tholosvault.com/.io/.dev, réserver org GitHub + crate + npm, contrôle de marque.

## 2026-11-16 12:32 — Signature « by Trigenys Group »

- Correction : l'éditeur et la signature sont **Trigenys Group** (pas « Trigenys » seul) dans README, CLAUDE.md, cadrage, nom.md, ADR-0002.

## 2026-11-16 12:34 — Domaine : sous-domaine de trigenys.com

- Pas d'achat de tholosvault.com : landing sur `tholosvault.trigenys.com`, console sur `console.tholosvault.trigenys.com` (DNS Spaceship, CNAME à créer au déploiement). nom.md et ADR-0002 mis à jour.

## 2026-12-04 — ST-07 : pont snapshot interprocessus (laboratoire)

- #39/#74/#77 intégrées, vérification des SHA et preuves CI de PR ; banc Python/Rust sur descripteur hérité ajouté, sans ABI C ni nouvelle dépendance. Test multiplateforme dans CI AppFactory existante. Pas d'activation Virtual Learn ; qualification des droits, du manifeste, des limites de ressources et de la parité encore ouverte.

## 2026-12-04 — Passation admission et streaming

- Retour d'expérience release, acquis upstream, résultats descriptifs et pistes ouvertes dans `docs/recherche/interop-streaming-handoff.md`. Le consommateur conserve ZIP32 et le port agnostique ; la R&D Tholos se poursuit indépendamment. Pas de nouvelle ABI publique ni de validation terrain. Aucun chantier concurrent modifié.

## 2026-12-04 — R&D TholosCDC : références scalaires et antériorités

- #80, #85, #87 fusionnées. CI 47307753393 : sept jobs verts, 56/56 fichiers avec frontières SeqCDC conformes au C++ épinglé ; calibrations 16/128 Kio confirmées. Ne pas utiliser le port MIT divergent comme référence équivalente.
- Qualification AE-Max/Min, RAM, MAXP ajoutée sur branche R&D ; mêmes corpus, calibration hors évaluation, plafond partagé mais minima distincts. Artefact cdc-extrema.json à examiner ; pas de résultats annoncés avant validation.
- Reste : contrôle des frontières SIMD contre scalaire, qualification corpus réels et mesure équitable du débit. Pas de changement du format ni du moteur de production.

## 2026-12-04 — R&D : résolution du conflit #88

- CI 47333335403 verte : 14 vecteurs, 56 fichiers, sept algorithmes, accord char signé/non signé ; huit calibrations dans la tolérance. Réintégration additive de la qualification dans la CI actuelle, sans retirer les nouveaux bancs. Nouvelle CI requise avant fusion.

## 2026-12-04 — R&D : candidat TholosCDC-R

- #88 fusionnée, références scalaires à extrema qualifiées. Recentrage sur un algorithme CDC complet : empreinte locale et repli par rang minimal, R1 figé après calibration ; R2 hors tolérance conservé comme résultat négatif. Pilote NumPy versionné, comparaison native distincte contre FastCDC/SeqCDC en CI, aucune promotion avant preuve de gain. Travaux index/checkpoints séparés (#103).
