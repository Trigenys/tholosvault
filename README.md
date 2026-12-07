# tholosvault

**Archives montables, vérifiables et dédupliquées.** Un format ouvert et un CLI, `tholos`, by Trigenys Group.

[![CI](https://github.com/Trigenys/tholosvault/actions/workflows/ci.yml/badge.svg)](https://github.com/Trigenys/tholosvault/actions/workflows/ci.yml)
[![Licence Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](rust-toolchain.toml)

Pour lire un seul fichier dans une archive classique, il faut tout extraire : un quart d'heure, un disque
plein. Avec tholosvault, on branche l'archive, on ne l'ouvre pas. Chaque morceau se lit seul, chaque octet
est vérifiable, et une archive abîmée se répare sans retéléchargement.

## Pourquoi tholosvault

| Promesse | Comment |
|---|---|
| **Lire sans extraire** | Chaque morceau est compressé à part et localisé par un index en clair lisible par mmap : un accès ne décompresse que les morceaux concernés (128 KiB en moyenne avec le profil par défaut). |
| **Dédupliquer sans configurer** | La découpe par contenu (FastCDC) coupe là où les données le décident. Les fichiers d'une archive partagent leurs morceaux identiques ; les frontières stables facilitent la comparaison entre versions. |
| **Prouver l'intégrité** | Une empreinte BLAKE3 par morceau, une racine de Merkle par fichier et pour l'archive. Un octet abîmé est localisé au morceau près. |
| **Réparer sans retélécharger** | Parité Reed-Solomon (5 % par défaut) : reconstruction dans la limite de la redondance disponible, par copie temporaire puis renommage. |
| **Reproduire au bit près** | Même entrée, même archive. Deux `pack` du même dossier donnent le même fichier, donc la même racine. |

Cibles prioritaires : bibliothèques de jeux solo, indé et rétro (mods, émulateurs), artefacts de CI et arbres
de sources, archives documentaires et photothèques.

## Ce qui marche aujourd'hui

Le cœur Rust `vault-core` et le CLI `tholos` implémentent le format v1 :

- `tholos pack` : découpe FastCDC (64–256 KiB), zstd par morceau, Merkle BLAKE3, parité Reed-Solomon, trailer
  répliqué protégé par CRC32C ; écriture atomique (`<archive>.tholos-tmp` puis renommage : un échec laisse
  l'archive précédente intacte) et idempotente (la cible n'est jamais archivée elle-même, même placée dans
  le dossier source), en flux (un seul morceau en mémoire par fichier : un fichier plus grand que la
  mémoire vive s'archive ; voir `docs/cli/pack.md`) ;
- `tholos list` et `tholos verify` : lecture des métadonnées sans décompression, vérification morceau par
  morceau avec rapport précis ;
- `tholos cat` : lecture d'une plage d'octets d'un fichier (`--offset`, `--len`) sans extraire
  l'archive, en ne décompressant que les morceaux couverts.
- `tholos repair` : reconstruction des morceaux abîmés par la parité, validée par des tests d'injection de
  corruptions ;
- `tholos extract` : extraction sûre (aucune sortie hors du dossier cible) ;
- `tholos info` : résumé d'une archive à partir de ses tables, sans décompression ;
- `tholos mount` : montage en lecture seule (FUSE sous Linux, WinFsp sous Windows) via `vault-mount` ;
  débit encore sous la cible (ADR-0004, ADR-0007) ;
- `tholos fetch` : récupération par plages alignées sur les morceaux, chaque morceau vérifié à l'arrivée,
  reprise sans relire un octet déjà vérifié (ADR-0005) ; débit en cours de mesure (ADR-0008) ;
- `tholos diff` : aperçu du delta entre deux archives, à partir des tables seules (ADR-0009).

Testé en CI sur Linux et Windows : format, clippy en mode strict, tests unitaires et d'intégration, build release.

### Bibliothèque Rust — admission bornée et lecture sur snapshot

Pour les consommateurs intégrant des packs (notamment Virtual Learn), `vault-core` propose un profil strict opt-in, distinct du lecteur historique :

- `AdmissionLimits` : plafonds explicites pour l'archive, les tables, les références, les chemins, les fichiers et l'expansion ;
- `BoundedArchive` : vue d'une tranche immuable ; `SnapshotArchive<R: Read + Seek>` : lecture des métadonnées à l'ouverture, puis des seules frames demandées, sans charger l'archive entière ;
- validation de la disposition des sections, allocations de tables faillibles, décodage Zstandard borné à une frame et fenêtre explicite, contrôle BLAKE3 des morceaux et recalcul incrémental des racines Merkle ;
- lecture vers un sink privé temporaire, sans montage, cache partagé ni réparation implicite.

**Interopérabilité expérimentale :** le banc `snapshot_bridge` transmet un descripteur déjà ouvert entre Python et Rust (sans réouverture du chemin), via les abstractions standard `AsFd`/`AsHandle`. Il est testé sous Ubuntu et Windows dans la CI [47297990381](https://github.com/Trigenys/tholosvault/actions/runs/47297990381) ; voir [le protocole de laboratoire](docs/format/snapshot-bridge-lab.md).

```bash
cargo build --locked -p vault-core --example snapshot_bridge
cargo build --locked -p vault-cli --bin tholos
python crates/vault-core/tests/snapshot_bridge_lab.py
```

Ces interfaces sont implémentées et testées, mais ne constituent pas une qualification de sécurité globale : l'appelant doit fournir un snapshot privé authentifié, garantir sa stabilité, vérifier les signatures et les identités externes, abandonner toute sortie partielle et contrôler sa publication. Le profil strict borne la section de parité sans la qualifier ni la réparer. Pas de garantie RSS/CPU globale, d'ABI publique stable, de sandbox ni d'intégration Virtual Learn en production. Fuzzing instrumenté, mesures comparatives et qualification terrain restent à effectuer. Le format v1 demeure non figé.

### Retour d'expérience intégration et streaming

Le banc consommateur release a comparé ZIP32, lecture Tholos par objet, batch et streaming sur sept corpus, sous Windows et Ubuntu. Le streaming réduit les lancements et les copies temporaires, sans décider du format de production. Voir [le retour d'expérience et les limites](docs/recherche/interop-streaming-handoff.md). L'intégration consommateur reste expérimentale et découplée du programme R&D Tholos.

## Démarrer

Prérequis : Rust stable (voir `rust-toolchain.toml`). Version minimale (MSRV) : 1.87 pour tout
le workspace (`fastcdc` 5.0 et `blake3` 1.8 l'imposent au cœur ; voir `docs/format/identite-et-manifeste.md`).

```bash
cargo build --release -p vault-cli
./target/release/tholos pack ./mon-dossier mon-archive.tholos
./target/release/tholos list mon-archive.tholos
./target/release/tholos verify mon-archive.tholos
./target/release/tholos repair mon-archive.tholos
./target/release/tholos extract mon-archive.tholos ./restauré
```

Options utiles : `--level` (niveau zstd, 15 par défaut), `--parity` (pourcentage de parité, 5 par défaut).

La parité est encodée en parallèle (fonctionnalité `parallel` de `vault-core`, activée par défaut) ;
`cargo build -p vault-core --no-default-features` donne un cœur mono-fil à la sortie identique.

## Format

Le format est documenté dans [`docs/format/spec-v0.md`](docs/format/spec-v0.md) (détection) et
[`docs/format/spec-v1.md`](docs/format/spec-v1.md) (parité et réparation). Une archive v0 se lit comme une
archive v1 sans parité. La v1 est implémentée, mais sa spécification reste un **brouillon non publié** : le
format n'est pas encore figé. Le gel passera par des vecteurs de test de compatibilité multi-plateformes
(TV-RD-001, TV-RD-030 du [programme R&D](docs/recherche/programme-rd-tholos.md)).

```text
[en-tête 64 o][frames zstd…][index morceaux][table fichiers][table hachage][parité][trailer 128 o ×2]
```

Toute la logique de format vit dans `vault-core`. Les applications sont des adaptateurs minces.

## Feuille de route

| Étape | Contenu |
|---|---|
| **Fait** | Format v1 (spécification en brouillon), CLI, parité et réparation, CI Linux et Windows, banc H1–H8, lecture par plage |
| **Fait, débit à améliorer** | Montage FUSE (Linux) et WinFsp (Windows) ; récupération vérifiée par plages (`tholos fetch`) |
| **Implémenté, tests CI réussis** | Admission bornée, Merkle incrémental, lecture sur snapshot et pont Python/Rust de laboratoire (#39, #74, #77, #82) ; interfaces de production et qualification globale à poursuivre |
| **En cours** | Delta : aperçu `tholos diff` fait, transfert des seuls morceaux changés à venir ; application desktop (Tauri 2) |
| **Programme R&D** | [CDC, réparation, flux, compression, système de fichiers](docs/recherche/programme-rd-tholos.md) : hypothèses réfutables, 90 jours, porte v2 |
| **Plus tard** | Montage macOS (FSKit ou macFUSE), console web, site |

Hors périmètre déclaré : écriture en place au montage, décodage GPU, compression neuronale.
Tout ajout passe par un ADR dans [`docs/adr/`](docs/adr/).

## Documentation

| Document | Contenu |
|---|---|
| [docs/produit/cadrage-surfaces.md](docs/produit/cadrage-surfaces.md) | Surfaces, parcours, matrice de fonctionnalités |
| [docs/produit/stack.md](docs/produit/stack.md) | Choix de stack par surface |
| [docs/recherche/](docs/recherche/) | Rapport *Archives montables et compression prospective* : état de l'art, thèses H1–H8 |
| [docs/recherche/programme-rd-tholos.md](docs/recherche/programme-rd-tholos.md) | Programme R&D : modèle de menace, cinq moteurs, backlog TV-RD |
| [docs/format/untrusted-admission.md](docs/format/untrusted-admission.md) | Allocations faillibles et limites d'admission |
| [docs/format/bounded-decoding.md](docs/format/bounded-decoding.md) | Décodage Zstandard borné et fenêtre effective |
| [docs/format/bounded-admission.md](docs/format/bounded-admission.md) | Profil strict, Merkle et lecteur snapshot |
| [docs/format/snapshot-bridge-lab.md](docs/format/snapshot-bridge-lab.md) | Banc interprocessus Python/Rust et limites |
| [docs/engineering/lessons-learned.md](docs/engineering/lessons-learned.md) | Mémoire des incidents et leçons |
| [docs/adr/](docs/adr/) | Décisions d'architecture |
| [docs/engineering/releases.md](docs/engineering/releases.md) | Publier une version (Release Please, messages de commit) |

## Monorepo

```
crates/
  vault-core/      format : CDC, zstd, Merkle, parité, index (bibliothèque Rust)
  vault-cli/       binaire tholos
  vault-mount/     montage FUSE (Linux) / WinFsp (Windows) ; macOS à venir
  vault-fetch/     récupération vérifiée par plages, reprise (indépendante du transport)
  vault-fetch-http/ transport HTTP(S) de vault-fetch
  vault-api/       API HTTP en lecture seule (Axum)
apps/              desktop (Tauri 2) ; landing, console web, mobile (à venir)
bench/             banc des thèses H1–H8 : corpus synthétique, seuils bloquants, profil `ci` en CI
docs/
```

## Licence

Open core ([ADR-0001](docs/adr/0001-modele-open-core-apache.md)) : le format, `vault-core`, `vault-cli` et `vault-mount` sont sous
[Apache-2.0](LICENSE). Les applications et la console sont propriétaires.

---

tholosvault, by [Trigenys Group](https://trigenys.com).
