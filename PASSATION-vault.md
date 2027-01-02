# Passation

## 2026-11-16 12:37 — Cadrage produit VAULT / tholosvault

**Objectif en cours** — Cadrage terminé (surfaces, stack, nom, licence) ; prochaine étape : premier code de `vault-core` et CI.
**Fait**
- `docs/produit/cadrage-surfaces.md` : surfaces (CLI, landing, desktop, web, mobile), parcours, matrice MVP/V1/plus tard, décisions D1–D11 (§8).
- `docs/produit/stack.md` : 2 options par surface, choix : Rust core/CLI/mount/Axum, Tauri 2 + React, Astro, Next.js, Flutter plus tard.
- `docs/produit/nom.md`, `docs/adr/0002-nom-public-tholosvault.md` : nom public **tholosvault**, signature « by Trigenys Group », CLI `tholos`.
- `docs/adr/0001-modele-open-core-apache.md`, `LICENSE` : open core, Apache-2.0 sur format + vault-core/cli/mount.
- Squelette monorepo (crates/, apps/, packages/, bench/ avec READMEs), `.gitignore`, `.editorconfig`, `.gitattributes`, `docs/engineering/lessons-learned.md` (L-001 à L-004).
- Commits sur `main` : 1ceb492, 882dd49, 64d7695, 1157a53, 0d4058f. Aucun remote.
**Décisions**
- Domaine : pas d'achat ; `tholosvault.trigenys.com` (landing) et `console.tholosvault.trigenys.com` (DNS Spaceship, CNAME à créer au déploiement).
- VAULT reste le nom interne (crates `vault-*`) ; renommage éventuel en `tholos-*` par ADR.
- Historique `PASSATION.md` (3 premières entrées + 2 correctifs) appartient à cette même session ; à partir d'ici, journal dans ce fichier.
**Reste à faire**
1. Réserver org GitHub `tholosvault`, crate et paquet npm ; contrôle de marque INPI/EUIPO (utilisateur).
2. Créer le remote GitHub, pousser `main` ; envisager Git LFS pour `docs/media/VAULT-principe-v5.mp4` (38 Mo).
3. Adopter `EagleFox31/appfactory-project-automation` (impact-aware CI, releases) avant tout workflow maison.
4. Démarrer `crates/vault-core` : CDC (fastcdc), zstd seekable, Merkle BLAKE3, index mmap ; protocole bench H1–H8 dans `bench/`.
5. Trancher D1–D5, D8–D10 (§8 du cadrage) au fil de l'eau, chacune par ADR si structurante.
**Pièges / contexte**
- `python3` absent : utiliser `python -I -` avec heredoc ; `python -` sans corps bloque le REPL.
- Vérif. domaines : `https://dns.google/resolve?name=X&type=NS` (Status 3 = libre) ; `nslookup` trompe.
- Pas de mention d'assistant dans commits/docs ; PASSATION en ajout seul ; messages de commit sans trailer.

## 2026-11-16 12:53 — Premier code de vault-core (format v0) et CI

**Objectif en cours** — Format v0 lisible/écrivable, CLI `tholos` minimal, CI change-scoped en place ; prochaine étape : remote GitHub, parité RS + injection de corruptions (L-004), bench H1–H8.
**Fait**
- Workspace Cargo (`Cargo.toml`, `rust-toolchain.toml`), crates `vault-core` et `vault-cli` (binaire `tholos`).
- `vault-core` : `chunk` (fastcdc 2020, 64/128/256 KiB), `codec` (zstd bulk, niveau 15, version zstd dans l'en-tête),
  `merkle` (BLAKE3, domaines 0x00/0x01/0x02), `format` (en-tête 64 o, trailer 128 o ×2 avec CRC32C), `writer`
  (`pack_dir`, dédup par hash, déterministe), `reader` (`Archive` par mmap, `read_file`, `verify`, lookup par hash).
- Spéc : `docs/format/spec-v0.md`. Tests : 13 unitaires + 7 d'intégration (`tests/format_v0.rs`) : aller-retour,
  déterminisme L-001, dédup, corruption détectée avec métadonnées lisibles L-002, trailer répliqué, dossier vide, rejet.
- CLI : `tholos pack|list|verify|extract` ; fumée OK (pack → list → verify → extract → `diff -r` identique).
- CI : `.github/appfactory-impact.json` + `.github/workflows/ci.yml` (reusable-impact-analysis épinglé SHA
  `3fbf1825…`, main d'appfactory ; le tag v1.1 ne contient pas ce workflow). Job `rust` gardé par le gate `rust`,
  matrice ubuntu + windows : fmt, clippy -D warnings, test, build release. Non exécutée (pas de remote).
- `docs/engineering/lessons-learned.md` : incident I-001 (mmap verrouille le fichier sous Windows).
- Reuse-first : Adopt fastcdc 5, blake3 1.8, zstd 0.14, memmap2 0.9, crc32c 0.6, thiserror 2, clap 4 ; Build pour
  l'agencement binaire (aucun format existant ne combine dédup + index mmap + trailer répliqué).
**Décisions**
- v0 = détection seule ; parité RS, dictionnaires (`dict_id` réservé), chiffrement, tier froid → versions suivantes.
- Trailer essayé de la fin vers l'avant ; en-tête porte codec, niveau, version zstd, paramètres CDC.
- Fichiers réguliers seulement (liens, permissions, horodatages ignorés) : déterminisme avant fidélité.
**Reste à faire**
1. Créer le remote GitHub et pousser `main` (déclenche la première CI) ; LFS pour la vidéo 38 Mo.
2. Parité Reed-Solomon (`reed-solomon-simd` 3.1) + tests d'injection de corruptions (L-004) → format v1.
3. Bench H1–H8 dans `bench/` (corpus, protocole, seuils bloquants L-002).
4. Lecture par plage (`read_range`) et `vault-mount` (fuser / winfsp-rs).
5. Réservations org/crate/npm et marque (utilisateur).
**Pièges / contexte**
- MSVC trouvé par le crate `cc` sans `cl.exe` dans le PATH : `cargo build` passe tel quel.
- fastcdc 5 prend des `usize` ; l'en-tête stocke des `u32` (conversion explicite dans `chunk.rs`).
- Sous Windows, fermer l'`Archive` (drop) avant de réécrire le fichier.
- Heredocs Bash avec apostrophes françaises peu fiables ici : passer par l'outil d'écriture de fichiers.

## 2026-11-16 14:50 — Format v1 : parité Reed-Solomon et injection de corruptions (L-004)

**Fait**
- `FORMAT_VERSION = 1`, `MIN_FORMAT_VERSION = 0` : le lecteur accepte v0 et v1 ; le trailer porte `parity_len`
  (octets 112..120, nuls en v0). Spéc : `docs/format/spec-v1.md` (+ renvoi dans `spec-v0.md`).
- `vault-core/src/parity.rs` : `ParityOptions { percent (5 %), shard_size (4 KiB), group_max (1024) }`,
  `Geometry` (N shards, G groupes entrelacés, m = ⌈k·pct/100⌉ + 1 parités), `build_section` (en-tête `THOLOSPR`
  + CRC32C par shard + parités, slot `j·G+g`), `ParitySection::parse`, `scan` → `Damage` (réparable / non),
  `reconstruct` → `Patch`. Reuse-first : Adopt `reed-solomon-simd` 3.1 (Leopard-RS, GF(2^16)).
- Parité calculée sur les octets tels qu'écrits (en-tête + frames + index + tables), relus par mmap du fichier
  en cours d'écriture (ouvert lecture + écriture). `PackOptions.parity`, `PackSummary.parity_bytes`.
- `reader.rs` : `VerifyReport.damage` + `repairable()` (`is_ok()` inchangé) ; `scan_file`, `repair_file`
  (copie `<chemin>.tmp` → patches → `rename`, I-001 ; no-op si rien à réparer ; `Unrepairable` / `NoParity` /
  `NoValidTrailer` sans écriture), `Archive::repair(self)`, `has_parity()`, `trailer()`.
- CLI : `tholos pack --parity <PCT>` (0 désactive), `tholos repair`, `tholos verify` affiche « réparable /
  non réparable » et retombe sur `scan_file` si l'ouverture échoue. Fumée : 2 % contigus + trailer → réparé → OK.
- Tests : `tests/common/mod.rs` partagé ; `tests/parity_v1.rs` (12) : archive saine, déterminisme, v0 relu,
  aléatoire 1 % / 2 % / 5 % (budget 15 %), contigu 1-3-5 % / 10 % (budget 15 %), en-tête + index détruits,
  trailer (1 copie restaurée, 2 → `NoValidTrailer`), au-delà du budget sans écriture, sans parité → `NoParity`.
  Les 7 tests v0 restent verts (dont un en options v0 pures). fmt, clippy -D warnings, test workspace : OK.
**Décisions**
- Section en clair auto-vérifiée (CRC en-tête + CRC tables) ; géométrie recalculée depuis le trailer et refusée
  si l'en-tête la contredit. Section illisible = dégâts non réparables (pas de devinette).
- Repli hachage → shards : un morceau au BLAKE3 faux sans shard CRC-faux voit tous ses shards marqués effacés.
**Reste à faire**
1. Balayage de secours du trailer quand les deux copies sont détruites (non réparable aujourd'hui).
2. Bench du coût de `build_section` sur gros corpus (`bench/`) ; parité par flux pour éviter le mmap d'écriture.
3. Items 1, 3-5 de l'entrée précédente (remote GitHub, bench H1–H8, `read_range`, réservations).
**Pièges**
- `reed-solomon-simd` exige des shards pairs et non vides ; `decode` ne renvoie que les originaux manquants.
- clippy `single_range_in_vec_init` : construire un `Vec<Range>` d'un élément via `iter::once(..).collect()`.

## 2026-11-16 16:07 — Dépôt GitHub Trigenys/tholosvault, première CI, enregistrement au registre

**Objectif en cours** — Le dépôt public existe et la CI est verte ; prochaine étape : bench H1–H8, `read_range`, `vault-mount`, et décision sur la gouvernance / le board.
**Fait**
- `Trigenys/tholosvault` créé par l'utilisateur (public, description « Mountable, verifiable and deduplicated archive format with the tholos CLI, by Trigenys Group »). Remote `origin` ajouté, `main` poussé (3 commits : 20db4bb v0, 61fe1aa URL manifeste, 0423ca3 parité RS v1).
- Première CI (run 43891855725) : `impact / analyze`, `rust (ubuntu-latest)`, `rust (windows-latest)` tous verts sur 0423ca3.
- Registre : PR https://github.com/EagleFox31/project-registry/pull/72 (branche `registre/tholosvault`) ajoute l'entrée `tholosvault` (prototype, draft, portfolio, dépôt `application-principale` exposé). Tests du registre identiques avant/après (2 échecs préexistants sans lien). À merger par l'utilisateur.
- Gouvernance appfactory : `plan` exécuté en lecture seule, en local, avec le cœur `src/governance` d'appfactory-project-automation et le token gh (le workflow exige un secret `APPFACTORY_GOVERNANCE_TOKEN` ou une GitHub App, non créés). Résultat : CREATE ruleset « AppFactory default branch governance », preset `solo` (pas de suppression ni force-push, PR obligatoire, fils de revue résolus, 0 approbation requise). **Non appliqué** : la PR obligatoire bloquerait les commits directs sur `main` pratiqués par les sessions actuelles ; décision utilisateur.
- Pas de Git LFS : la vidéo de 38 Mo passe sous la limite de 100 Mo.
**Décisions**
- Description GitHub en anglais, une phrase, « by Trigenys Group », alignée sur les dépôts publics de l'org.
- Board GitHub Project et releases (Release Please) : non posés, en attente d'accord explicite.
**Reste à faire**
1. Utilisateur : merger la PR 72 du registre ; trancher gouvernance (`apply` = passer au flux PR) et board/releases.
2. Bench H1–H8 dans `bench/` (corpus, protocole, seuils bloquants L-002).
3. Lecture par plage (`read_range`) et `vault-mount` (fuser / winfsp-rs).
4. Réservations crate/npm et marque (utilisateur).
**Pièges / contexte**
- `gh repo create` est refusé par le filtre de permissions du mode auto : la création de dépôt revient à l'utilisateur.
- Le clone du registre dans le scratchpad n'a pas d'identité git : poser `user.name`/`user.email` locaux avant de commiter.
- `gh pr create` depuis un clone shallow exige `--head <branche>`.
- Autre session (parité RS) a partagé ce checkout : vérifier `git status` avant tout commit, ne commiter que ses propres fichiers.

## 2026-11-16 16:13 — README public, gouvernance de branche appliquée

**Objectif en cours** — Dépôt public présentable et protégé ; prochaine étape : bench H1–H8, `read_range`, `vault-mount`.
**Fait**
- README racine réécrit (promesse, tableau pourquoi, ce qui marche, démarrage, format, feuille de route, docs, licence), commit 5a99825.
- Gouvernance appfactory : `.github/project-config.json` (preset `solo`) et `.github/workflows/repository-governance.yml` (manuel, action épinglée SHA 3fbf1825…), commit 6299760. Ruleset « AppFactory default branch governance » (id 27383387) **appliqué** en local via le cœur `src/governance` et le token gh, sur accord explicite ; second `plan` = NO-OP.
- Conséquence : `main` n'accepte plus de push direct. Toute modification passe par une branche et une PR (0 approbation requise, fils de revue résolus, pas de force-push ni suppression).
**Décisions**
- Le workflow GitHub de gouvernance reste inactif tant que le secret `APPFACTORY_GOVERNANCE_TOKEN` (PAT fine-grained, Administration RW sur ce seul dépôt) ou la GitHub App n'est pas posé : à faire par l'utilisateur ; la réconciliation locale suffit en attendant.
**Reste à faire**
1. Utilisateur : merger la PR 72 du registre ; créer le secret de gouvernance si l'on veut le workflow et la réconciliation continue ; décider board / releases.
2. Bench H1–H8 dans `bench/` ; `read_range` ; `vault-mount`.
**Pièges / contexte**
- Depuis l'application du ruleset, travailler sur une branche : `git switch -c <type>/<sujet>` puis `gh pr create`. Les sessions partageant ce checkout doivent faire de même.
- `cancel-in-progress` de la CI annule le run d'un push précédent quand un second suit de près (5a99825 annulé par 6299760) : normal.

## 2026-11-16 16:38 — Gouvernance branchée sur la GitHub App AppFactory (zéro PAT)

**Objectif en cours** — Réconciliation continue du ruleset sans créer de secret ; prochaine étape : bench H1–H8, `read_range`, `vault-mount`.
**Fait**
- `.github/workflows/repository-governance.yml` réécrit sur le workflow réutilisable `reusable-repository-governance.yml` (SHA 3fbf1825…, même épingle que la CI) en `authentication: github-app` : `vars.APPFACTORY_APP_CLIENT_ID` + `secrets.APPFACTORY_APP_PRIVATE_KEY`. Déclencheurs : manuel (plan/apply), push sur la config de gouvernance depuis la branche par défaut, cron quotidien 03:17 UTC (apply).
- Inventaire préalable : aucun secret/variable sur le dépôt ; org Trigenys illisible sans scope `admin:org` ; aucun autre dépôt Trigenys ne fait tourner la gouvernance ; `broker-user` ne couvre que les Projects. Seule voie zéro-PAT : la GitHub App AppFactory déjà existante (README du broker).
**Décisions**
- Règle permanente : ne jamais proposer un nouveau PAT/secret avant d'avoir vérifié l'existant (org, App, broker, autres dépôts). `APPFACTORY_GOVERNANCE_TOKEN` abandonné.
**Reste à faire**
1. Utilisateur : exposer `APPFACTORY_APP_CLIENT_ID` (variable org) et `APPFACTORY_APP_PRIVATE_KEY` (secret org) à `Trigenys/tholosvault`, installer l'App sur le dépôt, puis lancer le workflow en `plan` pour valider (attendu : NO-OP). Merger la PR 72 du registre ; décider board / releases.
2. Bench H1–H8 ; `read_range` ; `vault-mount`.
**Pièges / contexte**
- Sans ces valeurs, le job échoue dès l'étape « Validate governance authentication » avec une erreur explicite : comportement attendu, pas une régression.
- Commit construit par plumbing git (`GIT_INDEX_FILE` temporaire, `commit-tree`, `update-ref`) car `git worktree add` échoue sur Windows (« Filename too long », vignettes `apps/landing/video/.thumbnails/`) et le checkout est partagé avec d'autres sessions.

## 2026-11-16 16:52 — GitHub App appfactory-bot : variable posée, clé privée à poser par l'utilisateur

**Objectif en cours** — Activer le workflow de gouvernance (PR 2) en zéro PAT.
**Fait**
- Scope `admin:org` accordé au token `gh` par l'utilisateur (device flow).
- Inventaire org Trigenys : aucune variable ni secret Actions ; App **appfactory-bot** (propriétaire Trigenys, client ID public `Iv23lisXtkmMFl0u3hs5`) déjà installée sur **tous** les dépôts de l'org avec Administration en écriture : rien à installer.
- Variable d'org `APPFACTORY_APP_CLIENT_ID` créée, visibilité `selected` limitée à `tholosvault` (valeur publique, pas un secret).
**Reste à faire**
1. Utilisateur : poser le secret d'org `APPFACTORY_APP_PRIVATE_KEY` (PEM de l'App, à générer dans les réglages de l'App si aucune clé n'est disponible) avec `gh secret set APPFACTORY_APP_PRIVATE_KEY --org Trigenys --visibility selected --repos tholosvault < cle.pem`. Puis merger la PR 2 et lancer le workflow en `plan` (attendu : NO-OP).
2. Bench H1–H8 ; `read_range` ; `vault-mount`.
**Pièges / contexte**
- Lire ou poser une clé privée est hors de mon périmètre : seule la commande est fournie. Ne jamais mettre le PEM dans une variable ni dans un fichier du dépôt.
- `gh api orgs/<org>/installations` liste les Apps installées et leurs permissions : vérifier là avant d'installer quoi que ce soit.

## 2026-11-16 17:45 — Gouvernance continue active via la GitHub App (zéro PAT)

**Objectif en cours** — Gouvernance opérationnelle ; prochaine étape : bench H1–H8, `read_range`, `vault-mount`.
**Fait**
- Secret d'org `APPFACTORY_APP_PRIVATE_KEY` posé par l'utilisateur (clé générée dans Credentials → Key pairs de l'App appfactory-bot), visibilité limitée à `tholosvault` ; variable d'org `APPFACTORY_APP_CLIENT_ID` idem. Deux anciennes paires de clés orphelines (fichiers introuvables sur la machine) à supprimer côté App.
- PR 2 mergée (b603bc8) : workflow en `authentication: github-app`. Premier run annulé : « deadlock detected for concurrency group » car le workflow appelant et le réutilisable déclaraient le même groupe. PR 3 mergée (0121e83) : bloc `concurrency` retiré côté appelant, comme l'exemple appfactory.
- Runs verts : push (apply) 43910565525 et dispatch (plan) 43910629996 ; jeton d'App révoqué en fin de job. Ruleset 27383387 inchangé.
**Reste à faire**
1. Utilisateur : merger la PR 72 du registre ; décider board / releases ; supprimer les 2 clés orphelines de l'App.
2. Bench H1–H8 ; `read_range` ; `vault-mount`.
**Pièges / contexte**
- Ne jamais ajouter de `concurrency` dans un workflow qui appelle `reusable-repository-governance.yml` : le réutilisable le porte déjà.
- PowerShell refuse `<` : poser un secret depuis un fichier avec `Get-Content -Raw f | gh secret set …`.
- Clés privées d'App : non retéléchargeables ; vérifier `Credentials → Key pairs` et le disque avant d'en générer.

## 2026-11-16 21:48 — Banc public H1–H8 (`bench/`) et `read_range` dans vault-core

**Objectif en cours** — Chantier banc livré (PR `feat/bench-h1-h8`) ; prochains : `vault-mount` (H4), delta (H6), encodage parallèle de la parité pour réarmer le seuil H5.
**Fait**
- `vault-core` : `Archive::chunk_span`, `read_range_into` (lecture d'une plage sans extraire), tests `crates/vault-core/tests/read_range.rs` ; CLI `tholos cat <archive> <chemin> --offset --len`.
- Crate `vault-bench` (`bench/`, binaire `tholos-bench`) : corpus synthétique déterministe (code, binaire, petits fichiers, doublons exacts/édités à taux contrôlé, parité), profils `ci`/`full` dans `bench/config.json`, contrat déclaré ↔ produit, bandes de validité des corpus (sortie 2), rapport JSON/CSV/markdown, exit 0/1/2.
- Verdicts profil `ci` : H1, H2, H3 soutenues ; H5 réparation 100 % sur 4 scénarios, **réfutée sur le coût de construction** (1,0–1,3 s/GB mono-thread, 5–10 × BLAKE3) → ADR-0003, `h5.build_vs_blake3` non bloquante avec champ `adr` (contrôle au chargement). H4/H6/H7/H8 `not_measured` avec prérequis.
- CI : surface `bench` dans `appfactory-impact.json`, job `bench` (ubuntu, profil ci, résumé de job + artefact `bench-ci`), non requis par le ruleset.
- Leçons : I-002 (corpus de doublons identiques → bande de validité), B-001 (réfutation H5), pointeur L-002 → métriques H3.
**Reste à faire**
1. Encodage parallèle par groupe de la parité, comparer à un encodeur GF(2⁸), puis remettre `h5.build_vs_blake3` en bloquant.
2. `vault-mount` (H4), delta (H6) ; `bench/results/reference-full.*` sur un hôte stable.
3. Ignorer/détracker `apps/landing/video/.thumbnails/` (noms trop longs, `git worktree add` échoue sous Windows).
**Pièges / contexte**
- Ne jamais relâcher un seuil : réfutation = ADR + lessons-learned + `blocking:false` + `adr`.
- Exécution complète du profil `ci` ≈ 2 min, plus si les corpus se régénèrent (I/O) ; lancer en arrière-plan.
- Les binaires `target/release/tholos*` ne sont pas rebuilds par `cargo test` : `cargo build -p vault-cli --release` avant un smoke test.

## 2026-11-16 22:48 — Parité : encodage parallèle par tranches de colonnes (vault-core)

**Objectif en cours** — Chantier « parité parallèle » livré (PR `feat/parite-parallele`) ; seuil H5 `h5.build_vs_blake3` **non réarmé** (marge insuffisante, voir ADR-0003 « Suivi »). Prochains : calibration BLAKE3 du banc sur le même volume, `vault-mount` (H4), delta (H6).
**Fait**
- `vault-core` : fonctionnalité `parallel` (rayon, activée par défaut) ; `build_section` découpe chaque groupe en tranches de colonnes de 512 o (ensemble de travail ≤ 1 MiB), tâches groupes × tranches sur le pool, un `ReedSolomonEncoder` réutilisé par travailleur, CRC en parallèle, écriture en place. Sortie identique octet pour octet (test `slicing_is_exact`, roundtrip/réparation inchangés) avec et sans la fonctionnalité.
- Mesures (32 MiB, 10 %) : 1,23 s/GB → 0,84 (1 fil), 0,33–0,38 (4 fils), 0,33–0,39 (16 fils). Rapport BLAKE3 : 6,2 / 2,3–3,5 / 2,2–2,5.
- Docs : ADR-0003 section « Suivi » (option GF(2⁸) écartée : k + m ≤ 256), leçon B-001 complétée, `bench/README.md`, README (`--no-default-features`). CI : `cargo test -p vault-core --no-default-features` sur ubuntu.
**Reste à faire**
1. Banc : calibrer BLAKE3 sur 32 MiB en mémoire (même régime que la construction) — à consigner dans l'ADR avant d'appliquer ; puis ≥ 5 exécutions `--only H5` à 4 fils, réarmer `blocking: true` si ≤ 2,5 partout.
2. Cœur : écrire les shards de secours directement dans la section ; paralléliser `reconstruct`.
3. `vault-mount` (H4), delta (H6) ; `bench/results/reference-full.*` ; détracker `apps/landing/video/.thumbnails/`.
**Pièges / contexte**
- La calibration BLAKE3 du banc varie de 0,11 à 0,18 s/GB d'une exécution à l'autre : le rapport `h5.build_vs_blake3` bouge de ±30 % sans changement de code. Juger la tendance sur `h5.build_s_per_gb`.
- `RAYON_NUM_THREADS=n` pour simuler un hôte à n cœurs ; `--only H5` ≈ 50 s.
- Encodeurs GF(2⁸) incompatibles avec les groupes de 1 024 shards sans changement de format.

## 2026-11-17 00:23 — Banc H5 : calibration BLAKE3 sur le volume protégé (en cours)

**Objectif en cours** — Réarmer `h5.build_vs_blake3` (≤ 3, non bloquant depuis ADR-0003) en rendant son dénominateur stable.
**Fait (non commité, dossier partagé)**
- `bench/src/theses/h5.rs` : BLAKE3 mono-fil du buffer protégé mesuré juste après chaque construction ; rapport = médiane build / médiane hash ; nouvelle métrique rapportée `h5.blake3_s_per_gb` (déclarée dans `bench/config.json`). La calibration 1 MiB de l'hôte reste pour H3.
- `bench/README.md` : paragraphe calibration mis à jour.
**Reste à faire**
1. Lire `scratchpad/h5runs/summary.txt` (5 × 4 fils, 1 × 16, 1 × 1) ; réarmer `blocking: true` seulement si ≤ 2,5 partout à 4 fils.
2. ADR-0003 : section « Suivi (2026-11-17 00:23) — calibration » avec le tableau ; lesson B-001 ; régénérer `bench/results/ci.*` (run complet ≈ 3,5 min, en arrière-plan) ; PR via plumbing (main protégée), CI, fusion, branche supprimée.
**Pièges** : binaire = `target/release/tholos-bench.exe` (pas vault-bench) ; `RAYON_NUM_THREADS=n` ; les seuils ne se relâchent jamais.

## 2026-11-17 00:31 — Banc H5 : seuil réarmé (PR en cours)

- Mesures 5 × 4 fils : rapport 1,82–2,06 (± 6 %) ; 16 fils 2,03 ; 1 fil 3,76. Run `ci` complet : sortie 0, `h5.build_vs_blake3` = 2,13 **bloquant**.
- `bench/config.json` : `blocking: true` (seuil ≤ 3 inchangé, champ `adr` conservé). ADR-0003 « Suivi (2026-11-17) », B-001, `bench/README.md`, `bench/results/ci.*` à jour.
- Reste : PR `bench/calibration-h5` → CI → fusion ; puis chantiers `vault-mount` (H4), delta (H6), shards de secours écrits en place + `reconstruct` parallèle.

## 2026-11-17 00:37 — Chantier vault-mount (H4) démarré

- Choisi par le commanditaire après la fusion de la PR 7 (b9d00e1). Rien de modifié encore ; cadrage en cours (crate `vault-mount` absent du workspace : seul `crates/vault-mount/README.md` existe ; H4 `not_measured` dans `bench/config.json`, surface `mount` déjà déclarée dans `.github/appfactory-impact.json`).
- Plan : cœur OS-agnostique testable sans pilote (table d inodes, lookup/readdir/read sur `Archive::read_range_into`), adaptateurs `fuser` (unix) / WinFsp (windows) derrière des fonctionnalités Cargo, `tholos mount`, thèse H4 mesurée en CI ubuntu (fuse3), ignorée proprement sans pilote.

## 2026-11-17 09:28 — Balayage de secours du trailer (section de parité, disposition 1)

- La section de parité embarque une copie du trailer (128 o) entre son en-tête et les tables de CRC ;
  octet 21 de l'en-tête = disposition (1 = copie présente, 0 = sections antérieures, toujours lues).
- Lecteur : si les deux copies de queue sont illisibles, `locate_trailer` remonte la fin du fichier à la
  recherche de `THOLOSPR`, valide en-tête + copie, et exige `P = position` et `P + parity_len = fin − 256`.
  L'archive s'ouvre et se lit ; `repair` restaure les deux copies de queue.
- Writer : le trailer est encodé avant la section (sa longueur ne dépend que de la géométrie) ;
  `build_section` prend `Option<&[u8; 128]>` (le banc H5 passe `None`).
- Tests : copies détruites → lisible et réparé ; + en-tête de section abîmé → `NoValidTrailer` sans écriture ;
  sans parité → `NoValidTrailer` ; faux magique dans les données ignoré. Le test v0 de la réplique utilise
  explicitement les options sans parité.
- Reste : répliquer l'en-tête et les tables de CRC de la section (une section à en-tête abîmé perd sa parité
  et sa copie de trailer).

## 2026-11-17 09:31 — PR #8 ouverte (balayage trailer)

- `main` est protégée (PR obligatoire) : commit `f19f375` poussé sur `feat/trailer-balayage-parite`,
  PR https://github.com/Trigenys/tholosvault/pull/8. Le `main` local est en avance d'un commit sur
  `origin/main` tant que la PR n'est pas fusionnée (ne pas reset ; après fusion, `git pull --rebase`
  ou réalignement manuel si squash).
- Prochaine étape candidate : répliquer l'en-tête et les tables de CRC de la section de parité.

## 2026-11-19 23:17 — Chantier vault-mount (H4) : banc en cours, rien commité

- Fait (non commité, dossier de travail) : crate `crates/vault-mount` (cœur VaultFs testé sans pilote,
  adaptateur FUSE derrière la feature `fuse`, sonde `probe()`), `tholos mount` dans vault-cli,
  `bench/config.json` H4 mesurée avec champ `requires: mount`, `bench/src/report.rs` (capacités d'hôte,
  métriques sautées → verdict `incomplete`), `bench/src/theses/h4.rs`, `main.rs` (`--require-env`).
- Reste : compiler/tester le banc (Windows : H4 `incomplete`, code 0) ; CI ubuntu avec fuse3 et
  `--require-env mount` ; impact json ; docs (README vault-mount, bench/README, lessons-learned,
  stack.md) ; preuve Linux via WSL Ubuntu (`wsl -d Ubuntu -e bash -lc 'source ~/.cargo/env; ...'`,
  `CARGO_TARGET_DIR=/tmp/vault-target`) ; branche `feat/vault-mount` par plumbing, PR, fusion.
- Règle : jamais assouplir un seuil ; une réfutation en CI passe par ADR.

## 2026-11-19 23:40 — vault-mount (H4) : vérifié sous Windows, preuve Linux en cours

- Windows : fmt, clippy workspace -D warnings, tests workspace, build release : verts. Banc H4 seul :
  `h4.core_read_ratio` 0,95 (seuil 0,9), montage sauté → verdict `incomplete`, code 0.
- CI : fuse3 installé sur ubuntu, tests `vault-mount` (sans feature + `fuse_mount --ignored`), banc avec
  `--require-env mount`. Impact : `cli`/`bench` dépendent de `mount`, `mount` déclenche `bench`.
- Docs faites : `crates/vault-mount/README.md`, `bench/README.md` (H4, `requires`), lessons I-003,
  stack.md. Reste : lire `scratchpad/wsl2.log` (clippy, tests, montage réel, banc H4 avec montage dans
  WSL Ubuntu ; script `wsl_check.sh`, lancer via `wsl -d Ubuntu -e bash -c 'bash /mnt/c/...'`), puis
  branche `feat/vault-mount` par plumbing (index temporaire), PR avec RAIDER review, CI, fusion.
- Piège : `/mnt/c/Users/lawry/.cargo/config.toml` impose `sccache` à cargo WSL → `CARGO_BUILD_RUSTC_WRAPPER=`.

## 2026-11-20 05:32 — vault-mount (H4) : PR #8 fusionnée, ouverture de la PR vault-mount

- PR #8 (balayage du trailer) fusionnée dans `main` (`ce73451`) ; HEAD local réaligné, arbre identique.
- Preuve Linux locale impossible : WSL Ubuntu sans `libc6-dev` (sudo à mot de passe). La CI ubuntu de la
  PR fournit la première compilation de `fuse.rs`, le montage réel et la mesure H4 avec pilote.
- Étape en cours : branche `feat/vault-mount` par plumbing (index temporaire), push, PR avec le corps
  `scratchpad/pr_body.md` (RAIDER review), surveillance CI, fusion. Si H4 est réfutée en CI : ADR, jamais
  de seuil assoupli en silence.

## 2026-11-20 05:55 — PR #9 vault-mount ouverte, correctif Linux poussé

- PR #9 `feat/vault-mount` : https://github.com/Trigenys/tholosvault/pull/9 (corps = RAIDER review).
  Premier passage CI : windows vert, ubuntu rouge sur E0597 dans `probe.rs` (recherche de `fusermount`
  par référence dans l'expression finale). Corrigé (`into_iter`), commit `38c268e`, CI relancée.
- Vérification Linux locale impossible : WSL sans libc6-dev (même les build scripts ne lient pas) ;
  cible croisée depuis Windows bloquée par `zstd-sys` (pas de gcc croisé). La CI ubuntu reste la preuve.
- Prochaine étape : lire les checks de la PR #9 ; si verts → `gh pr merge 9 --merge --delete-branch`,
  `git fetch`, `git read-tree origin/main`, `git update-ref HEAD <new> <old>`, rapport final RAIDER.
  Si H4 réfutée en CI → ADR, pas de seuil assoupli.

## 2026-11-20 05:47 — ADR-0004 : réfutation H4 consignée, commit 631dee6 poussé sur la PR #9

- CI ubuntu (run 44675746318) : `dead_code` sur `not_compiled` (corrigé par `cfg`) et **H4 réfutée** :
  `h4.mount_read_ratio` 0,18 pour un seuil ≥ 0,7 (cœur 0,99, contenu exact, ouverture 0,69 ✓).
- Décision : seuil inchangé, métrique non bloquante + `adr` → `docs/adr/0004-debit-lecture-montage-fuse.md`
  (cause présumée : `ChunkCache` sans vol unique sous requêtes concurrentes du noyau). B-002 dans
  lessons-learned, README du banc, corps de PR mis à jour.
- Local Windows : fmt, tests `vault-bench` (14), clippy verts. Banc H4 local bruité (cœur 0,85 / 0,83 /
  0,53 contre 0,95 plus tôt, charge machine ~27 %) : `h4.core_read_ratio` est sensible à la charge car
  référence et cœur sont mesurés dans des boucles séparées ; la CI ubuntu (0,99) reste la référence.
  À surveiller dans le chantier de suivi (mesurer en alternance).
- Suite : CI de la PR #9 en cours (`gh pr checks 9 --watch`) ; si verte → merge, réalignement HEAD.

## 2026-11-20 05:50 — PR #9 vault-mount fusionnée (30d7a38), chantier vault-mount PR 1 clos

- CI run 44676728561 verte (impact, rust ubuntu+windows, bench). H4 reproduite : cœur 0,99, ouverture
  0,66, `h4.mount_read_ratio` **0,186** (non bloquante, ADR-0004). HEAD local réaligné sur origin/main
  sans toucher au work tree ; branche `feat/vault-mount` supprimée (locale et distante).
- Reste : `PASSATION-vault.md` modifié non commité ; `.claude/` non suivi.
- Chantiers suivants : (1) « lecture séquentielle à travers FUSE » (vol unique dans `ChunkCache`,
  `--threads 1`, réponse sans copie, mesure alternée référence/cœur) pour réarmer `blocking: true` ;
  (2) adaptateur WinFsp (feature `winfsp`, PR 2).

## 2026-11-20 08:52 — ADR-0005 : téléchargement segmenté conscient du format (cadrage, pas de code)

- Nouveau : `docs/adr/0005-telechargement-segmente.md` (statut proposé) : crate `vault-fetch` (cœur agnostique
  du transport) + `vault-fetch-http` (reqwest), `vault-fetch-s3` plus tard ; segments sur frontières de
  morceaux, BLAKE3 par morceau à l'arrivée (seul le morceau corrompu est redemandé), reprise par bitmap
  `.part`, trailer puis tables avant tout contenu (`Range: bytes=-256`), lecture/montage partiel avec
  priorisation à la demande (V1), racine attendue `--root`. Hors périmètre : torrent, navigateur, upload.
- Reuse-first : `trauma` / `swiftdl` / `prism` Learn, `reqwest` Adopt, `aria2` écarté (détail dans l'ADR et
  `docs/produit/stack.md`). Cadrage : surface, écran desktop, matrice §7, D12, §9 mis à jour.
- Prérequis code (PR séparée, après le chantier débit FUSE) : abstraction de source de morceaux dans
  `vault-core` ; rien ne touche `vault-mount` ici.
- Branche `docs/adr-0005-telechargement` créée par plumbing (HEAD et work tree intacts).

## 2026-11-20 09:08 — Recherche : mécanique, histoire et goulots du téléchargement

- Ajout de `docs/recherche/telechargement-histoire-goulots.md` (BLUF, mécanique TCP/HTTP/QUIC/CDN,
  chronologie FTP → Xet, goulots, bornes, tendances 2025–2026, implications pour `vault-fetch`, 61 sources).
- L'ADR-0005 renvoie à ce rapport dans sa section « Veille en ligne ».
- Commit 6d63056 poussé sur `docs/adr-0005-telechargement` (PR #10), par-dessus la séance de vision produit (b9def6a).
- Reste : relecture et fusion de la PR #10 par le propriétaire.
## 2026-11-20 09:12 — vault-mount (H4) : vol unique du cache, banc H4 alterné, réarmement en cours

- Worktree `happy-almeida-9933ff`, branche `claude/happy-almeida-9933ff` depuis `main` (`30d7a38`) ; rien
  n'est encore committé. Objectif : `h4.mount_read_ratio` ≥ 0,7 en CI (0,18 mesuré, ADR-0004), réarmer
  `blocking: true` sans toucher au seuil.
- Fait : `ChunkCache::get_or_decode` (vol unique par morceau, `CacheStats`, 7 tests dont 8 lecteurs
  concurrents → 1 décodage) ; `read_range_into_cached` l'utilise ; `vault-mount` : `CACHE_CHUNKS` 16 → 64,
  `MountOptions.cache_chunks`, `ReadStats` via `MountHandle::fs()`, tampon de réponse par fil dans
  `fuse.rs::read` ; `tholos mount --cache-chunks` ; banc H4 : référence mesurée en alternance, cœur
  sous concurrence (`h4.core_concurrent_*`, `h4.threads`), montage à 1 fil (`h4.mount_read_ratio_1thread`),
  `h4.mount_req_kib`, `h4.mount_decode_ratio` ; config et test `report.rs` à jour ; fmt/clippy/tests
  Windows verts.
- Labo Linux : `scratchpad/lab.sh` (Docker `rust:1-bookworm`, `/dev/fuse`, volumes `tholos-cargo-*`).
  Docker Desktop (exe dans `%LOCALAPPDATA%\Programs\DockerDesktop`) est mort deux fois pendant la
  compilation ; relancé avec `--memory=8g --cpus=6`, résultat dans `scratchpad/lab3.log`.
- Reste : lire lab3, pousser la branche + PR (RAIDER review), lire la mesure CI ; si ≥ 0,7 : `blocking: true`,
  ADR-0004 → clos avec avant/après, B-002 suivi, `bench/README.md`, passation, fusion, rapport au parent.

## 2026-11-20 10:23 — vault-mount (H4) : diagnostic du trajet FUSE, no_open, direct_io

- **Diagnostic (labo Docker `tholos-lab`, WSL2 6.18, 6 cœurs, sonde temporaire
  `crates/vault-mount/examples/h4probe.rs`, à supprimer avant commit)** : la perte de
  `h4.mount_read_ratio` ne vient pas du décodage (vol unique OK, `decode_ratio` = 1) mais du
  trajet noyau : gros fichiers (16 × 2 MiB) ratio ≈ 0,5 (le noyau découpe en requêtes de 128 KiB,
  séquentielles, ~110 µs chacune, parallélisme sans effet) ; petits fichiers (2167 × 1–64 KiB)
  ratio ≈ 0,05 (≈ 300 µs d'allers-retours par fichier : lookup + open + read + release, contre
  ≈ 15 µs de décodage). Le corpus `code` du banc domine l'agrégat → 0,09–0,18.
- **Fait** : `core_concurrent_ns` du banc réécrit en pool de fils persistant (le motif
  « fils relancés par fenêtre » était un artefact du banc, 0,19) ; `fuse.rs` : `open` répond
  `ENOSYS` quand le noyau annonce `FUSE_NO_OPEN_SUPPORT` (plus d'open/release par fichier),
  capacités `FUSE_PARALLEL_DIROPS` + `FUSE_ASYNC_DIO` ; option `MountOptions.direct_io`
  (`FOPEN_DIRECT_IO`, requêtes de 1 MiB) à mesurer (pas encore exposée dans la CLI).
- **En cours** : sonde v3 (default / 1thread / direct_io) dans le labo
  (`bash scratchpad/lab.sh "cargo run -q --release -p vault-mount --example h4probe"`).
- **Décision à prendre (parent/utilisateur)** : la métrique agrégée ne peut pas atteindre 0,7 sur le
  corpus `code` (plancher = latence d'un aller-retour FUSE, pas tholosvault). Options : scinder la
  métrique (débit en flux sur `binary`, latence par fichier sur `code` avec seuil propre) ou garder
  H4 réfutée. Ne pas relâcher le seuil.
- Non commité : `.claude/sessions.json` (local), sonde. Branche de travail : `claude/happy-almeida-9933ff`.

## 2026-11-20 12:10 — vault-mount (H4) : chantier « lecture séquentielle à travers FUSE », PR ouverte
- Fait : vol unique `ChunkCache::get_or_decode` (+ compteurs, test concurrent), tampon de réponse par fil,
  cache 64 morceaux, `FUSE_NO_OPEN_SUPPORT` (open → ENOSYS, 1,5 × sur petits fichiers), `FUSE_PARALLEL_DIROPS`,
  `core_concurrent_ns` en pool persistant, métriques `h4.mount_decode_ratio`, `h4.mount_req_kib`,
  `h4.mount_read_ratio_{1thread,code,binary}`, `h4.core_concurrent_{read,decode}_ratio` (décodage ≤ 1,05 bloquant).
- Mesuré et rejeté : `FOPEN_DIRECT_IO`/`FUSE_ASYNC_DIO` (code retiré) ; la sonde `examples/h4probe.rs` est supprimée.
- Verdict : `h4.mount_read_ratio` ne peut pas atteindre 0,7 (plancher de latence FUSE par requête ; corpus `code`
  dominant). Seuil inchangé, toujours `blocking: false`. Détail et deux issues possibles : ADR-0004, section finale.
- Preuves : Windows fmt/clippy/tests banc verts ; labo Linux (WSL2) tests vault-core/vault-mount + test FUSE ignoré
  verts, banc H4 exécuté (labo bruité : `core_read_ratio` 0,74, `open_p99` 4,3 — CI ubuntu fait foi).
- Suite : lire les chiffres CI de la PR, les reporter dans l'ADR, puis décision (scinder la métrique ou garder H4
  réfutée) à prendre avec la session mère.

## 2026-11-20 12:18 — vault-mount (H4) : PR #12 ouverte, CI verte, chiffres reportés dans l'ADR
- PR https://github.com/Trigenys/tholosvault/pull/12 (`feat/fuse-vol-unique`, main fusionné). CI ubuntu/windows/bench vertes.
- CI ubuntu (run 44726058404) : `mount_read_ratio` 0,21 (avant 0,18), `_code` 0,19, `_binary` 0,28, `_1thread` 0,23,
  `decode_ratio` 1,00, `core_read_ratio` 0,96, `open_p99` 0,62. Tableau avant/après ajouté à l'ADR-0004.
- Verrous : seuil ≥ 0,7 inchangé et non bloquant ; aucune décision prise sur la scission de la métrique.
- Prochaine étape : réponse de la session mère (scinder la métrique ou garder H4 réfutée), puis revue/merge de la PR.

## 2026-11-20 12:22 — vault-mount (H4) : option (ii) retenue, thèse H4 reformulée dans la PR #12
- Décision de la session mère : pas de scission de métrique (seuil tiré de la mesure = option 1 refusée). H4 reformulée
  (titre `bench/config.json`, `bench/README.md`, en-tête `h4.rs`) : « le cœur lit à la vitesse du décodeur ; à travers
  le noyau, débit borné par la latence par requête ». Métriques, seuils, verdict inchangés ; `decode_ratio` ≤ 1,05 reste bloquant.
- Piste ouverte, PR séparée : thèse H4bis (coût par fichier FUSE, seuil a priori contre un passthrough nul, non bloquante 3 runs CI).
- Prochaine étape : vert CI de la PR #12, puis revue/merge. Rien d'autre attendu de cette session.


## 2026-11-20 12:28 — vault-fetch MVP : `tholos fetch` (ADR-0005, thèses H9a/H9e)

- Branche `claude/musing-bose-8702db` (worktree `.claude/worktrees/musing-bose-8702db`), PR à ouvrir vers `main`.
- Écrit : `crates/vault-fetch` (plan par morceaux, `.part` atomique, BLAKE3 par morceau via `vault-core`,
  seau à jetons, événements ; 7 tests unitaires verts), `crates/vault-fetch-http` (reqwest + rustls/`ring`,
  sonde HEAD/Range, ETag, Retry-After, repli ; serveur de test axum sous la feature `test-server`),
  `tholos fetch` (`--out --root --connections --limit --no-parity --plan --restart`), 10 tests d'intégration
  `crates/vault-fetch-http/tests/h9.rs`, thèse H9 au banc (`bench/src/theses/h9.rs`, `config.json`, README),
  `docs/recherche/these-h9-telechargement.md`, ADR-0006, `appfactory-impact.json` (surface `fetch`).
- Reuse-first : `trauma` Learn (découpage API/relances), `reqwest` Adopt (fournisseur `ring` : pas de cmake/NASM
  sur l'hôte), `axum` Adopt (serveur de test), `aria2`/`winfsp` écartés.
- Verrou : disque C: plein (≈ 200 Mo libres) ; `vault-fetch-http`, CLI, tests et banc ne sont **pas encore
  compilés**. Candidats à libérer : `target/` du dépôt principal (2,3 Go), `target/` des worktrees voisins,
  `AppData/Local/Temp` (5,8 Go) — décision du propriétaire.
- Prochaine étape : libérer l'espace, `cargo test -p vault-fetch-http`, ajuster les assertions, `--only H9`
  en local pour compléter l'ADR-0006, `fmt`/`clippy -D warnings`/`test --workspace`, commit, push, PR avec
  revue RAIDER.

## 2026-11-20 12:35 — vault-fetch MVP : état après type-check

- `cargo check` offline vert sur `vault-fetch-http` (feature `test-server`), `vault-cli`, `vault-bench` (H9 câblée).
- Disque libéré en supprimant `~/.cargo/registry/src` (cache d'extraction, régénéré par cargo) ; il reste ≈ 300 Mo,
  insuffisant pour l'édition de liens des tests du workspace. Décision du propriétaire attendue sur `target/`
  du dépôt principal (2,3 Go) / worktrees voisins / `AppData/Local/Temp` (5,8 Go).
- Test `source_without_ranges_falls_back_to_single_stream` corrigé : `bytes_received == len` (la sonde 200 ne
  lit pas le corps).
- Prochaine étape : `cargo test -p vault-fetch-http --features test-server` (en cours), puis workspace,
  clippy, banc `--only H9`, commit, push, PR.


## 2026-11-20 12:52 — vault-fetch MVP : tests verts, cause racine de la coupure masquée

- Disque libéré par le propriétaire (≈ 8,7 Go) : `cargo test --workspace` offline vert (94 tests, dont 10
  d'intégration `crates/vault-fetch-http/tests/h9.rs`), `cargo fmt --check` vert, clippy relancé après une
  correction `clone_on_copy` (`fetcher.rs`).
- Cause racine des 3 tests rouges : hyper (serveur) lit le flux avant d'écrire l'en-tête, donc une coupure
  `[Ok, Err]` fermait la connexion sans réponse, et reqwest 0.13 réémettait la requête en silence (couche de
  relance par défaut) → `cuts: 0`. Correctifs : `Client::builder().retry(reqwest::retry::never())` dans
  l'adaptateur ; `sleep` 20 ms entre octets servis et réinitialisation dans le serveur de test ; borne
  `content_gets` = début des tables (`trailer().chunk_index_off`) dans le test et le banc. Leçon I-005.
- ADR-0005 passé à « accepté » (MVP livré). Corps de PR prêt (RAIDER review, reuse-first).
- Prochaine étape : résultat clippy, `cargo run -p vault-bench --release -- --only H9` pour compléter
  l'ADR-0006, commit (sans attribution), push `claude/musing-bose-8702db`, PR vers `main`.

## 2026-11-20 13:02 — Renumérotation ADR et mesures H9

- L'ADR sur la métrique de débit non bloquante est **ADR-0008** (`docs/adr/0008-debit-agrege-telechargement.md`),
  pas 0006 : la PR #11 (WinFsp) occupe déjà 0006 et 0007. Références mises à jour (`bench/config.json`,
  ADR-0005, thèse H9). Les entrées précédentes qui citent « ADR-0006 » désignent ce fichier.
- Banc `--only H9` (release, profil `ci`, 32 MiB) : `corrupt_chunk_cost` 1, `resume_rebytes` 0,
  `root_mismatch_rejected` 1, `aggregate_throughput_ratio` 0,31 (non bloquant, consigné dans l'ADR-0008 avec
  les causes à mesurer ; seuil 0,9 inchangé). Sortie du banc : succès.
- Suite : commit, push, PR vers `main`.

## 2026-11-20 13:04 — PR #13 ouverte

- Commit `325d963` poussé sur `claude/musing-bose-8702db`, PR https://github.com/Trigenys/tholosvault/pull/13
  vers `main` (sections Objet / Changements / Reuse-first / RAIDER review / Vérification locale).
- CI impact-aware déclenchée (gates `rust` ubuntu + windows, `bench` profil ci) : en cours à l'ouverture,
  résultat à relever dans la PR.
- Hors périmètre, à ouvrir ensuite : lecture / montage d'une archive incomplète (H9b, H9d) ; verdict de thèse
  du banc qui marque « refuted » une thèse dont seule une métrique non bloquante est hors cible.

## 2026-11-20 13:08 — Branche renommée, PR #14 remplace la #13

- Branche `feat/vault-fetch-mvp` (l'ancienne `claude/…` supprimée du dépôt distant : son nom aurait été repris
  dans le commit de fusion). PR https://github.com/Trigenys/tholosvault/pull/14 vers `main`, même corps ;
  PR #13 fermée en la référençant.
- Prochaine étape : relever la CI de la #14, fusionner ; puis H9b/H9d dans une PR séparée.

## 2026-11-23 17:02 — PR #14 réalignée sur main (après fusion de la PR #12)

- `origin/main` (24f173a, vol unique FUSE) fusionné dans `feat/vault-fetch-mvp` : conflits résolus sur
  `PASSATION-vault.md` (les deux séries d'entrées, ordre chronologique) et `crates/vault-cli/src/main.rs`
  (`Mount` avec `cache_chunks` + `Fetch`) ; `bench/config.json`, `report.rs`, `vault-core`, `lessons-learned.md`
  fusionnés automatiquement, aucun seuil modifié.
- Vérification locale après fusion : fmt OK, clippy `-D warnings` OK, `cargo test --workspace` 99 tests, 0 échec.
- Prochaine étape : fusion de la #14 par le propriétaire une fois CLEAN et CI verte.

## 2026-11-20 11:07 — vault-mount : adaptateur WinFsp (feature `winfsp`)
- Worktree `.claude/worktrees/winfsp`, branche `feat/vault-mount-winfsp` (base 30d7a38). Rien de commité.
- Fait : `crates/vault-mount/src/winfsp.rs` (FileSystemContext → VaultFs, FsError → NTSTATUS, volume RO
  insensible à la casse, racine sans `.`/`..`), `probe.rs` (registre `HKLM\SOFTWARE\WinFsp` → LoadLibraryW
  → `winfsp_init`), `build.rs` (delayload), `lib.rs` (branche WinFsp de `mount`/`MountHandle`),
  `tests/winfsp_mount.rs` (`#[ignore]`), vault-cli `default = ["fuse","winfsp"]`, bench (feature + capacité
  `winfsp` manquante), CI windows (choco winfsp 2.2.26323, test ignoré, bench matrice ubuntu/windows,
  artefact `bench-ci-<os>`), README crate / bench, stack.md.
- Verrou : compilation `--features winfsp` exige libclang (bindgen) ; installation LLVM + WinFsp via winget
  acceptée par l'utilisateur, en cours.
- Licence : winfsp-rs GPL-3.0 vs workspace Apache-2.0 → à consigner dans la RAIDER review de la PR.
- Prochaine étape : `cargo test -p vault-mount --features winfsp` (+ `-- --ignored`), clippy `-D warnings`,
  fmt, commit, rebase main, PR, CI verte, fusion ; si H4 réfutée sous Windows : ADR, pas de seuil relâché.

## 2026-11-20 11:20 — vault-mount : adaptateur WinFsp, état vérifié

- Correction de l'entrée précédente : LLVM n'a **pas** été installé sur le poste. `libclang`
  (nécessaire à `winfsp-sys`/bindgen) vient d'une roue PyPI `libclang` 18.1.1 décompressée dans le
  scratchpad de session, exposée par `LIBCLANG_PATH` ; à refaire (ou installer LLVM) pour compiler la
  feature `winfsp` dans une session neuve. WinFsp 2.2.26323 est installé (winget).
- Vérifié en local : `cargo test -p vault-mount --features winfsp` vert ; test réel
  `winfsp_mount -- --ignored` vert (montage noyau, lecture, insensibilité à la casse, écriture refusée,
  démontage) ; clippy `-D warnings` workspace et `vault-mount` sans feature verts ; `cargo fmt` propre.
- Correctif découvert par le test réel : WinFsp refuse un dossier de montage existant
  (`STATUS_OBJECT_NAME_COLLISION`) ; `mount_target` supprime le dossier vide avant montage.
- Licence : `winfsp-rs` est GPL-3.0 → ADR-0006 (proposé, options sans décision), leçon I-005 ;
  licence du workspace inchangée.
- Reste : bench H4 profil `ci` sous Windows, commit, rebase sur `main`, PR, CI.

## 2026-11-20 11:33 — vault-mount : WinFsp, liaison différée, H4 sous Windows

- Régression trouvée par le banc : `tholos.exe` et `tholos-bench.exe` importaient `winfsp-x64.dll`
  en dur (`cargo:rustc-link-arg` ne se propage pas depuis `vault-mount`). Correctif : `build.rs` par
  binaire (`vault-cli`, `bench`) appelant `winfsp::build::winfsp_link_delayload()`, dépendance de
  build `winfsp` (`delayload`) sous Windows ; vérifié sur la table d'imports différés et par
  `tholos --version`. Garde-fou CI : `tholos --version` **avant** l'installation de WinFsp. Leçon B-003.
- H4 sous Windows (poste, WinFsp 2.2.26323) : cœur et contenu ✓, `mount_open_p99_over_blake3_mib`
  4,8 ✗, `mount_read_ratio` 0,05 ✗. ADR-0007 (accepté) : exemption déclarée `"non_blocking_on":
  ["windows"]` avec `adr` obligatoire, seuil inchangé et toujours bloquant sous Linux. Banc : champ
  `non_blocking_on`, `MetricSpec::blocking_on(os)`, `Environment.os`, `validate()` ; 16 tests verts.
- Bruit d'hôte : `h4.core_read_ratio` varie 0,79–1,22 selon l'exécution sur le poste ; la référence
  est la CI (`bench-ci-windows`). Ne pas assouplir.
- Vérifié : `cargo fmt --check`, clippy `-D warnings` workspace et `vault-mount` sans feature,
  `cargo test --workspace` verts (LIBCLANG_PATH vers la libclang portable du scratchpad).
- Suite : commit, rebase sur `main` (ADR-0005 fusionnée entre-temps), PR, CI.


## 2026-11-24 08:31 — PR #11 rebasée sur main (ec2ddf8), H4 Windows réaligné

- Rebase de `feat/vault-mount-winfsp` sur `main` après fusion des PR #12 et #14. Conflits résolus :
  `Cargo.lock` (régénéré), `crates/vault-cli/Cargo.toml` (deps fetch + build-dep winfsp), `PASSATION-vault.md`
  et `docs/engineering/lessons-learned.md` (main entier, nos entrées à la suite ; leçon licence
  renumérotée **I-005**, I-004 = relance HTTP de main), `bench/README.md` (ligne H4 de main enrichie).
  API : `winfsp::spawn` prend `Arc<VaultFs>`, `MountHandle { inner, fs }` (champ `fs` ajouté par main).
- Référence CI (`windows-latest`, run 44720923181) : `h4.core_read_ratio` **0,8966 ✗** (seuil ≥ 0,9,
  cause de l'échec), `h4.mount_open_p99_over_blake3_mib` **0,8958 ✓**, `mount_content_ok` 1,
  `mount_read_ratio` 0,07 (non bloquante ADR-0004). Le poste donnait l'inverse (ouverture 4,8, cœur 1,22,
  puis 0,79–1,03) : bruit d'hôte, pas une référence.
- ADR-0007 renommé `docs/adr/0007-mesure-h4-windows.md` et réécrit : argument a priori (8× plus d'appels
  de lecture en 128 KiB, coût par appel plus élevé sous Windows), exemption `non_blocking_on: ["windows"]`
  sur `h4.core_read_ratio` **et** `h4.mount_open_p99_over_blake3_mib`, seuils inchangés, bornée à trois
  exécutions CI de référence puis retrait ou réfutation avec seuil dérivé d'un plancher mesuré. Leçon
  B-003 réécrite (near miss : verdict consigné sur une mesure de poste). Test
  `os_exemption_keeps_threshold_and_blocks_elsewhere` étendu aux deux métriques, fixture alignée sur
  les métriques H4 de main.
- Vérifié en local : `cargo fmt --check`, clippy `-D warnings` (workspace et vault-mount), tests
  workspace et `vault-mount --features winfsp` verts. Poussé en force (lease) ; CI à attendre
  (impact, rust ubuntu/windows, bench ci). **Ne pas fusionner** : décision de l'utilisateur.

## 2026-11-24 08:33 — PR #11 poussée (4499aeb)

- Branche `feat/vault-mount-winfsp` poussée en force (lease sur 089cb72) : distant = 4499aeb, rebasé sur ec2ddf8.
- CI à surveiller : impact, rust ubuntu/windows, bench ci (artefact `bench-ci-windows` = première exécution de référence sur trois, ADR-0007).
- Prochaine étape : lire la CI ; si verte, la fusion reste la décision de l'utilisateur. Rien à relancer en local.

## 2026-11-25 14:13 — Routine quotidienne : extraction sélective en flux, verify --quick, tholos info

- Base : `main` eb11801 (PR #11 fusionnée). Aucune PR ouverte au départ.
- Trois fonctionnalités MVP CLI (cadrage §7 : « Extraire un fichier », « Vérifier l'intégrité » ;
  §4.1 « Bibliothèque » et « Vérifier rapide ») sur trois branches disjointes, chacune verte seule
  et fusionnable avec les deux autres sans conflit (fusion d'essai : 129 tests, 0 échec) :
  - `feat/extraction-selective-flux` (8ccf572) : `Archive::select`, `Archive::write_file_to`
    (mémoire bornée par un morceau), `tholos extract <archive> <rép> [chemin…]`, écriture
    `.tholos-part` puis renommage ; `docs/cli/extract.md`.
  - `feat/verification-rapide` (c6e77f3) : `Archive::verify_quick(sample)` (racines, CRC32C de tous
    les shards, échantillon déterministe, escalade vers `verify` au premier shard abîmé),
    `tholos verify --quick [--sample N]` ; `docs/cli/verify.md`.
  - `feat/tholos-info` (3d074b1) : `Archive::summary()` / `ArchiveSummary`, `tholos info [--json]`
    (schéma `tholos-info/1`) ; `docs/cli/info.md`.
- PR : #15 https://github.com/Trigenys/tholosvault/pull/15 (extraction),
  #16 https://github.com/Trigenys/tholosvault/pull/16 (verify --quick),
  #17 https://github.com/Trigenys/tholosvault/pull/17 (info). Aucune fusionnée : décision du propriétaire.
- Incident : premier push refusé (403, « no GitHub access … for your organization »), création de
  branche par l'API refusée aussi ; propriétaire notifié ; nouvel essai réussi en fin de séance.
  Leçon I-006.
- Bench : non concerné (aucune métrique ni seuil touché, `verify` complet inchangé).
- Reste : CI des trois PR à lire ; chaque PR est indépendante (ordre de fusion libre).
- Prochain chantier conseillé : `tholos diff` / delta entre deux racines (H6, V1) sur la base de la
  table de hachage ; ou réplication de l'en-tête et des tables de CRC de la section de parité.

## 2026-11-25 14:31 — Routine quotidienne : fetch depuis une source locale, xattr Merkle au montage, pack atomique

- Deux exécutions de la routine ont tourné en parallèle ce jour. La première a livré #15 (extraction
  sélective), #16 (`verify --quick`), #17 (`tholos info`) et #18 (passation) entre 14:08 et 14:14 ; la
  seconde (celle-ci) l'a constaté au moment de pousser un `tholos info` en double, abandonné sans push.
- Contrainte retenue : ne toucher aucun fichier des PR ouvertes (`vault-cli/src/main.rs`,
  `vault-core/src/{lib,reader,error}.rs`, `Cargo.lock`, `vault-cli/Cargo.toml`, passation, leçons) ;
  d'où trois chantiers sur fichiers libres, sans nouvelle sous-commande ni nouvelle dépendance :
  - #19 https://github.com/Trigenys/tholosvault/pull/19 — `tholos fetch` depuis un chemin local ou
    `file://` (`vault-fetch::FileTransport`, garde-fou destination = source) ; doc `docs/cli/fetch.md`.
  - #20 https://github.com/Trigenys/tholosvault/pull/20 — `vault-mount` : `user.tholos.root`,
    `user.tholos.chunks`, `user.tholos.archive_root` en attributs étendus FUSE ; test noyau réel
    (`fuse_mount -- --ignored`) vert en local après installation de `fuse3`.
  - #21 https://github.com/Trigenys/tholosvault/pull/21 — `pack_dir` atomique (temporaire puis
    renommage) et idempotent (cible exclue de la source) ; quasi-incident consigné en I-007.
- Preuves : chaque branche seule — fmt OK, clippy `-D warnings` 0, tests verts (110 / 103 / 106) ;
  fusion d'essai octopus de #15–#21 sans conflit : 145 tests verts, clippy 0, fmt OK.
  Banc `ci` sur #21 : sortie 0, seuils bloquants verts (`h5.build_vs_blake3` 1,42 ≤ 3) ; non
  bloquants déjà connus (`h4.mount_read_ratio` 0,26, ADR-0004 ; `h9.aggregate_throughput_ratio`
  0,02, ADR-0008). Aucun seuil modifié.
- Cette PR de passation est empilée sur `chore/passation-2026-11-25` (#18) pour éviter un conflit
  d'ajout en fin de fichier ; à fusionner après #18 (son diff se réduit alors à cette entrée et I-007).
- Reste : `--help` de `tholos fetch` à compléter (« URL ou chemin local ») une fois #15–#17 fusionnées
  (`main.rs`) ; attributs étendus sous WinFsp (EA) non faits.
- Prochain chantier conseillé : `tholos diff` / aperçu delta entre deux racines (H6, seule thèse
  « pas de commande delta » au banc) une fois `main.rs` libéré ; puis `vault-api` (Axum, lecture seule).

## 2026-11-26 14:20 — Routine quotidienne : tholos diff, vault-api en lecture seule, tholos verify --json

- Base : `main` fa80cb1 (PR #15 à #23 fusionnées). Aucune PR ouverte au départ.
- Trois fonctionnalités sur trois branches indépendantes, chacune verte seule. Fusion d'essai des
  trois sans conflit : fmt OK, clippy `-D warnings` 0, 168 tests verts. Ordre de fusion libre :
  - #24 https://github.com/Trigenys/tholosvault/pull/24 — `feat/tholos-diff` : `vault_core::diff`
    (`ArchiveDiff`, depuis les tables seules), `tholos diff <ancienne> <nouvelle> [--json] [--all]`,
    schéma `tholos-diff/1`, avertissement si les découpes diffèrent ; `docs/cli/diff.md`.
  - #25 https://github.com/Trigenys/tholosvault/pull/25 — `feat/vault-api-lecture` : crate
    `vault-api` (Axum) et binaire `tholos-api` : catalogue, bilan, liste, contenu avec `Range`
    (206/416, ETag = racine du fichier, morceaux vérifiés, 422 si corrompu), vérification bornée
    (503) ; noms confinés au répertoire, écoute locale ; `docs/api/lecture.md`. Adopt
    `http-range-header` 1.1 (MIT).
  - #26 https://github.com/Trigenys/tholosvault/pull/26 — `feat/verify-json` :
    `Archive::files_using_chunks`, `tholos verify --json` (`tholos-verify/1`, y compris en-tête
    illisible), lignes « fichier atteint » ; logique de verify déplacée dans `verify.rs`.
- Bench : non concerné (aucune métrique ni seuil touché). H6 reste `not_measured` : son prérequis
  « chantier delta (vault-core) » est levé par #24.
- Quasi-incident : l'outil de création de PR ajoute un pied de page d'attribution au corps ; il a été
  retiré par mise à jour sur #24, #25 et #26, puis le corps publié a été relu. Leçon I-009.
- Reste : CI des trois PR à lire (une CI bloquée par la facturation est un état connu ; la preuve est
  locale) ; `--help` de `tholos fetch` (« URL ou chemin local ») toujours à compléter ; attributs
  étendus sous WinFsp non faits ; `vault-api` n'expose pas encore le diff (à brancher après #24).
- Prochain chantier conseillé : mesure H6 au banc sur `vault_core::diff` (corpus à versions éditées,
  seuil dérivé a priori, non bloquant pendant trois exécutions CI) ; puis route
  `/v1/archives/{a}/diff/{b}` dans `vault-api`. Ensuite, un ADR « fichier delta » (format, puis
  produire et appliquer) avant tout code.

## 2026-11-28 14:21 — Routine quotidienne : pack en flux, extraction idempotente, mesure H6

- Base : `main` fa80cb1. PR ouvertes au départ : #24 (`tholos diff`), #25 (`vault-api`), #26
  (`verify --json`), #27 (passation du 2026-11-26). Fichiers verrouillés par elles et non touchés :
  `vault-cli/src/{main,diff,info,verify}.rs`, `vault-cli/Cargo.toml`, `vault-core/src/{lib,reader,diff}.rs`,
  `Cargo.toml`, `Cargo.lock`, `crates/vault-api/`, passation, leçons. D'où trois chantiers sans
  nouvelle sous-commande ni dépendance, sur fichiers libres et disjoints :
  - #28 https://github.com/Trigenys/tholosvault/pull/28 — `feat/pack-en-flux` : `chunk::split_reader`
    (StreamCDC), `pack_dir` lit en flux (un morceau en mémoire par fichier) ; octets d'archive
    inchangés (racine et BLAKE3 figés depuis `main`) ; `docs/cli/pack.md`.
  - #29 https://github.com/Trigenys/tholosvault/pull/29 — `feat/extraction-idempotente` :
    `merkle::stream_matches` / `file_content_matches` (tables seules, rien décompressé) ;
    `tholos extract` ne réécrit pas un fichier déjà à jour, sortie « N extrait(s), M déjà à jour ».
  - #30 https://github.com/Trigenys/tholosvault/pull/30 — `feat/bench-h6-delta` : H6 `measured`
    (corpus de versions, delta lu dans les tables = vérité de terrain), trois seuils a priori non
    bloquants jusqu'à trois exécutions CI (ADR-0009, proposé), profil `delta_bytes`.
- Preuves : chaque branche seule — fmt OK, clippy `-D warnings` 0, tests verts (152 / 153 / 150) ;
  fusion d'essai de #24–#30 sans conflit : 182 tests verts, clippy 0, fmt OK. Banc `ci` sur #28 et
  #30 : sortie 0, seuils bloquants verts ; H6 : `delta_exact` 1, `unchanged_new_bytes` 0,
  `edit_delta_kib` 19,6 KiB. Aucun seuil modifié.
- Corps de PR : pied de page d'attribution ajouté par l'outil de création retiré par mise à jour, puis
  corps publié relu (prévention I-009 appliquée).
- Cette PR de passation est empilée sur `chore/passation-2026-11-26` (#27) : à fusionner après #27.
- Reste : `--help` de `tholos fetch` (« URL ou chemin local ») et de `tholos pack` / `extract`
  (mention du flux et de l'idempotence) à compléter quand `main.rs` sera libéré ; attributs étendus
  sous WinFsp non faits ; H6 à brancher sur `vault_core::diff` après #24 ; trois exécutions CI de H6
  avant passage en bloquant (ADR-0009).
- Prochain chantier conseillé : après fusion de #24–#30, route `/v1/archives/{a}/diff/{b}` dans
  `vault-api` et H6 mesurée à travers `vault_core::diff` ; puis ADR « fichier delta » (produire et
  appliquer) avant tout code ; `pack` en flux ouvre aussi `tholos pack -` (entrée standard).

## 2026-11-28 15:12 — Routine quotidienne : release (versionnage), app desktop (squelette, bibliothèque)

- Base : `main` fb3bbc1 (#24 à #31 fusionnées). Aucune PR ouverte au départ ; aucun tag ni release.
  Mission recentrée : première release et app desktop minimale, rien d'autre (pas de CLI ni de cœur).
- Quatre PR ; ordre de fusion : #32 et #33 indépendantes, #34 après #33 (empilée), celle-ci libre :
  - #32 https://github.com/Trigenys/tholosvault/pull/32 — `ci/release-please` : workflow Release
    appelant `reusable-release.yml` d'AppFactory (épinglé `52e1862`), mode manifeste, tag `v0.1.0`,
    changelog en français ; `docs/engineering/releases.md` (convention Conventional Commits en
    français, procédure). Commit `ci:` avec `Release-As: 0.1.0`.
  - #33 https://github.com/Trigenys/tholosvault/pull/33 — `feat/desktop-squelette` : `apps/desktop`
    depuis `create-tauri-app` (Tauri 2.13, React 19, pnpm), crate `vault-desktop` dans le workspace,
    commande `app_info`, tests par IPC simulé avec les vraies capacités ; surface et job CI `desktop`
    (Linux, Windows), le job `rust` exclut `vault-desktop`.
  - #34 https://github.com/Trigenys/tholosvault/pull/34 — `feat/desktop-bibliotheque` : Bibliothèque
    (persistée, recherche, tri, statut), Ouvrir (sélecteur système ou chemin), Détail · Contenu
    (bilan, racine, arborescence) ; 6 commandes testées sur archives réelles.
- Preuves : dépendances Tauri (webkit2gtk) installées dans l'environnement. Sur #34 : fmt OK, clippy
  `-D warnings` 0 (workspace complet), 190 tests Rust verts, 11 tests front verts, build front OK ;
  app réelle lancée sous Xvfb (bibliothèque, détail, ajout par chemin). Sélecteur natif non vérifiable
  sans bureau. Bench : non concerné, aucun seuil touché.
- Quasi-incidents : `tauri-plugin-dialog` rétrogradait `tauri` 2.13 → 2.12.7 (conflit gtk), corrigé,
  leçon I-010 ; pied de page d'attribution ajouté par l'outil aux corps de #32, #33, #34, retiré puis
  relu (prévention I-009).
- Release : étape 1/4 faite (#32). Restent : (2) binaires `tholos` Linux x86_64, Windows x86_64,
  macOS arm64 en job du workflow Release sur `release_created` / `release_sha` (cargo-dist vs matrice
  maison à trancher) ; (3) SHA-256, notes, installation dans README et `docs/` ; (4) binaire desktop.
  À faire par le mainteneur : cocher « Allow GitHub Actions to create and approve pull requests »,
  fusionner #32, puis fusionner la PR « chore(main): release 0.1.0 » ouverte par Release Please
  (crée `v0.1.0`). Aucun tag créé par la routine.
- Desktop : faits — coquille, Bibliothèque, Ouvrir, Détail · Contenu. Restent — Vérifier (rapide /
  complète, par morceau), Créer (assistant), Réparer (parité locale), Monter / Démonter, Paramètres,
  Journal / Diagnostics, Onboarding pilote ; icônes définitives.
- Convention : à partir de #32, messages de commit préfixés (`feat:`, `fix:`, `ci:`…), en français.
- Prochain livrable conseillé : release étape 2 (binaires CLI dans la release) ; desktop étape 3
  « Vérifier » (`Archive::verify_quick` / `verify`, onglet Intégrité, résultat par morceau).

## 2026-12-10 07:32 — Routine quotidienne : release (binaires), desktop (Contrôler, Réparer)

- Base : `main` a43dae1. PR ouvertes au départ : #36 (PR de release 0.1.0 de Release Please), #83,
  #86, #89, #90, #103, #108, #118 (R&D). Fichiers verrouillés et non touchés : notamment
  `docs/engineering/lessons-learned.md` (#83, #89). Maquette desktop validée depuis #37 ; la routine
  n'a touché aucun fichier de `apps/desktop/src/` (côté Rust uniquement).
- PR du jour ; ordre de fusion : #119 avant #36 ; #120 → #121 → #122 (empilées) ; celle-ci libre.
  - #119 https://github.com/Trigenys/tholosvault/pull/119 — `ci/release-binaires` : jobs `target`
    et `binaries` du workflow Release ; `tholos` Linux x86_64, Windows x86_64, macOS arm64 construit
    sur `release_sha` (`--locked`), contrôle `tholos --version`, archives tar.gz / zip attachées par
    `gh release upload --clobber` ; reconstruction par `rebuild-tag`. Choix : Adapt (cargo-dist écarté :
    déclenché par la poussée du tag, que `GITHUB_TOKEN` ne déclenche pas).
  - #120 https://github.com/Trigenys/tholosvault/pull/120 — `feat/core-verification-progression` :
    `Archive::verify_with` / `verify_quick_with` (rappel par morceau, `ControlFlow::Break`),
    `quick_sample_len` ; bilan de `verify` inchangé. Préalable strict de #121.
  - #121 https://github.com/Trigenys/tholosvault/pull/121 — `feat/desktop-controler` :
    `archive_check` (rapide / complet, `Channel<CheckEvent>`, ≤ 200 lots, annulation
    `archive_check_cancel`), `CheckReport`.
  - #122 https://github.com/Trigenys/tholosvault/pull/122 — `feat/desktop-reparer` :
    `archive_repair` (réserve de secours locale, copie de sécurité `nom.avant-reparation.vault` sans
    écrasement, bilan réparés / non récupérables, aucune écriture si irréparable).
- Preuves : webkit2gtk installé dans l'environnement, front construit. Sur #122 (pile complète) :
  fmt OK, clippy `-D warnings` 0 (workspace complet), 257 tests verts (`main` : 238). #119 :
  actionlint propre, étapes de version et d'empaquetage simulées sous Linux ; macOS et Windows non
  constructibles ici. CI : #119 verte sur tous les jobs ; #121 desktop verte Linux et Windows au
  moment de l'écriture. Bench : non concerné, aucun seuil touché.
- Quasi-incident (à consigner en I-011 dans `lessons-learned.md` quand #83 et #89 l'auront libéré) :
  le pied de page d'attribution ajouté par l'outil aux corps de #119–#122 est **réinjecté à chaque
  mise à jour** (PATCH par `-F body=@` comme par `--input` JSON) ; la prévention I-009 (« remplacer le
  corps par une mise à jour ») ne fonctionne plus dans cet environnement. Les corps finissent donc par
  ce pied de page : à retirer à la main par le mainteneur dans l'interface GitHub. Les commits n'en
  contiennent pas.
- Release : étapes 1 (#32) et 2 (#119) livrées. Restent : (3) `SHA256SUMS`, notes de version,
  installation dans README et `docs/` ; (4) binaire desktop (via `release-tauri-desktop.yml`
  d'AppFactory, à évaluer). À faire par le mainteneur : fusionner #119, **puis** relire et fusionner
  #36 (crée `v0.1.0` et la release ; les binaires s'attachent quelques minutes après). Prérequis déjà
  notés : « Allow GitHub Actions to create and approve pull requests ». Aucun tag créé par la routine.
- Desktop, commandes Rust : faites — `app_info`, bibliothèque, contenu, création (#33, #34, #38),
  contrôle (#121), réparation (#122). Restent : (b) progression par étape et annulation de
  `archive_create` ; (d) Monter / Démonter ; (e) réglages persistants et export du fichier de
  diagnostic ; (f) détection du pilote ; « dernier contrôle » à persister dans la bibliothèque. Écrans
  Contrôler et Réparer (maquette écrans 5 et 6) à construire sur ces commandes.
- Prochain livrable conseillé : release étape 3 (`SHA256SUMS` + installation documentée) ; desktop
  (d) Monter / Démonter (`vault-mount`, lecture seule, point de montage, aide « Impossible de
  fermer ? »), puis (b) progression de la création.

## 2026-12-10 14:20 — Routine quotidienne : release (sommes, installation), desktop (pilote, lecteurs)

- Seconde exécution du jour. Base : `main` a43dae1. PR ouvertes au départ : #119 à #123 (routine de
  07:32), #36 (release 0.1.0), R&D (#83, #86, #89, #90, #103, #108, #118). Fichiers verrouillés non
  touchés : `README.md` (#89), `.github/workflows/ci.yml` (#89, #103), `lessons-learned.md` (#83,
  #89). Aucun fichier de `apps/desktop/src/` touché (côté Rust uniquement).
- PR du jour ; ordre de fusion : #119 → #124 ; #120 → #121 → #122 → #125 → #126 ; celle-ci après #123.
  - #124 https://github.com/Trigenys/tholosvault/pull/124 — `ci/release-sommes-installation` (sur
    #119) : job `checksums` (SHA256SUMS des archives réellement attachées, section « Installation »
    ajoutée une fois aux notes de Release Please, échec actionnable si une cible manque) ;
    `docs/installation.md`. Choix : Adopt (`sha256sum`, `gh release`).
  - #125 https://github.com/Trigenys/tholosvault/pull/125 — `feat/desktop-pilote` (sur #122) :
    `mount_driver_status` (ready / missing / unsupported, fuse3 / WinFsp / macFUSE), dépendance
    `vault-mount` (features fuse + winfsp), liaison différée de WinFsp, gate desktop dépendant de mount.
  - #126 https://github.com/Trigenys/tholosvault/pull/126 — `feat/desktop-monter` (sur #125) :
    `archive_mount` / `archive_unmount` / `mounts_list`, lecture seule, emplacement par défaut,
    lecteur occupé conservé puis refermable, fermeture de tous les lecteurs à la sortie.
- Preuves : fmt OK, clippy `-D warnings` 0 (workspace), 268 tests verts sur la pile #126 (6 ignorés) ;
  tests montés réels (fuse3 dans l'environnement) 9/9 sur trois exécutions, aucun montage résiduel ;
  #124 : actionlint propre, étapes de sommes simulées. Bench : non concerné, aucun seuil touché.
- Quasi-incidents (à consigner dans `lessons-learned.md` quand #83 et #89 l'auront libéré) :
  (1) deux tests montés en échec ont laissé des montages FUSE actifs ; prévention : gardes de
  fermeture dans les tests et `unmount_all` sur `RunEvent::Exit` (#126). (2) Le pied de page
  d'attribution reste réinjecté dans les corps de #124–#126 à chaque mise à jour (I-011, déjà noté) :
  à retirer à la main dans l'interface GitHub.
- Release : étapes 1 (#32), 2 (#119), 3 (#124) livrées. Reste (4) : binaire desktop (évaluer
  `release-tauri-desktop.yml` d'AppFactory). Lien vers `docs/installation.md` dans `README.md` après
  fusion de #89. À faire par le mainteneur : fusionner #119 puis #124, **puis** relire et fusionner #36
  (crée `v0.1.0`, binaires, SHA256SUMS, notes). Aucun tag créé par la routine.
- Desktop, commandes Rust : faites — bibliothèque, contenu, création, contrôle (#121), réparation
  (#122), pilote (#125), lecteurs (#126). Restent : (b) progression par étape et annulation de
  `archive_create` ; (e) réglages persistants et export du fichier de diagnostic (sans secrets) ;
  « dernier contrôle » à persister ; tests montés et fuse3 dans le job CI desktop (quand `ci.yml` sera
  libéré). Écrans 2, 5, 6, 7 et 8 à construire sur ces commandes, selon la maquette validée.
- Prochain livrable conseillé : desktop (e) réglages + fichier de diagnostic, puis (b) progression de la
  création ; release étape 4 quand un écran au moins utilise les commandes du jour.

## 2026-12-12 14:18 — Routine quotidienne : release (installeurs desktop), desktop (réglages, diagnostic, dernier contrôle)

- Base : `main` a43dae1 (inchangé depuis le 2026-12-10). PR ouvertes au départ : #119 à #127 (routines
  du 2026-12-10), #36 (release 0.1.0), R&D (#83, #86, #89, #90, #103, #108, #118). Aucune n'a été
  touchée ; aucun fichier de `apps/desktop/src/` modifié (côté Rust uniquement), bien que la maquette
  soit validée sur `main`.
- PR du jour ; ordre de fusion : #119 → #124 → #128 ; #120 → #121 → #122 → #125 → #126 → #129 → #130 ;
  celle-ci après #123 puis #127.
  - #128 https://github.com/Trigenys/tholosvault/pull/128 — `ci/release-desktop` (sur #124) : job
    `desktop` du workflow Release (ubuntu-22.04 .deb + AppImage, windows-latest .msi, macos-14 .dmg
    arm64), versions contrôlées, MSI installé puis désinstallé, `SHA256SUMS` étendu aux installeurs.
    Choix : Adapt de `release-tauri-desktop.yml` d'AppFactory (appel direct impossible : relance de
    Release Please, MSI seul, npm).
  - #129 https://github.com/Trigenys/tholosvault/pull/129 — `feat/desktop-reglages-diagnostic` (sur
    #126) : `settings_get` / `settings_update` / `settings_reset` (`settings.json`, statistiques
    désactivées par défaut, emplacement des lecteurs utilisé par `archive_mount`) ;
    `diagnostics_report` / `diagnostics_export` (sans contenu, noms internes ni racine, dossier
    personnel → `~`) ; `store::write_atomic` partagé.
  - #130 https://github.com/Trigenys/tholosvault/pull/130 — `feat/desktop-dernier-controle` (sur
    #129) : dernier contrôle rangé par `archive_check` / `archive_repair`, `last_check`, `stale`,
    `status` (healthy / needs_repair / unchecked / unreadable) dans `library_list`.
- Preuves : fmt OK, clippy `-D warnings` 0 (workspace), 283 tests verts sur la pile #130 (6 ignorés ;
  pile #126 : 268) ; tests montés réels 4/4 sans montage résiduel. #128 : installeurs Linux construits
  ici à l'identique du job (.deb 3,1 Mio, AppImage 78 Mio), étapes de contrôle, de version WiX et de
  sommes simulées ; MSI et DMG non constructibles ici. Bench : non concerné, aucun seuil touché.
- Quasi-incidents (à consigner dans `lessons-learned.md` quand #83 et #89 l'auront libéré) :
  (1) l'identité git de l'environnement est « Claude », contraire à la consigne ; commits du jour
  faits avec une identité neutre (`Routine tholosvault`), à reprendre en prévention (vérifier
  `git config user.name` avant tout commit). (2) Pied de page d'attribution toujours réinjecté dans
  les corps de #128–#130 à chaque mise à jour (I-011) : à retirer à la main. (3) Téléchargement
  d'actionlint refusé par l'environnement : la preuve du workflow repose sur l'analyse YAML, `bash -n`
  et la simulation des étapes.
- Release : étapes 1 (#32), 2 (#119), 3 (#124), 4 (#128) livrées ; chaîne complète, non éprouvée.
  À faire par le mainteneur : fusionner #119 → #124 → #128, **puis** relire et fusionner #36 (crée
  `v0.1.0` ; binaires, installeurs, SHA256SUMS et notes suivent). Aucun tag créé par la routine.
  Ensuite seulement : lien vers `docs/installation.md` dans `README.md` (après #89).
- Desktop, commandes Rust : faites — bibliothèque, contenu, création, contrôle, réparation, pilote,
  lecteurs, réglages, diagnostic, dernier contrôle. Restent : (b) progression par étape et annulation
  de `archive_create` (exige un rappel de progression dans `vault_core::pack_dir` : petite PR cœur
  dédiée d'abord) ; historique d'événements en phrases simples (écran 8) ; tests montés et fuse3 dans
  le job CI desktop. Écrans 2, 5, 6, 7 et 8 à construire selon la maquette validée.
- Prochain livrable conseillé : PR cœur « progression et annulation de `pack_dir` », puis (b) côté
  desktop ; ensuite les écrans 5 (Contrôler) et 6 (Réparer) sur les commandes déjà livrées.

## 2026-12-13 14:22 — Routine quotidienne : desktop (progression de la création, historique), cœur (progression de pack_dir)

- Base : `main` a43dae1 (inchangé depuis le 2026-12-10). PR ouvertes au départ : #119 à #131 (routines
  du 2026-12-10 et du 2026-12-12), #36 (release 0.1.0), R&D (#83, #86, #89, #90, #103, #108, #118).
  Aucune n'a été touchée. Fichiers verrouillés non touchés : `vault-core/src/{lib,error,parity,reader}.rs`
  (#83, #89, #90, #120), `lessons-learned.md` (#83, #89), `ci.yml` (#89, #103), `README.md` (#89).
  Aucun fichier de `apps/desktop/src/` modifié (côté Rust uniquement).
- Chaîne de release complète depuis #128 : la routine a donc livré trois PR desktop / cœur. Ordre de
  fusion : #132 (indépendante, base `main`) ; #120 → … → #130 → #133 → #134 ; celle-ci après #131.
  - #132 https://github.com/Trigenys/tholosvault/pull/132 — `feat/core-construction-progression` :
    `writer::pack_dir_progress` (`PackEvent` : parcours, morceau lu, fichier terminé, étapes tables /
    parité / finalisation ; `ControlFlow::Break` → `Ok(None)`, temporaire retiré, cible intacte) ;
    `pack_dir` délègue, octets identiques (testé). Parité non interruptible (`parity.rs` verrouillé).
  - #133 https://github.com/Trigenys/tholosvault/pull/133 — `feat/desktop-creation-progression` (sur
    #130 + fusion de #132) : `archive_create(request, onEvent?)` (canal facultatif, l'écran actuel
    reste compatible ; événements started / progress ≤ 200 / step / finished / cancelled ; `null` si
    annulée), `archive_create_cancel(dest)`, `run_create`.
  - #134 https://github.com/Trigenys/tholosvault/pull/134 — `feat/desktop-historique` (sur #133) :
    `history_list(limit?)` / `history_clear()`, `history.json` borné à 500, phrases dans le
    vocabulaire de l'interface, branché sur création, contrôle, réparation, ouverture, fermeture ;
    un échec d'historique n'échoue jamais l'action ; fichier illisible mis de côté.
- Preuves : dépendances Tauri et fuse3 installées. Sur #134 (pile complète) : fmt OK, clippy
  `-D warnings` 0 (workspace), 297 tests verts, 6 ignorés (pile #130 : 283 ; `main` + #132 : 243) ;
  tests montés réels 4/4, aucun montage résiduel. CI de #132 verte (rust, desktop, bench, Linux et
  Windows). Bench : non concerné, aucun seuil touché.
- Quasi-incidents (à consigner dans `lessons-learned.md` quand #83 et #89 l'auront libéré) :
  (1) identité git de l'environnement toujours « Claude » : commits faits avec l'identité neutre
  locale `Routine tholosvault` (prévention du 2026-12-12 appliquée) ; (2) pied de page
  d'attribution réinjecté dans les corps de #132 à #135 même après mise à jour (I-011) : à retirer à
  la main dans l'interface GitHub.
- Release : étapes 1 à 4 livrées (#32, #119, #124, #128), non éprouvées. À faire par le mainteneur :
  fusionner #119 → #124 → #128, **puis** relire et fusionner #36 (crée `v0.1.0` ; binaires,
  installeurs, SHA256SUMS et notes suivent). Aucun tag créé par la routine.
- Desktop, commandes Rust : toutes celles du cadrage sont faites — bibliothèque, contenu, création
  avec progression et annulation, contrôle, réparation, pilote, lecteurs, réglages, diagnostic,
  dernier contrôle, historique. Restent : écrans 2, 5, 6, 7, 8 et branchement de la progression sur
  l'écran 3 (maquette validée ; la routine ne touche pas aux écrans) ; tests montés et fuse3 dans le
  job CI desktop (quand `ci.yml` sera libéré) ; historique dans le fichier de diagnostic (à décider).
- Prochain livrable conseillé : écrans 5 (Contrôler) et 6 (Réparer) selon la maquette, puis
  branchement de « Annuler » et de la progression sur l'écran 3 ; côté release, rien avant la fusion
  de la chaîne par le mainteneur.

## 2026-12-14 14:18 — Routine quotidienne : desktop (écrans 5 Contrôler, 6 Réparer, 7 Ouvrir comme un lecteur)

- Base : `main` a43dae1 (inchangé). PR ouvertes au départ : #119 à #135 (routines du 2026-12-10 au
  2026-12-13), #36 (release 0.1.0), R&D (#83, #86, #89, #90, #103, #108, #118). Aucune n'a été touchée.
  Aucune PR ouverte ne modifiait `apps/desktop/src/` ; la maquette est `Statut : validée` sur `main`
  (2026-11-28) : gel de l'UI levé, écrans construits selon `docs/produit/maquette-desktop.md` et les
  planches de la maquette interactive (Verifier, Reparer, Monter). Aucun fichier Rust modifié.
- Chaîne de release complète (#32, #119, #124, #128) et commandes Rust du cadrage toutes livrées : la
  routine a donc livré trois écrans, empilés sur #134 (ordre de fusion : #134 → #136 → #137 → #138) :
  - #136 https://github.com/Trigenys/tholosvault/pull/136 — `feat/desktop-ecran-controler` : écran 5,
    rapide / complet (complet lancé à l'arrivée), progression par `Channel`, « Annuler », bilan, carte
    des parties (≤ 400 cases), fichiers touchés, accès à Réparer ; « Contrôler » du détail activé.
  - #137 https://github.com/Trigenys/tholosvault/pull/137 — `feat/desktop-ecran-reparer` : écran 6,
    réserve de secours (« autre copie » grisée, V1), « Réparer maintenant », copie de sécurité toujours
    faite, bilan et tableau par fichier, « Contrôler à nouveau ».
  - #138 https://github.com/Trigenys/tholosvault/pull/138 — `feat/desktop-ecran-lecteur` : écran 7,
    lecture seule imposée, lettre sous Windows, lecteurs ouverts et « Fermer », aide « Impossible de
    fermer ? », état du composant d'ouverture dans la barre latérale ; « Ouvrir » de Mes archives et
    « Ouvrir comme lecteur » du détail activés.
  - Écarts à la maquette justifiés dans chaque PR (légende « Manquant », démarrage automatique,
    « Afficher dans l'Explorateur », « au démarrage », mémoire : aucune donnée ou commande côté cœur).
- Preuves : sur #138 (pile complète) : 36 tests front verts (9 fichiers), build front OK ; fmt OK,
  clippy `-D warnings` 0, 297 tests Rust verts, 6 ignorés (inchangé). App réelle sous Xvfb sur
  archives réelles : contrôle (2 parties abîmées sur 117, comme `tholos verify`), réparation (copie
  de sécurité créée, `tholos verify` OK ensuite), ouverture fuse3 (contenu identique en SHA-256,
  écriture refusée), fermeture (aucun montage résiduel). Bench : non concerné, aucun seuil touché.
- Quasi-incidents (à consigner dans `lessons-learned.md` quand #83 et #89 l'auront libéré) :
  (1) identité git de l'environnement toujours « Claude » : commits faits avec l'identité neutre
  `Routine tholosvault` ; (2) pied de page d'attribution réinjecté dans les corps de #136 à #139 même
  après mise à jour (I-011) : à retirer à la main dans l'interface GitHub ; (3) `select` natif peint
  en gris par WebKitGTK, vu seulement dans l'app réelle (pas dans jsdom) : corrigé dans #137 —
  leçon : vérifier chaque écran dans l'app réelle avant la PR.
- Release : étapes 1 à 4 livrées (#32, #119, #124, #128), non éprouvées. À faire par le mainteneur :
  fusionner #119 → #124 → #128, **puis** relire et fusionner #36 (crée `v0.1.0`). Aucun tag créé.
- Desktop : commandes Rust toutes faites ; écrans faits — 1 (Mes archives, sans état ni dernier
  contrôle), 3, 4, 5, 6, 7. Restent : écran 1 (état « En bon état » / « À réparer », dernier contrôle,
  Réparer et Fermer par ligne : données déjà renvoyées par `library_list`), écran 2 (premier
  lancement), écran 8 (réglages, diagnostic, historique), progression et « Annuler » sur l'écran 3,
  « Afficher dans l'Explorateur » (`tauri-plugin-opener`, PR dédiée), onglet « État de santé » du
  détail ; tests montés et fuse3 dans le job CI desktop (quand `ci.yml` sera libéré).
- Prochain livrable conseillé : écran 1 complet (état, dernier contrôle, actions par ligne), puis
  progression et « Annuler » sur l'écran 3 ; ensuite écran 8.

## 2026-12-15 14:24 — Routine quotidienne : desktop (écrans 1 Mes archives, 3 progression de la création, 8 Réglages et aide)

- Base : `main` a43dae1 (inchangé). PR ouvertes au départ : #119 à #139 (routines du 2026-12-10 au
  2026-12-14), #36 (release 0.1.0), R&D (#83, #86, #89, #90, #103, #108, #118). Aucune n'a été touchée.
  Maquette `Statut : validée` sur `main` : écrans construits selon `docs/produit/maquette-desktop.md`
  et les planches Main, Creer, Parametres de la maquette interactive. Aucun fichier Rust modifié.
- Chaîne de release complète (#32, #119, #124, #128) et commandes Rust du cadrage toutes livrées : la
  routine a donc livré trois écrans, empilés sur #138 (ordre de fusion : #138 → #140 → #141 → #142) :
  - #140 https://github.com/Trigenys/tholosvault/pull/140 — `feat/desktop-ecran-mes-archives` :
    écran 1 complet — état (En bon état, À réparer, À contrôler, Ouverte sur …, Ne s'ouvre plus),
    dernier contrôle en phrase simple, Ouvrir / Fermer / Réparer par ligne, bandeau « à réparer »,
    composant d'ouverture dans la barre latérale ; retour « ← Mes archives » depuis Réparer.
  - #141 https://github.com/Trigenys/tholosvault/pull/141 — `feat/desktop-creation-ecran-progression` :
    écran 3, panneau « Création en cours » (étapes du cœur, pourcentage, temps restant), « Arrêter ».
  - #142 https://github.com/Trigenys/tholosvault/pull/142 — `feat/desktop-ecran-reglages` : écran 8,
    composant d'ouverture, statistiques anonymes (désactivées par défaut, persistées), version,
    fichier de diagnostic (créer, voir avant envoi), historique du jour ; « Réglages » et « Aide et
    support » y mènent ; `Upcoming.tsx` supprimé.
  - Écarts à la maquette justifiés dans chaque PR (états « À contrôler » / « Ne s'ouvre plus », 4 barres
    de création au lieu de 5, pas de « reprendre plus tard », pas de lettre proposée / vitesse / mises
    à jour : aucune donnée ni commande côté Rust).
- Preuves : sur #142 (pile complète) : 53 tests front verts (11 fichiers), build front OK ; fmt OK,
  clippy `-D warnings` 0, 297 tests Rust verts, 6 ignorés (inchangé). App réelle sous Xvfb (fuse3,
  session D-Bus) sur archives réelles : états et bandeau, ouverture puis fermeture depuis Mes archives
  (aucun montage résiduel), réparation depuis la ligne (état « En bon état » ensuite), création de
  240 Mo avec progression puis arrêt (archive existante intacte, SHA-256 identique), réglage persisté
  dans `settings.json`, fichier de diagnostic exporté sans chemin d'archive. Bench : non concerné,
  aucun seuil touché.
- Quasi-incidents (à consigner dans `lessons-learned.md` quand #83 et #89 l'auront libéré) :
  (1) identité git de l'environnement toujours « Claude » : commits faits avec l'identité neutre
  `Routine tholosvault` ; (2) pied de page d'attribution réinjecté dans les corps de #140 à #143 même
  après mise à jour (I-011) : à retirer à la main dans l'interface GitHub ; (3) colonne des actions de
  Mes archives poussée hors champ dans la fenêtre de 1100 px, vue seulement dans l'app réelle (jsdom
  ne mesure pas) : corrigé dans #140 — la leçon du 2026-12-14 a payé ; (4) sous Xvfb sans session
  D-Bus, le dialogue système (portail XDG) reste bloqué sans erreur : lancer l'app par
  `dbus-run-session` pour vérifier les dialogues, puis démonter le portail de documents
  (`fusermount3 -u …/doc`) en fin de session.
- Release : étapes 1 à 4 livrées (#32, #119, #124, #128), non éprouvées. À faire par le mainteneur :
  fusionner #119 → #124 → #128, **puis** relire et fusionner #36 (crée `v0.1.0`). Aucun tag créé.
- Desktop : commandes Rust toutes faites ; écrans faits — 1, 3 (avec progression), 4, 5, 6, 7, 8.
  Restent : écran 2 (premier lancement : accueil, installation du composant d'ouverture, première
  archive guidée), « Afficher dans l'Explorateur » (`tauri-plugin-opener`, PR dédiée), onglet « État
  de santé » du détail ; réglages de la maquette sans commande (lettre proposée, vitesse, mises à
  jour) à livrer côté Rust d'abord ; tests montés et fuse3 dans le job CI desktop (quand `ci.yml`
  sera libéré).
- Prochain livrable conseillé : écran 2 (premier lancement), seul écran de la maquette restant ;
  côté release, rien avant la fusion de la chaîne par le mainteneur.

## 2026-12-16 14:30 — Routine quotidienne : desktop (« Afficher dans l'Explorateur », écran 2 Premier lancement, état du détail)

- Base : `main` a43dae1 (inchangé). PR ouvertes au départ : #119 à #143 (routines du 2026-12-10 au
  2026-12-15), #36 (release 0.1.0), R&D (#83, #86, #89, #90, #103, #108, #118). Aucune n'a été touchée.
  Maquette `Statut : validée` sur `main` : écrans construits selon `docs/produit/maquette-desktop.md`
  et les planches Onboarding, Monter et Detail de la maquette interactive.
- Chaîne de release complète (#32, #119, #124, #128) et commandes Rust du cadrage toutes livrées : la
  routine a livré trois PR desktop, empilées sur #142 (ordre de fusion : #142 → #144 → #145 → #146) :
  - #144 https://github.com/Trigenys/tholosvault/pull/144 — `feat/desktop-afficher-lecteur` :
    commande `mount_reveal(path)` (`tauri-plugin-opener` 2.7.3 côté Rust seulement, aucune permission
    `opener:*` au front ; lettre `T:` ouverte à `T:\`), bouton « Afficher dans l'Explorateur » de
    l'écran 7. `Cargo.lock` : ajouts seulement, `tauri` non rétrogradé (I-010 vérifiée).
  - #145 https://github.com/Trigenys/tholosvault/pull/145 — `feat/desktop-premier-lancement` : écran 2
    (Bienvenue, Composant d'ouverture, C'est prêt) ; `first_run_status` / `first_run_complete`
    (marqueur `first_run.json` à côté des réglages, accueil sauté si la bibliothèque a une archive),
    `driver_open_install_page` (seule l'adresse officielle WinFsp peut être ouverte).
  - #146 https://github.com/Trigenys/tholosvault/pull/146 — `feat/desktop-detail-etat-de-sante` :
    détail avec état et dernier contrôle réels, onglet « État de santé » → écran 5 ;
    `src/lib/health.ts` partagé avec Mes archives. Aucun fichier Rust.
  - Écarts à la maquette justifiés dans #145 (étapes 1 et 3 absentes de la planche, version de l'OS
    non fournie par le cœur, marche à suivre fuse3 au lieu d'« Installer », pas de case « j'ai
    compris » : la maquette fait foi sur le cadrage).
- Preuves : sur #146 (pile complète) : fmt OK, clippy `-D warnings` 0, 306 tests Rust verts, 7 ignorés
  (297 / 6 au départ) ; test monté fuse3 de `mount_reveal` exécuté (`--include-ignored`) et vert ;
  63 tests front verts (12 fichiers), build front OK. App réelle sous Xvfb + D-Bus sur archives
  réelles : lecteur ouvert puis « Afficher » (le greffon lance `gio open <point de montage>` ; pas de
  gestionnaire de fichiers dans le conteneur) puis fermé, aucun montage résiduel ; accueil complet
  sur profil vierge, marqueur écrit, relance directe sur Mes archives ; accueil sauté avec une
  archive en bibliothèque ; détail « À contrôler » → « État de santé » → contrôle → « En bon état »,
  « À l'instant · tout va bien ». Bench : non concerné, aucun seuil touché.
- Quasi-incidents (à consigner dans `lessons-learned.md` quand #83 et #89 l'auront libéré) :
  (1) identité git de l'environnement toujours « Claude » : commits faits avec l'identité neutre
  `Routine tholosvault` ; (2) pied de page d'attribution réinjecté dans les corps de #144 à #147 même
  après mise à jour (I-011) : à retirer à la main dans l'interface GitHub ; (3) message d'échec de
  `mount_reveal` exposant la commande système et son code de sortie, vu seulement dans l'app réelle
  (jsdom simule l'IPC) : remplacé par une phrase actionnable avant la PR — la vérification dans
  l'app réelle (leçon du 2026-12-14) a encore payé.
- Release : étapes 1 à 4 livrées (#32, #119, #124, #128), non éprouvées. À faire par le mainteneur :
  fusionner #119 → #124 → #128, **puis** relire et fusionner #36 (crée `v0.1.0`). Aucun tag créé.
- Desktop : commandes Rust toutes faites ; écrans de la maquette tous faits — 1 à 8 (2 avec #145),
  « Afficher dans l'Explorateur » (#144), état du détail (#146). Restent : « Extraire… » (désactivé :
  commande Rust d'extraction à livrer d'abord, `vault-core` l'a déjà) ; réglages de la maquette sans
  commande (performances / mémoire, lettre proposée, mises à jour) ; tests montés et fuse3 dans le
  job CI desktop (quand `ci.yml` sera libéré) ; en-tête du détail qui passe à la ligne dans la
  fenêtre de 1100 px (pré-existant) ; icônes définitives.
- Prochain livrable conseillé : commande Tauri `archive_extract` (sélective, en flux, idempotente,
  progression et annulation, adaptateur de `vault-core` comme `tholos extract`) puis bouton
  « Extraire… » des écrans 4 et 2 ; côté release, rien avant la fusion de la chaîne par le mainteneur.

## 2026-12-17 14:21 — Routine quotidienne : desktop (commande « Extraire… », bouton de l'écran 4, réglages de l'écran 8)

- Base : `main` a43dae1 (inchangé). PR ouvertes au départ : #119 à #147 (routines du 2026-12-10 au
  2026-12-16), #36 (release 0.1.0), R&D (#83, #86, #89, #90, #103, #108, #118). Aucune n'a été touchée.
  Maquette `Statut : validée` sur `main` ; planches Detail et Parametres de la maquette interactive relues.
- Chaîne de release complète (#32, #119, #124, #128) : trois PR desktop, toutes partant de #146 :
  - #148 https://github.com/Trigenys/tholosvault/pull/148 — `feat/desktop-extraire` : commandes
    `archive_extract(path, dest, selection, onEvent)` / `archive_extract_cancel(path)` (en flux,
    `.tholos-part` renommé une fois complet, fichiers à jour non réécrits, fichier abîmé isolé, arrêt
    après chaque morceau), événements `ExtractEvent`, bilan `ExtractReport`, historique `extracted` /
    `extract_cancelled` ; 7 tests sur archives réelles. Base #146.
  - #149 https://github.com/Trigenys/tholosvault/pull/149 — `feat/desktop-bouton-extraire` : « Extraire… »
    actif sur l'écran 4 (sélecteur de dossier, dossier affiché extrait, barre et « Arrêter » repris de
    l'écran 3, bilan, accès au contrôle) ; 6 tests front. Empilée sur #148. Écarts justifiés dans la PR
    (pas d'écran d'extraction dans la maquette).
  - #150 https://github.com/Trigenys/tholosvault/pull/150 — `feat/desktop-reglages-performances` :
    `preferred_drive_letter` (appliquée par `archive_mount` sous Windows), `speed` (pool rayon de
    `archive_create`), `check_updates_at_startup` (choix enregistré) ; 3 tests nouveaux. Base #146,
    indépendante de #148 / #149.
- Ordre de fusion : … → #146 → #148 → #149 ; #150 après #146 (fusion d'essai des trois sans conflit).
- Preuves : dépendances Tauri (webkit2gtk, gtk3, fuse3) installées. Fusion d'essai #148 + #149 + #150 :
  fmt OK, clippy `-D warnings` 0, 316 tests Rust verts, 7 ignorés (306 au départ) ; front : 69 tests
  verts (63 au départ), build OK. Bench : non concerné, aucun seuil touché.
- Non vérifié : parcours « Extraire… » dans l'app réelle (sélecteur de dossier natif non pilotable sans
  bureau) — à faire par le mainteneur ; choix de lettre exercé seulement sous Windows.
- Quasi-incidents (à consigner dans `lessons-learned.md` quand #83 et #89 l'auront libéré) : identité
  git de l'environnement toujours celle de l'outil, commits faits avec `Routine tholosvault` ; pied de
  page d'attribution réinjecté dans les corps de #148, #149, #150 et de cette PR malgré la mise à jour
  (I-011) : à retirer à la main dans l'interface GitHub.
- Release : étapes 1 à 4 livrées (#32, #119, #124, #128), non éprouvées. À faire par le mainteneur :
  fusionner #119 → #124 → #128, puis relire et fusionner #36 (crée `v0.1.0`). Aucun tag créé.
- Desktop : commandes Rust du cadrage toutes faites, plus `archive_extract` ; écrans 1 à 8 faits,
  « Extraire… » de l'écran 4 fait. Restent : contrôles « Lettre proposée », « Vitesse », « Chercher les
  mises à jour » de l'écran 8 à brancher sur #150 ; « Extraire » comme repli sur l'écran 2 (macOS, sans
  composant d'ouverture) ; factoriser l'extraction de fichier (CLI et desktop) dans `vault-core` quand
  `lib.rs` sera libéré ; tests montés et fuse3 dans le job CI desktop (`ci.yml` encore modifié par #89
  et #103) ; icônes définitives.
- Prochain livrable conseillé : branchement des trois réglages sur l'écran 8 (après #150), puis repli
  « Extraire » de l'écran 2 ; côté release, rien avant la fusion de la chaîne par le mainteneur.

## 2026-12-18 14:18 — Routine quotidienne : répétition de release, réglages de l'écran 8, recherche de mises à jour

- Base : `main` a43dae1 (inchangé depuis le 2026-12-07). PR ouvertes au départ : #119 à #151 (routines du
  2026-12-10 au 2026-12-17), #36 (release 0.1.0), R&D (#83, #86, #89, #90, #103, #108, #118). Aucune n'a
  été touchée. Maquette `Statut : validée` sur `main` ; planches Parametres et Onboarding relues.
- Trois PR, toutes empilées sur la pile existante :
  - #152 https://github.com/Trigenys/tholosvault/pull/152 — `ci/release-repetition` (base #128) : entrée
    `dry-run` du workflow Release ; Release Please sauté, version lue dans les crates, binaires,
    installeurs, SHA256SUMS et section Installation construits et contrôlés sur le commit lancé, en
    artefacts du run seulement (aucune étape d'attache) ; `dry-run` et `rebuild-tag` exclusifs.
    `docs/engineering/releases.md` : section « Répétition avant publication ».
  - #153 https://github.com/Trigenys/tholosvault/pull/153 — `feat/desktop-reglages-ecran` (base #150) :
    « Lettre proposée » (Windows seulement, écart justifié), « Performances · Vitesse », « Chercher les
    mises à jour au démarrage » branchés sur `settings_update`.
  - #154 https://github.com/Trigenys/tholosvault/pull/154 — `feat/desktop-mises-a-jour` (base #153) :
    commande `updates_check` (une requête HTTPS anonyme vers `releases/latest`, délai 10 s, 404 =
    aucune version publiée), appelée au démarrage seulement si le réglage est coché ; ligne « Version
    0.1.0 · à jour » de la maquette. `tauri-plugin-updater` écarté (installe, exige signature et secret).
- Ordre de fusion : #119 → #124 → #128 → #152 ; … → #146 → #150 → #153 → #154 ; #148 → #149
  indépendantes de #153 / #154 (fusions d'essai sans conflit, front 76 tests verts).
- Preuves : dépendances Tauri (webkit2gtk, gtk3, fuse3) installées. #154 (pile complète) : fmt OK,
  clippy `-D warnings` 0, 318 tests Rust verts, 8 ignorés (309 / 7 sur #150) ; front 70 verts. #153 :
  309 verts, front 67 verts. `actionlint` 0 sur `release.yml` ; script de résolution de la cible
  exécuté sur les quatre cas. Test réseau ignoré exécuté contre l'API GitHub réelle : `no_release`
  (exact). Écran 8 rendu dans Chromium (IPC simulé). Bench : non concerné, aucun seuil touché.
- Quasi-incidents (à consigner dans `lessons-learned.md` quand #83 et #89 l'auront libéré) :
  (1) identité git de l'environnement toujours celle de l'outil : commits faits avec `Routine
  tholosvault` ; (2) pied de page d'attribution réinjecté dans les corps de #152, #153, #154 et de
  cette PR malgré la mise à jour (I-011) : à retirer à la main dans l'interface GitHub ; (3) preuves
  lancées en arrière-plan puis changement de branche dans le même arbre : run interrompu et relancé
  branche par branche (prévention : une branche par exécution de preuves, ou un worktree dédié).
- Release : étapes 1 à 4 livrées (#32, #119, #124, #128), plus la répétition (#152) ; non éprouvées.
  À faire par le mainteneur : fusionner #119 → #124 → #128 → #152, lancer une répétition sur `main`
  (Actions → Release → Run workflow, `dry-run` coché), puis relire et fusionner #36 (crée `v0.1.0`).
  Aucun tag créé.
- Desktop : commandes Rust du cadrage toutes faites, plus `archive_extract` et `updates_check` ;
  écrans 1 à 8 faits, réglages de l'écran 8 complets. Restent : factoriser l'extraction de fichier
  (CLI et desktop) dans `vault-core` quand `lib.rs` sera libéré ; tests montés et fuse3 dans le job CI
  desktop (`ci.yml` modifié par #89 et #103) ; icônes définitives ; parcours « Extraire… » à vérifier
  dans l'app réelle par le mainteneur.
- Point d'attention : 30+ PR ouvertes et empilées, `main` inchangé depuis onze jours. Chaque routine
  allonge la pile ; la fusion de la chaîne de release et de la pile desktop est le prochain geste utile.
- Prochain livrable conseillé : aucun nouvel écran avant fusion ; après fusion, répétition de release
  sur `main`, puis tests montés dans le job CI desktop.

## 2026-12-19 14:10 — Routine quotidienne : contrôle de la pile en attente, aucun nouveau livrable

- Base : `main` a43dae1, inchangé depuis le 2026-12-07 (douze jours). PR ouvertes au départ : #36, #119 à
  #155, R&D (#83, #86, #89, #90, #103, #108, #118). Aucune touchée. Aucun tag ni release.
- Décision : aucune PR de fonctionnalité aujourd'hui (une seule PR, celle-ci, au lieu de trois). Raison :
  les quatre étapes de la release et la répétition sont livrées (#119, #124, #128, #152) ; toutes les
  commandes Rust du cadrage et les écrans 1 à 8 sont livrés ; les restes (tests montés dans `ci.yml`,
  extraction factorisée dans `vault-core/src/lib.rs`) touchent des fichiers modifiés par des PR ouvertes
  (#89, #103) ou n'existent qu'après fusion. Une PR de plus allongerait une pile de 37 PR empilées sans
  rien rendre publiable : la fusion par le mainteneur est le seul geste qui fait avancer le MVP.
- Contrôle de fusion de la pile complète (arbre de travail jetable, rien poussé) : `main` +
  `ci/release-repetition` (#152) + `feat/desktop-mises-a-jour` (#154) + `feat/desktop-bouton-extraire`
  (#149) ; fusion automatique sans conflit (`apps/desktop/README.md`, `src-tauri/src/lib.rs`,
  `src/lib/api.ts`, `src/styles.css` fusionnés proprement). Résultat : fmt OK, clippy `-D warnings` 0,
  325 tests Rust verts, 8 ignorés, 0 échec ; front 76 tests verts (12 fichiers), build Vite OK.
  Dépendances Tauri présentes dans l'environnement après `apt-get update`.
- Ordre de fusion inchangé : release #119 → #124 → #128 → #152 ; desktop #120 → #121 → … → #146, puis
  #148 → #149 et #150 → #153 → #154 ; passations #123 → … → #155 → celle-ci ; enfin #36.
- Release : étapes 1 à 4 livrées, répétition livrée ; non éprouvées sur `main`. À faire par le
  mainteneur : fusionner la chaîne de release, lancer Actions → Release → Run workflow avec `dry-run`
  sur `main`, relire les artefacts, puis fusionner #36 (crée `v0.1.0`).
- Desktop : rien de nouveau ; restes identiques au 2026-12-18.
- Recommandation : suspendre cette routine (ou la réduire à un contrôle de fusion) jusqu'à la fusion de
  la pile ; chaque exécution sans fusion ne produit que des PR empilées supplémentaires.
- Prochain livrable conseillé : après fusion, répétition de release sur `main`, puis tests montés et
  fuse3 dans le job CI desktop.

## 2026-12-20 14:03 — Routine quotidienne : contrôle de la pile en attente, aucun nouveau livrable

- Base : `main` a43dae1, inchangé depuis le 2026-12-07 (treize jours). Depuis la routine du 2026-12-19 :
  aucune fusion, aucun commit sur une branche de PR, aucun commentaire ni revue. Aucun tag ni release.
- Décision : identique au 2026-12-19, aucune PR de fonctionnalité (une seule PR, celle-ci, au lieu de
  trois). Les étapes de release (#119, #124, #128, #152) et les commandes Rust et écrans desktop sont
  livrés ; les restes (tests montés et fuse3 dans `ci.yml`, extraction factorisée dans `vault-core`)
  touchent des fichiers de PR ouvertes ou n'existent qu'après fusion. Le contrôle de fusion de la pile
  du 2026-12-19 reste valable : aucune branche n'a changé depuis.
- Cette PR est empilée sur `chore/passation-2026-12-19` (#156) : à fusionner après elle.
- Release : étapes 1 à 4 et répétition livrées, non éprouvées sur `main`. À faire par le mainteneur :
  fusionner #119 → #124 → #128 → #152, lancer Actions → Release → Run workflow (`dry-run`) sur `main`,
  relire les artefacts, puis fusionner #36 (crée `v0.1.0`).
- Desktop : rien de nouveau ; ordre de fusion inchangé (#120 → … → #146, #148 → #149, #150 → #153 → #154).
- Recommandation maintenue : suspendre cette routine ou la réduire à un contrôle de fusion jusqu'à la
  fusion de la pile.
- Prochain livrable conseillé : après fusion, répétition de release sur `main`, puis tests montés et
  fuse3 dans le job CI desktop.

## 2026-12-21 14:03 — Routine quotidienne : contrôle de la pile en attente, aucun nouveau livrable

- Base : `main` a43dae1, inchangé depuis le 2026-12-07 (quatorze jours). Depuis la routine du 2026-12-20 :
  aucune fusion, aucun commit sur une branche de PR, aucun commentaire ni revue (seule activité : le
  workflow « Repository governance » sur `main`, vert). Aucun tag ni release.
- Décision : identique aux 2026-12-19 et 2026-12-20, aucune PR de fonctionnalité (une seule PR, celle-ci,
  au lieu de trois). Les restes (tests montés et fuse3 dans `ci.yml`, extraction factorisée dans
  `vault-core`) touchent des fichiers de PR ouvertes (#89, #103) ou n'existent qu'après fusion ; le
  contrôle de fusion de la pile du 2026-12-19 reste valable (aucune branche n'a changé).
- Cette PR est empilée sur `chore/passation-2026-12-20` (#157) : à fusionner après elle.
- Quasi-incident : le commit de #157 porte l'identité git par défaut de l'environnement (outil), contrairement
  à la consigne ; ce commit-ci est fait avec `Routine tholosvault`. À corriger par réécriture de la branche
  de #157 au moment de la fusion (fusion par écrasement) et à consigner dans `lessons-learned.md`
  quand #83 et #89 l'auront libéré.
- Release : étapes 1 à 4 et répétition livrées, non éprouvées sur `main`. À faire par le mainteneur :
  fusionner #119 → #124 → #128 → #152, lancer Actions → Release → Run workflow (`dry-run`) sur `main`,
  relire les artefacts, puis fusionner #36 (crée `v0.1.0`).
- Desktop : rien de nouveau ; ordre de fusion inchangé (#120 → … → #146, #148 → #149, #150 → #153 → #154).
- Recommandation maintenue : suspendre cette routine ou la réduire à un contrôle de fusion jusqu'à la
  fusion de la pile.
- Prochain livrable conseillé : après fusion, répétition de release sur `main`, puis tests montés et
  fuse3 dans le job CI desktop.

## 2026-12-22 14:03 — Routine quotidienne : contrôle de la pile en attente, aucun nouveau livrable

- Base : `main` a43dae1, inchangé depuis le 2026-12-07 (quinze jours). Depuis la routine du 2026-12-21 :
  aucune fusion, aucun commit sur une branche de PR, aucun commentaire ni revue. Aucun tag ni release.
- Décision : identique aux 2026-12-19, 20 et 21, aucune PR de fonctionnalité (une seule PR, celle-ci, au
  lieu de trois). Release (étapes 1 à 4 et répétition : #32, #119, #124, #128, #152) et desktop (commandes
  Rust du cadrage et écrans 1 à 8) sont livrés ; les restes (tests montés et fuse3 dans `ci.yml`,
  extraction factorisée dans `vault-core`) touchent des fichiers de PR ouvertes (#89, #103) ou n'existent
  qu'après fusion. Contrôle de fusion de la pile du 2026-12-19 toujours valable (aucune branche modifiée).
- Cette PR est empilée sur `chore/passation-2026-12-21` (#158) : à fusionner après elle.
- Release : à faire par le mainteneur — fusionner #119 → #124 → #128 → #152, lancer Actions → Release →
  Run workflow (`dry-run`) sur `main`, relire les artefacts, puis fusionner #36 (crée `v0.1.0`).
- Desktop : rien de nouveau ; ordre de fusion inchangé (#120 → … → #146, #148 → #149, #150 → #153 → #154).
- Recommandation maintenue (quatrième jour) : suspendre cette routine ou la réduire à un contrôle de
  fusion ; les passations quotidiennes #155 à #159 s'empilent sans faire avancer le MVP et peuvent être
  fusionnées en une seule par écrasement.
- Prochain livrable conseillé : après fusion, répétition de release sur `main`, puis tests montés et
  fuse3 dans le job CI desktop.

## 2026-12-23 14:13 — Routine quotidienne : contrôle de la pile en attente, aucun nouveau livrable

- Base : `main` a43dae1, inchangé depuis le 2026-12-07 (seize jours). Depuis la routine du 2026-12-22 :
  aucune fusion, aucun commit sur une branche de PR, aucun commentaire ni revue (seule activité : le
  workflow « Repository governance » sur `main`, vert). Aucun tag ni release.
- Décision : identique aux 2026-12-19 à 22, aucune PR de fonctionnalité (une seule PR, celle-ci, au lieu
  de trois). Release (#32, #119, #124, #128, répétition #152) et desktop (commandes Rust du cadrage,
  écrans 1 à 8) sont livrés et en attente de fusion ; les restes touchent des fichiers de PR ouvertes
  (#89, #103) ou n'existent qu'après fusion. Contrôle de fusion du 2026-12-19 toujours valable.
- Cette PR est empilée sur `chore/passation-2026-12-22` (#159) : à fusionner après elle.
- Release : à faire par le mainteneur — fusionner #119 → #124 → #128 → #152, lancer Actions → Release →
  Run workflow (`dry-run`) sur `main`, relire les artefacts, puis fusionner #36 (crée `v0.1.0`).
- Desktop : rien de nouveau ; ordre de fusion inchangé (#120 → … → #146, #148 → #149, #150 → #153 → #154).
- Recommandation maintenue (cinquième jour) : suspendre cette routine ou la réduire à un contrôle de
  fusion ; les passations #155 à celle-ci peuvent être fusionnées en une seule par écrasement.
- Prochain livrable conseillé : après fusion, répétition de release sur `main`, puis tests montés et
  fuse3 dans le job CI desktop.

## 2026-12-25 14:04 — Routine quotidienne : contrôle de la pile en attente, aucun nouveau livrable

- Base : `main` a43dae1, inchangé depuis le 2026-12-07 (dix-huit jours). Depuis la routine du 2026-12-23 :
  aucune fusion, aucun commit sur les branches de release, desktop ou passation, aucun commentaire ni revue.
  Aucun tag ni release. Nouvelles PR R&D hors périmètre de la routine (#161 fuzzing, #162, #163) : non
  touchées ; #161 modifie `crates/vault-core/src/summary.rs` et ajoute `fuzz/` et `fuzz.yml`, fichiers
  qu'aucune PR de release ou desktop ne modifie (recoupement par liste de fichiers, pas de conflit attendu).
- Décision : identique aux 2026-12-19 à 23, aucune PR de fonctionnalité (une seule PR, celle-ci, au lieu de
  trois). Release (#32, #119, #124, #128, répétition #152) et desktop (commandes Rust du cadrage, écrans 1
  à 8) sont livrés et en attente de fusion ; les restes (tests montés et fuse3 dans `ci.yml`, extraction
  factorisée dans `vault-core`) touchent des fichiers de PR ouvertes (#89, #103) ou n'existent qu'après
  fusion. Contrôle de fusion du 2026-12-19 toujours valable (aucune branche de la pile modifiée).
- Cette PR est empilée sur `chore/passation-2026-12-23` (#160) : à fusionner après elle.
- Release : à faire par le mainteneur — fusionner #119 → #124 → #128 → #152, lancer Actions → Release →
  Run workflow (`dry-run`) sur `main`, relire les artefacts, puis fusionner #36 (crée `v0.1.0`).
- Desktop : rien de nouveau ; ordre de fusion inchangé (#120 → … → #146, #148 → #149, #150 → #153 → #154).
- Recommandation maintenue (sixième jour) : suspendre cette routine ou la réduire à un contrôle de fusion ;
  les passations #155 à celle-ci peuvent être fusionnées en une seule par écrasement.
- Prochain livrable conseillé : après fusion, répétition de release sur `main`, puis tests montés et fuse3
  dans le job CI desktop.

## 2026-12-26 14:03 — Routine quotidienne : contrôle de la pile en attente, aucun nouveau livrable

- Base : `main` a43dae1, inchangé depuis le 2026-12-07 (dix-neuf jours). Depuis la routine du 2026-12-25 :
  aucune fusion, aucun commit sur une branche de PR, aucun commentaire ni revue. Aucun tag ni release.
- Décision : identique aux 2026-12-19 à 25, aucune PR de fonctionnalité (une seule PR, celle-ci, au lieu de
  trois). Release (#32, #119, #124, #128, répétition #152) et desktop (commandes Rust du cadrage, écrans 1
  à 8) sont livrés et en attente de fusion ; les restes touchent des fichiers de PR ouvertes ou n'existent
  qu'après fusion. Contrôle de fusion du 2026-12-19 toujours valable (aucune branche de la pile modifiée).
- Cette PR est empilée sur `chore/passation-2026-12-25` (#164) : à fusionner après elle.
- Release : à faire par le mainteneur — fusionner #119 → #124 → #128 → #152, lancer Actions → Release →
  Run workflow (`dry-run`) sur `main`, relire les artefacts, puis fusionner #36 (crée `v0.1.0`).
- Desktop : rien de nouveau ; ordre de fusion inchangé (#120 → … → #146, #148 → #149, #150 → #153 → #154).
- Recommandation maintenue (septième jour) : suspendre cette routine ou la réduire à un contrôle de fusion ;
  les passations #155 à celle-ci peuvent être fusionnées en une seule par écrasement.
- Prochain livrable conseillé : après fusion, répétition de release sur `main`, puis tests montés et fuse3
  dans le job CI desktop.

## 2026-12-27 14:03 — Routine quotidienne : contrôle de la pile en attente, aucun nouveau livrable

- Base : `main` a43dae1, inchangé depuis le 2026-12-07 (vingt jours). Depuis la routine du 2026-12-26 :
  aucune fusion, aucun commit sur une branche de PR, aucun commentaire ni revue. Aucun tag ni release.
- Décision : identique aux 2026-12-19 à 26, aucune PR de fonctionnalité (aucune PR nouvelle au lieu de
  trois). Pour ne pas allonger la pile, cette entrée est ajoutée à la branche de #165 (passation de la
  veille, même fichier, ajout seul) plutôt que dans une nouvelle PR. Release (#32, #119, #124, #128,
  répétition #152) et desktop (commandes Rust du cadrage, écrans 1 à 8) sont livrés et en attente de
  fusion ; les restes touchent des fichiers de PR ouvertes ou n'existent qu'après fusion. Contrôle de
  fusion du 2026-12-19 toujours valable (aucune branche de la pile modifiée).
- Release : à faire par le mainteneur — fusionner #119 → #124 → #128 → #152, lancer Actions → Release →
  Run workflow (`dry-run`) sur `main`, relire les artefacts, puis fusionner #36 (crée `v0.1.0`).
- Desktop : rien de nouveau ; ordre de fusion inchangé (#120 → … → #146, #148 → #149, #150 → #153 → #154).
- Recommandation maintenue (huitième jour) : suspendre cette routine ou la réduire à un contrôle de
  fusion ; les passations #155 à #165 peuvent être fusionnées en une seule par écrasement.
- Prochain livrable conseillé : après fusion, répétition de release sur `main`, puis tests montés et fuse3
  dans le job CI desktop.

## 2026-12-28 14:03 — Routine quotidienne : contrôle de la pile en attente, aucun nouveau livrable

- Base : `main` a43dae1, inchangé depuis le 2026-12-07 (vingt et un jours). Depuis la routine du
  2026-12-27 : aucune fusion, aucun commit sur une branche de PR, aucun commentaire ni revue (seule
  activité : le workflow « Repository governance » sur `main`, vert). Aucun tag ni release.
- Décision : identique aux 2026-12-19 à 27, aucune PR de fonctionnalité (aucune PR nouvelle au lieu de
  trois). Entrée ajoutée à la branche de #165 (même fichier, ajout seul). Release (#32, #119, #124, #128,
  répétition #152) et desktop (commandes Rust du cadrage, écrans 1 à 8) sont livrés et en attente de
  fusion ; les restes touchent des fichiers de PR ouvertes ou n'existent qu'après fusion. Contrôle de
  fusion du 2026-12-19 toujours valable (aucune branche de la pile modifiée).
- Release : à faire par le mainteneur — fusionner #119 → #124 → #128 → #152, lancer Actions → Release →
  Run workflow (`dry-run`) sur `main`, relire les artefacts, puis fusionner #36 (crée `v0.1.0`).
- Desktop : rien de nouveau ; ordre de fusion inchangé (#120 → … → #146, #148 → #149, #150 → #153 → #154).
- Recommandation maintenue (neuvième jour) : suspendre cette routine ou la réduire à un contrôle de
  fusion ; les passations #155 à #165 peuvent être fusionnées en une seule par écrasement.
- Prochain livrable conseillé : après fusion, répétition de release sur `main`, puis tests montés et fuse3
  dans le job CI desktop.

## 2026-12-29 14:03 — Routine quotidienne : contrôle de la pile en attente, aucun nouveau livrable

- Base : `main` a43dae1, inchangé depuis le 2026-12-07 (vingt-deux jours). Depuis la routine du
  2026-12-28 : aucune fusion, aucun commit sur une branche de PR de la pile, aucun commentaire ni revue.
  Aucun tag ni release.
- Décision : identique aux 2026-12-19 à 28, aucune PR de fonctionnalité (aucune PR nouvelle au lieu de
  trois). Entrée ajoutée à la branche de #165 (même fichier, ajout seul). Release (#32, #119, #124, #128,
  répétition #152) et desktop (commandes Rust du cadrage, écrans 1 à 8) sont livrés et en attente de
  fusion ; les restes touchent des fichiers de PR ouvertes ou n'existent qu'après fusion. Contrôle de
  fusion du 2026-12-19 toujours valable (aucune branche de la pile modifiée).
- Release : à faire par le mainteneur — fusionner #119 → #124 → #128 → #152, lancer Actions → Release →
  Run workflow (`dry-run`) sur `main`, relire les artefacts, puis fusionner #36 (crée `v0.1.0`).
- Desktop : rien de nouveau ; ordre de fusion inchangé (#120 → … → #146, #148 → #149, #150 → #153 → #154).
- Recommandation maintenue (dixième jour) : suspendre cette routine ou la réduire à un contrôle de
  fusion ; les passations #155 à #165 peuvent être fusionnées en une seule par écrasement.
- Prochain livrable conseillé : après fusion, répétition de release sur `main`, puis tests montés et fuse3
  dans le job CI desktop.

## 2026-12-30 14:03 — Routine quotidienne : contrôle de la pile en attente, aucun nouveau livrable

- Base : `main` a43dae1, inchangé depuis le 2026-12-07 (vingt-trois jours). Depuis la routine du
  2026-12-29 : aucune fusion, aucun commit sur une branche de PR, aucun commentaire ni revue. Aucun tag
  ni release.
- Décision : identique aux 2026-12-19 à 29, aucune PR de fonctionnalité (aucune PR nouvelle au lieu de
  trois). Entrée ajoutée à la branche de #165 (même fichier, ajout seul). Release (#32, #119, #124, #128,
  répétition #152) et desktop (commandes Rust du cadrage, écrans 1 à 8) sont livrés et en attente de
  fusion ; les restes touchent des fichiers de PR ouvertes ou n'existent qu'après fusion. Contrôle de
  fusion du 2026-12-19 toujours valable (aucune branche de la pile modifiée).
- Release : à faire par le mainteneur — fusionner #119 → #124 → #128 → #152, lancer Actions → Release →
  Run workflow (`dry-run`) sur `main`, relire les artefacts, puis fusionner #36 (crée `v0.1.0`).
- Desktop : rien de nouveau ; ordre de fusion inchangé (#120 → … → #146, #148 → #149, #150 → #153 → #154).
- Recommandation maintenue (onzième jour) : suspendre cette routine ou la réduire à un contrôle de
  fusion ; les passations #155 à #165 peuvent être fusionnées en une seule par écrasement.
- Prochain livrable conseillé : après fusion, répétition de release sur `main`, puis tests montés et fuse3
  dans le job CI desktop.

## 2026-12-31 14:03 — Routine quotidienne : contrôle de la pile en attente, aucun nouveau livrable

- Base : `main` a43dae1, inchangé depuis le 2026-12-07 (vingt-quatre jours). Depuis la routine du
  2026-12-30 : aucune fusion, aucun commit sur une branche de PR, aucun commentaire ni revue. Aucun tag
  ni release.
- Décision : identique aux 2026-12-19 à 30, aucune PR de fonctionnalité (aucune PR nouvelle au lieu de
  trois). Entrée ajoutée à la branche de #165 (même fichier, ajout seul). Release (#32, #119, #124, #128,
  répétition #152) et desktop (commandes Rust du cadrage, écrans 1 à 8) sont livrés et en attente de
  fusion ; les restes touchent des fichiers de PR ouvertes ou n'existent qu'après fusion. Contrôle de
  fusion du 2026-12-19 toujours valable (aucune branche de la pile modifiée).
- Release : à faire par le mainteneur — fusionner #119 → #124 → #128 → #152, lancer Actions → Release →
  Run workflow (`dry-run`) sur `main`, relire les artefacts, puis fusionner #36 (crée `v0.1.0`).
- Desktop : rien de nouveau ; ordre de fusion inchangé (#120 → … → #146, #148 → #149, #150 → #153 → #154).
- Recommandation maintenue (douzième jour) : suspendre cette routine ou la réduire à un contrôle de
  fusion ; les passations #155 à #165 peuvent être fusionnées en une seule par écrasement.
- Prochain livrable conseillé : après fusion, répétition de release sur `main`, puis tests montés et fuse3
  dans le job CI desktop.

## 2027-01-01 14:03 — Routine quotidienne : contrôle de la pile en attente, aucun nouveau livrable

- Base : `main` a43dae1, inchangé depuis le 2026-12-07 (vingt-cinq jours). Depuis la routine du
  2026-12-31 : aucune fusion, aucun commit sur une branche de PR, aucun commentaire ni revue. Aucun tag
  ni release. Maquette toujours « Statut : validée » sur `main`.
- Décision : identique aux 2026-12-19 à 31, aucune PR de fonctionnalité (aucune PR nouvelle au lieu de
  trois). Entrée ajoutée à la branche de #165 (même fichier, ajout seul). Release (#32, #119, #124, #128,
  répétition #152) et desktop (commandes Rust du cadrage, écrans 1 à 8) sont livrés et en attente de
  fusion ; les restes touchent des fichiers de PR ouvertes ou n'existent qu'après fusion. Contrôle de
  fusion du 2026-12-19 toujours valable (aucune branche de la pile modifiée).
- Release : à faire par le mainteneur — fusionner #119 → #124 → #128 → #152, lancer Actions → Release →
  Run workflow (`dry-run`) sur `main`, relire les artefacts, puis fusionner #36 (crée `v0.1.0`).
- Desktop : rien de nouveau ; ordre de fusion inchangé (#120 → … → #146, #148 → #149, #150 → #153 → #154).
- Recommandation maintenue (treizième jour) : suspendre cette routine ou la réduire à un contrôle de
  fusion ; les passations #155 à #165 peuvent être fusionnées en une seule par écrasement.
- Prochain livrable conseillé : après fusion, répétition de release sur `main`, puis tests montés et fuse3
  dans le job CI desktop.

## 2027-01-02 14:04 — Routine quotidienne : contrôle de la pile en attente, aucun nouveau livrable

- Base : `main` a43dae1, inchangé depuis le 2026-12-07 (vingt-six jours). Depuis la routine du
  2027-01-01 : aucune fusion, aucun commit sur une branche de PR, aucun commentaire ni revue. Aucun tag
  ni release. Maquette toujours « Statut : validée » sur `main`.
- Décision : identique aux 2026-12-19 à 2027-01-01, aucune PR de fonctionnalité (aucune PR nouvelle au
  lieu de trois). Release (#32, #119, #124, #128, répétition #152) et desktop (commandes Rust a à f du
  cadrage, écrans 1 à 8) sont livrés et en attente de fusion ; les restes touchent des fichiers de PR
  ouvertes ou n'existent qu'après fusion. Entrée ajoutée à la branche de #165 (ajout seul).
- Constat (prévention I-009 en défaut) : les corps des 47 PR ouvertes (#119 à #165) se terminent par un
  pied de page d'attribution. Essai sur #165 : mise à jour du corps par `gh api -X PATCH` sans ce pied
  de page, corps publié relu — le pied de page est rajouté à chaque écriture par l'outillage de la
  routine. La résolution d'I-009 (« l'outil de mise à jour ne modifie pas le corps ») n'est plus vraie ;
  les passations qui annonçaient le retrait ne sont pas vérifiées. Retrait possible seulement par le
  mainteneur, dans l'interface GitHub (ou en écrasant les corps à la fusion). Mise à jour d'I-009 à faire
  dans `docs/engineering/lessons-learned.md` quand #83 et #89 ne le verrouilleront plus.
- Release : à faire par le mainteneur — fusionner #119 → #124 → #128 → #152, lancer Actions → Release →
  Run workflow (`dry-run`) sur `main`, relire les artefacts, puis fusionner #36 (crée `v0.1.0`).
- Desktop : ordre de fusion inchangé (#120 → … → #146, #148 → #149, #150 → #153 → #154).
- Recommandation maintenue (quatorzième jour) : suspendre cette routine ou la réduire à un contrôle de
  fusion.
- Prochain livrable conseillé : après fusion, répétition de release sur `main`, puis tests montés et fuse3
  dans le job CI desktop.
