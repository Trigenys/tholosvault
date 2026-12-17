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
| `src-tauri/src/library.rs` | Bibliothèque : chemins des archives connues (`library.json`, schéma `tholos-desktop-library/1`) |
| `src-tauri/capabilities/` | Droits de la fenêtre : noyau Tauri et sélecteur de fichiers (ouverture seule), aucune origine distante |
| `src-tauri/tests/` | Commandes appelées directement et à travers l'IPC simulé de Tauri |

Base : `create-tauri-app` 4.7.5, modèle `react-ts`, gestionnaire `pnpm`. Icônes : celles du modèle,
à remplacer par l'identité tholosvault.

## Écrans

| Écran (§4.1) | État |
|---|---|
| Coquille (navigation, versions du cœur en pied de page) | fait |
| Mes archives (écran 1) : recherche, tri, état « En bon état » / « À réparer » / « À contrôler » / « Ouverte sur … » / « Ne s'ouvre plus », dernier contrôle en phrase simple (« il y a 2 h · tout va bien »), action par ligne Ouvrir / Fermer / Réparer / Retirer de la liste, bandeau pour une archive à réparer, état du composant d'ouverture dans la barre latérale | fait (`src/screens/Library.tsx`) |
| Ouvrir une archive (sélecteur système, `.vault` / `.tholos`, ou chemin saisi) | fait |
| Détail · en-tête (fichiers, tailles, ratio, parité, racine), état (« En bon état » / « À réparer » / « À contrôler ») et dernier contrôle en phrase simple (« Hier · tout va bien ») rangés dans la bibliothèque, onglet Contenu (arborescence) ; onglet « État de santé » : mène à « Contrôler l'archive » (écran 5), comme dans la maquette | fait (`src/screens/ArchiveDetail.tsx`, `src/lib/health.ts` partagé avec Mes archives) |
| Détail · « Extraire… » (écran 4) : sélecteur de dossier système, recopie du dossier affiché (toute l'archive depuis la racine), barre de progression, fichier en cours, « Arrêter » (fichiers terminés gardés, aucun fichier partiel), bilan en phrase simple ; fichiers non extraits listés avec accès à « Contrôler l'archive » ; relancer vers le même dossier ne recopie que ce qui manque | fait (`src/screens/ArchiveDetail.tsx`, `archive_extract`, `archive_extract_cancel`) |
| Nouvelle archive (assistant 4 étapes : dossier, type de contenu, réserve de secours 3 / 5 / 10 %, récapitulatif ; création hors du fil de l'UI, ajout à la bibliothèque) | fait |
| Contrôler l'archive (écran 5) : rapide / complet (complet par défaut, lancé à l'arrivée), progression, « Annuler », bilan (parties intactes / endommagées, durée), carte des parties (≤ 400 cases, chacune regroupant une plage de morceaux ; réserve de secours en bleu), fichiers touchés, accès à Réparer ; accès depuis « Contrôler » du détail | fait (`src/screens/Check.tsx`) |
| Réparer (écran 6) : source « la réserve de secours » (« une autre copie » désactivée, V1), confirmation « Réparer maintenant », copie de sécurité préalable toujours faite, bilan réparés / non récupérables, tableau Fichier · Problème · Résultat, « Contrôler à nouveau » ; accès depuis « Réparer » de l'écran 5 | fait (`src/screens/Repair.tsx`) |
| Ouvrir comme un lecteur / Fermer (écran 7) : lecture seule imposée, lettre du lecteur sous Windows (« Automatique » ou E: à Z:), lecteurs ouverts avec « Afficher dans l'Explorateur » (gestionnaire de fichiers hors Windows) et « Fermer », aide « Impossible de fermer ? », état du composant d'ouverture dans la barre latérale (absent : marche à suivre et « Relancer la détection ») ; accès par « Ouvrir » de Mes archives et « Ouvrir comme lecteur » du détail | fait (`src/screens/Mount.tsx`) |
| Premier lancement (écran 2) : trois étapes « Bienvenue », « Composant d’ouverture » (état détecté, « Installer (1 minute) » ouvre la page officielle de WinFsp ; fuse3 : marche à suivre ; « Relancer la détection » ; « Bon à savoir pour les joueurs »), « C’est prêt » (« Créer ma première archive », « Aller à Mes archives ») ; proposé tant que l'accueil n'a pas été terminé et que la bibliothèque est vide | fait (`src/screens/Onboarding.tsx`) |
| Détection du composant d'ouverture (écrans 2 et 8 : pilote de montage) | fait (`mount_driver_status`) ; affichée sur les écrans 1, 2, 7 et 8 |
| Nouvelle archive : progression par étape et « Arrêter » (écran 3) : étapes annoncées par le cœur (lecture et compression avec pourcentage, rangement des fichiers, réserve de secours, finalisation), temps restant estimé d'après le débit observé, « Arrêter » (rien n'est créé ni remplacé) | fait (`src/screens/NewArchive.tsx`, `archive_create` avec `onEvent`, `archive_create_cancel`) |
| Réglages et aide (écran 8) : composant d'ouverture (« Vérifier »), statistiques anonymes (désactivées par défaut), version ; fichier de diagnostic (« Créer le fichier », « Voir le contenu » avant envoi) ; historique du jour en phrases simples ; « Réglages » et « Aide et support » mènent à cet écran | fait (`src/screens/Settings.tsx`) ; performances, lettre proposée, mises à jour : à faire côté Rust d'abord |

## Commandes Tauri

| Commande | Rôle | Cœur appelé |
|---|---|---|
| `app_info` | Versions de l'app et du format | `vault_core::format` |
| `archive_overview(path)` | Bilan d'une archive, sans décompression | `Archive::summary` |
| `list_entries(path)` | Table des fichiers (chemin, taille, morceaux, racine) | `Archive::files` |
| `library_list` / `library_add(path)` / `library_remove(path)` | Bibliothèque persistée ; l'ajout ouvre l'archive d'abord, le retrait ne touche jamais au fichier | `Archive::open` |
| `folder_stats(path)` | Fichiers et taille d'un dossier avant archivage | `scan_dir` |
| `archive_create(request, onEvent?)` | Crée une archive (profil de contenu, réserve de secours), refuse d'écraser sans `replace`, puis l'ajoute à la bibliothèque ; hors du fil de l'UI ; si `onEvent` (`Channel`) est fourni, événements `started` (étapes prévues), `progress` (≤ 200, fichiers et octets lus), `step` (`tables`, `reserve`, `finishing`), `finished`, `cancelled` ; renvoie `null` si annulée (rien créé ni remplacé) | `ContentProfile::pack_options`, `writer::pack_dir_progress` |
| `archive_create_cancel(dest)` | Demande l'arrêt de la création vers `dest` (vrai s'il y en avait une) ; le calcul de la réserve de secours, une fois commencé, va à son terme avant l'arrêt | — |
| `history_list(limit?)` / `history_clear()` | Historique en phrases simples (écran 8) : création, création annulée, contrôle, réparation, extraction, extraction arrêtée, ouverture comme un lecteur, fermeture ; le plus récent d'abord, 500 entrées au plus, `history.json` ; sans contenu, racine ni empreinte. Un échec d'écriture de l'historique n'échoue jamais l'action | — |
| `archive_check(path, mode, onEvent)` | Contrôle rapide (`"quick"` : tables, CRC des shards, 64 morceaux) ou complet (`"full"`), hors du fil de l'UI ; événements sur un `Channel` ; renvoie le bilan ou `null` si annulé | `Archive::verify_quick_with`, `verify_with`, `files_using_chunks` |
| `archive_check_cancel(path)` | Demande l'arrêt du contrôle en cours (vrai s'il y en avait un) | — |
| `archive_extract(path, dest, selection, onEvent)` | « Extraire… » (écran 4) : recopie toute l'archive (`selection` vide) ou les fichiers et dossiers choisis (chemins de `list_entries`, dossier sans barre initiale) dans `dest` (dossier complet, créé s'il manque) ; en flux, idempotent, jamais de fichier tronqué ; événements sur un `Channel` ; renvoie le bilan ou `null` si arrêtée | `Archive::select`, `read_chunk`, `merkle::file_content_matches`, `path::components` |
| `archive_extract_cancel(path)` | Demande l'arrêt de l'extraction en cours (vrai s'il y en avait une) ; vérifié après chaque morceau | — |
| `archive_repair(request)` | Répare par la réserve de secours locale, copie de sécurité préalable sur demande, bilan réparés / non récupérables | `Archive::verify`, `scan_file`, `repair_file` |
| `mount_driver_status()` | Détecte le composant d'ouverture (fuse3, WinFsp ; macOS non pris en charge), sans effet de bord | `vault_mount::probe` |
| `driver_open_install_page()` | Ouvre la page d'installation officielle du composant d'ouverture dans le navigateur (WinFsp : `https://winfsp.dev/rel/`) et renvoie son adresse ; sinon la marche à suivre (fuse3 par le gestionnaire de paquets, composant déjà installé, macOS). Seule une adresse connue du module `driver` peut être ouverte | `vault_mount::probe`, `tauri-plugin-opener` (`open_url`) |
| `first_run_status()` / `first_run_complete()` | Premier lancement (écran 2) : `{completed, completed_at}` ; terminé si le marqueur `first_run.json` (à côté de `settings.json`, schéma `tholos-desktop-first-run/1`) existe ou si la bibliothèque contient une archive ; marqueur illisible = accueil reproposé ; `first_run_complete` est idempotent (date de la première fin conservée) ; « Rétablir les réglages par défaut » ne relance pas l'accueil | — |
| `archive_mount(request)` / `archive_unmount(path)` / `mounts_list()` | Ouvre une archive comme un lecteur en lecture seule, la ferme, liste les lecteurs ouverts | `VaultFs::open`, `vault_mount::probe`, `mount`, `MountHandle::unmount` |
| `mount_reveal(path)` | Ouvre le lecteur d'une archive ouverte par l'app dans le gestionnaire de fichiers ; renvoie l'emplacement (`T:\` sous Windows). Refus actionnable si l'archive n'est pas ouverte ; aucun autre chemin ne peut être ouvert | `tauri-plugin-opener` (`open_path`), côté Rust seulement : aucune permission `opener:*` accordée au front |

Contrôle (`src/check.rs`) — événements `CheckEvent`, champ `event` :

| `event` | Champs | Usage |
|---|---|---|
| `started` | `mode`, `chunk_count`, `planned` | dimensionner la carte des morceaux et la barre |
| `progress` | `done`, `planned`, `checked` (indices), `damaged` (indices abîmés du lot) | colorier la carte (au plus 200 lots par contrôle) |
| `finished` | `report` (`CheckReport`) | bilan |
| `cancelled` | `done` | annulation, archive inchangée |

`CheckReport` : `mode`, `escalated` (le rapide a tout relu après un shard abîmé), `chunk_count`,
`chunks_checked`, `damaged_chunks`, `affected_files`, `archive_root_ok`, `healthy`, `repairable`,
`has_parity`, `damaged_parity_shards`, `damaged_trailer_copies`, `elapsed_ms`, `message` (phrase
prête à afficher, vocabulaire de la maquette : « partie abîmée », « réserve de secours »).

Réparation (`src/repair.rs`) — `RepairRequest` : `{"path": "…", "backup": true}`. `RepairOutcome` :
`status` (`nothing_to_do`, `repaired`, `unrepairable`), `damaged_chunks`, `repaired_files`,
`unrecoverable_files`, `patched_shards`, `trailer_copies_restored`, `healthy_after`, `backup_path`
(`nom.avant-reparation.vault`, puis `-2`, `-3`… : jamais d'écrasement), `message`. Une archive trop
abîmée ou sans réserve donne `unrepairable` sans aucune écriture ni copie ; une erreur n'est renvoyée
que si le fichier est introuvable, illisible ou si l'écriture échoue. Non annulable : le cœur écrit une
copie temporaire puis la renomme. Coût : un contrôle complet avant, la réparation (qui relit
l'archive) et son contrôle après. Source « autre copie » de la maquette : V1.

Extraction (`src/extract.rs`) — même comportement que `tholos extract` : chaque fichier est écrit
morceau par morceau (mémoire bornée par un morceau, chaque morceau vérifié par son empreinte) dans
`<nom>.tholos-part`, renommé seulement une fois complet. Un fichier déjà présent, de même taille et
dont chaque morceau a l'empreinte attendue, n'est pas réécrit : relancer ne refait que ce qui manque
ou diffère. Événements `ExtractEvent`, champ `event` :

| `event` | Champs | Usage |
|---|---|---|
| `started` | `files_total`, `bytes_total` | dimensionner la barre |
| `progress` | `files_done`, `files_total`, `bytes_done`, `bytes_total`, `current` (chemin d'archive) | barre et fichier en cours (au plus 200 par extraction, plus le dernier) ; `bytes_done` compte aussi les fichiers déjà à jour |
| `finished` | `report` (`ExtractReport`) | bilan |
| `cancelled` | `files_done`, `bytes_done` | arrêt : fichiers terminés en place, aucun fichier partiel |

`ExtractReport` : `dest`, `files_total`, `extracted`, `up_to_date`, `failed` (`[{path, reason}]` :
partie abîmée, écriture refusée…), `bytes_written`, `elapsed_ms`, `ok`, `message` (phrase prête à
afficher ; en cas d'échec, renvoi vers « Contrôler » puis « Réparer »). Un fichier abîmé n'arrête pas
les autres et ne laisse aucune copie tronquée. Refus avant toute écriture : archive introuvable ou
illisible, destination relative ou qui est un fichier, sélection absente de l'archive ou qui sortirait
du dossier. Les chemins d'archive passent par `vault_core::path::components`.

Composant d'ouverture (`src/driver.rs`) — `mount_driver_status()` renvoie toujours un `DriverStatus`
(jamais d'erreur) : `state` (`ready`, `missing`, `unsupported`), `os`, `driver` (`fuse3`, `WinFsp`,
`macFUSE`), `message` (phrase prête à afficher), `install_hint`, `install_url`
(`https://winfsp.dev/rel/` sous Windows), `detail` (cause technique, pour « Détails techniques »).
Adaptateur de `vault_mount::probe`, sans effet de bord : appelable à chaque affichage. macOS :
`unsupported` (aucun adaptateur macFUSE dans `vault-mount`), repli « Extraire… ». La crate active les
features `fuse` et `winfsp` de `vault-mount` comme `vault-cli` ; sous Windows, `build.rs` lie WinFsp en
différé : l'app démarre sans le pilote.

Lecteurs (`src/mount.rs`) — `MountRequest` : `{"path": "…", "mountpoint": null}`. Sans `mountpoint`,
l'app choisit : première lettre libre à partir de `T:` sous Windows, sinon un dossier
`lecteurs/<nom>` dans le cache de l'app (créé, puis retiré à la fermeture). Un dossier fourni doit
exister et être vide. `MountInfo` : `path`, `mountpoint`, `read_only` (toujours vrai), `backend`
(`FUSE`, `WinFsp`), `files`, `bytes`, `mounted_at` (secondes Unix). `UnmountOutcome` : `path`,
`mountpoint`, `removed_mountpoint`, `message`. Ordre des refus, sans effet de bord : archive
introuvable, déjà ouverte, illisible (« contrôlez-la »), pilote absent (renvoi vers Réglages et
aide ou « Extraire… »), emplacement non vide. « Impossible de fermer ? » : si des fichiers du lecteur
sont ouverts, `archive_unmount` échoue avec la marche à suivre et le lecteur **reste listé** ; une
nouvelle tentative passe par `fusermount3 -u` (Linux ; le démontage WinFsp n'échoue pas). La sortie
de l'app ferme tous les lecteurs (`RunEvent::Exit`). Les lecteurs démontés de l'extérieur
disparaissent de `mounts_list`.

Réglages (`src/settings.rs`, écran 8) — `settings_get()`, `settings_update(settings)`,
`settings_reset()` renvoient `Settings` : `default_profile` (`mixed`, `documents`, `compressed`,
proposé par « Nouvelle archive »), `default_reserve_percent` (3, 5 ou 10), `mount_dir` (dossier des
lecteurs hors Windows ; `null` : `lecteurs/` du cache de l'app ; utilisé par `archive_mount`),
`usage_statistics` (faux par défaut ; aucune statistique n'est collectée ni envoyée dans cette
version, le réglage enregistre le choix). Fichier `settings.json` (schéma
`tholos-desktop-settings/1`, écriture atomique, clé absente = valeur par défaut). Une valeur invalide
est refusée avec un message et rien n'est écrit ; un fichier illisible est signalé (« Rétablir les
réglages par défaut »), jamais écrasé par une lecture.

Fichier de diagnostic (`src/diagnostics.rs`) — `diagnostics_report()` renvoie `DiagnosticReport`
(aperçu) ; `diagnostics_export(dest)` l'écrit en JSON lisible et renvoie `{path, bytes}`. Contenu
(schéma `tholos-desktop-diagnostic/1`) : versions (`app`), système (`os`, `arch`, `family`),
composant d'ouverture (`driver`), réglages, pour chaque archive de la liste son nom, son état et
quelques chiffres (`files`, `archive_bytes`, `parity_percent`, `error`), lecteurs ouverts (nom,
pilote, taille). Sans secrets : ni contenu, ni noms de fichiers internes, ni racine d'archive,
emplacement des lecteurs ouverts omis, dossier personnel remplacé par `~` dans tous les chemins et messages.
Rien n'est envoyé : la personne choisit où l'enregistrer. Des réglages ou une liste illisibles
n'empêchent pas le rapport (`settings_error`, `library_error`).

Dernier contrôle (`src/library.rs`) — chaque `LibraryItem` porte `last_check` (`at` en secondes
Unix, `source` : `quick_check`, `full_check` ou `repair`, `healthy`, `repairable`, `damaged_chunks`,
`affected_files`, `file_len`, `file_modified_ms`), `stale` et `status` : `healthy` (« En bon état »),
`needs_repair` (« À réparer »), `unchecked` (jamais contrôlée, ou fichier modifié depuis : taille ou
date différentes, `stale` vrai), `unreadable`. `archive_check` (bilan complet, pas un contrôle annulé)
et `archive_repair` rangent leur résultat si l'archive est dans la bibliothèque ; contrôler une
archive hors de la liste n'y ajoute rien. Une altération silencieuse du disque ne change ni la taille
ni la date : seul un nouveau contrôle la révèle. Clé `checks` ajoutée au fichier (schéma inchangé,
fichiers antérieurs lus tels quels) ; retirer une archive oublie son contrôle.

La bibliothèque est rangée dans le dossier de données de l'app (`library.json`, écriture atomique) ; elle ne
contient que des chemins, les chiffres sont relus dans l'archive à chaque affichage. Un fichier illisible
est signalé, jamais écrasé.

## Prérequis

- Rust stable (MSRV de la crate : 1.92, imposée par `tauri` 2.13), Node 22, pnpm 10.
- Linux : `libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`
  (voir les prérequis Tauri 2) ; à l'exécution, le sélecteur de fichiers passe par `xdg-desktop-portal`
  (présent sur GNOME, KDE et la plupart des bureaux ; sinon, saisir le chemin de l'archive). Windows : WebView2 (présent sur Windows 10/11). macOS : Xcode CLT.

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
