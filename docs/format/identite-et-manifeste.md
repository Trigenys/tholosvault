# Identité logique, profils de découpage et manifeste sidecar

Fondations du programme R&D (`docs/recherche/programme-rd-tholos.md`, TV-RD-001 à 003). Rien ici ne
modifie le format v1 (`spec-v1.md`) : les archives existantes restent lues et produites à l'identique.
Code : `crates/vault-core/src/{identity,chunk_profile,manifest}.rs`.

## 1. Identité logique d'un morceau (TV-RD-001)

L'identité logique ne dépend que du contenu clair, jamais de la disposition physique (codec, extents,
offsets). Déduplication, cache, réparation et delta reposent sur elle.

| Schéma | Définition | Statut |
|---|---|---|
| `Blake3Clear` (v1) | `ChunkId = BLAKE3(clair)`, mode `hash` | **Figé** : valeur de l'index des morceaux et feuille de Merkle |
| `Blake3DerivedV2` | `ChunkId = BLAKE3-derive_key("tholosvault 2026-12-04 chunk identity v2", clair)` | Proposition, hors format |

Pourquoi une v2 : en v1, un morceau de 65 octets `0x01 ‖ a ‖ b` a le même hachage que le nœud de
Merkle de feuilles `a` et `b`. Ce n'est pas une attaque connue (le nombre de feuilles est fixé par la
table des fichiers), c'est une défense en profondeur par séparation de domaines. Le schéma v2 n'entre
dans un format qu'avec un ADR (porte TV-RD-030) ; aucun écrivain ne l'utilise.

`ChunkId` se lit et s'écrit en 64 chiffres hexadécimaux (minuscules à l'écriture, casse libre à la
lecture).

## 2. Profils de découpage (TV-RD-002)

Deux identités de morceau ne sont comparables que si les deux archives ont été découpées avec le même
algorithme, la même révision et les mêmes tailles. `ChunkProfile::ensure_comparable` refuse sinon,
au lieu de laisser une comparaison produire un taux de déduplication faussement bas.

Encodage canonique, 16 octets little-endian :

```text
algorithme u16 ‖ révision u16 ‖ min u32 ‖ avg u32 ‖ max u32
```

| Code | Algorithme | Révision 1 |
|---|---|---|
| 1 | `fastcdc2020` | crate `fastcdc` 5.0 module `v2020`, `FastCDC::new` / `StreamCDC::new` : normalisation niveau 1, graine 0, table gear par défaut |

- Archives v0 et v1 : profil `fastcdc2020 r1` avec les tailles de l'en-tête (`ChunkProfile::from_header`).
- Révision : elle change dès qu'une mise à jour (crate, table, normalisation) déplace une seule
  frontière. Les vecteurs ci-dessous le détectent. Un profil d'une autre révision se lit et se compare,
  mais ce binaire ne le reproduit pas (`is_reproducible`).
- `ChunkProfileId` : 4 premiers octets (u32 LE) de `BLAKE3-derive_key("tholosvault 2026-12-04 chunk
  profile id", encodage)`. Pour l'affichage et l'indexation seulement ; la compatibilité se décide sur
  le profil complet.
- Validation au décodage : algorithme connu, révision non nulle, règles de `ChunkParams::validate`.

## 3. Manifeste sidecar (TV-RD-003)

Fichier `<archive>.manifest` posé à côté d'une archive v0/v1 (`x.tholos` → `x.tholos.manifest`). Il
porte ce que les moteurs Repair, Stream et Compress doivent référencer, sans toucher l'archive.

```text
en-tête  : "THOLOSMF" ‖ version u16 (1) ‖ drapeaux u16 (0) ‖ nombre de sections u32
section* : type u16 ‖ drapeaux u16 ‖ longueur u64 ‖ charge utile
pied     : BLAKE3(tous les octets précédents)
```

| Type | Section | Drapeau | Charge utile |
|---|---|---|---|
| `0x0001` | Archive | requis | racine[32] ‖ version de format u16 ‖ réservé[6]=0 ‖ morceaux u64 ‖ fichiers u64 ‖ octets clairs u64 |
| `0x0002` | Profil de découpage | requis | encodage canonique, 16 octets |
| `0x0003` | Morceaux | requis | par morceau, dans l'ordre de l'index : `ChunkId`[32] ‖ longueur claire u32 |
| `0x0004` | Hachages de frame | optionnel | un par morceau : `BLAKE3-derive_key("tholosvault 2026-12-04 frame hash v1", frame stockée)` |
| `0x0005` | Parents | optionnel | racines[32] des archives dont celle-ci est une version suivante (non vide) |
| `0x0006` | Extents | optionnel | premier morceau u32 ‖ nombre u32 ‖ offset stocké u64 ‖ longueur stockée u32 ‖ codec u8 ‖ réservé[3]=0 (non vide) |
| `0x0007` | Codec | optionnel | codec u8 ‖ niveau i8 ‖ réservé[2]=0 ‖ version de bibliothèque u32 ‖ dictionnaire[32] (zéros = aucun), recopiés de l'en-tête |
| `0x00F0` | Signature | optionnel | enveloppe opaque réservée, ni produite ni vérifiée en v1 du manifeste |

Règles :

- **Canonique** : sections en ordre de type strictement croissant (donc uniques), drapeau `requis`
  exactement sur 0x0001 à 0x0003, sections optionnelles vides omises. `encode(decode(b)) == b`.
- **Évolution** : type inconnu avec drapeau `requis` → refus (lecteur trop ancien) ; type inconnu
  optionnel → conservé tel quel et réécrit sans perte. Autres bits de drapeau : refus.
- **Entrée hostile** : chaque longueur est bornée par les octets restants avant toute allocation ;
  troncature, bit inversé, compteur faux, octets réservés non nuls, extents non triés, chevauchants
  ou hors index sont refusés (tests exhaustifs sur chaque octet).
- **Intégrité, pas authenticité** : le pied détecte une corruption, pas une substitution. Une racine
  lue dans un manifeste servi par le même hôte que l'archive ne prouve rien sans la section
  Signature, dont le schéma reste à décider (modèle de menace, TV-RD-030).
- `Manifest::check_against(&Archive)` compare racine, compteurs, profil, identités, codec et
  hachages de frame (lecture des frames sans décompression).
- **`FrameId` (TV-RD-013)** : le hachage de frame est l'identité physique d'un morceau. Même
  `ChunkId` n'implique pas même `FrameId` (autre niveau, autre version de zstd). Deux empaquetages
  identiques (mêmes entrées, mêmes options, même zstd) donnent les mêmes `FrameId`, le même sidecar
  et les mêmes octets d'archive (`tests/frame_modes.rs`). Un `FrameId` se compare sans la section
  Codec ; celle-ci sert à décoder une frame et à savoir si l'encodeur local peut la reproduire
  (`CodecDescriptor::is_local_encoder`, condition nécessaire, seul le `FrameId` recalculé fait foi).

## 3 bis. Modes exact, content, rebake (TV-RD-017)

Module `repair_mode`. Trois promesses distinctes :

| Mode | Promesse | Contrôle final |
|---|---|---|
| `exact` | mêmes octets | `ExactId` recalculé = attendu |
| `content` | mêmes fichiers, frames possiblement recompressées | racine de contenu = attendue et vérification complète saine |
| `rebake` | nouvelle archive canonique, mêmes fichiers | idem `content` ; nouvelle `ExactId` renvoyée |

- `ExactId` : longueur ‖ `BLAKE3-derive_key("tholosvault 2026-12-04 exact identity v1", octets de
  l'archive)`, calculée en flux. Distincte de la racine de contenu, qui ignore le codec.
- **Refus avant travail** (`RepairMode::admissible`) : `content` et `rebake` sont refusés quand
  l'appelant exige une identité exacte ; `exact` est refusé sans identité exacte de référence.
- **Admission d'une frame de remplacement** (`admit_frame`) : en `exact`, seulement par `FrameId`
  identique, ou par recompression locale du contenu en clair qui reproduit exactement le `FrameId`
  attendu (encodeur identique). En `content`/`rebake`, aussi par `ChunkId` (frame décompressée en
  mémoire bornée à la longueur claire, ou contenu en clair recompressé au niveau du descripteur).
  Un contenu faux est refusé dans tous les modes.
- **Contrôle du résultat** (`check_outcome`) : une archive à racine annoncée intacte mais au contenu
  altéré ne passe jamais un contrôle `content` (vérification complète), ni un contrôle `exact`.

## 4. Vecteurs de test multi-plateformes

`crates/vault-core/tests/vectors/identity-v1.txt`, vérifié par `tests/identity_vectors.rs` sous Linux
et Windows (matrice CI). Il fige : identités v1 et v2 de cinq entrées, frontières FastCDC (nombre,
quatre premières longueurs, résumé des longueurs, racine de Merkle des identités) pour trois profils,
encodage et id des profils, un manifeste canonique et la racine d'une archive empaquetée. Le test
vérifie aussi que découpage en flux et en tampon coupent au même endroit.

Entrées : générateur SplitMix64, réimplémentable dans tout langage :

```text
état ← graine
répéter : état ← état + 0x9E3779B97F4A7C15 (mod 2^64)
          z ← (état ⊕ (état ≫ 30)) × 0xBF58476D1CE4E5B9
          z ← (z ⊕ (z ≫ 27)) × 0x94D049BB133111EB
          z ← z ⊕ (z ≫ 31) ; émettre z en 8 octets little-endian
tronquer à la longueur voulue
```

Contrôle externe : `id.v1.empty` et `id.v1.abc` sont les valeurs de référence publiques de BLAKE3.

Une divergence est une rupture de format ou de profil, pas un test à « mettre à jour ». La
régénération (`VAULT_BLESS_VECTORS=1 cargo test -p vault-core --test identity_vectors`) suppose une
décision explicite : nouvelle révision de profil, ou ADR pour un changement d'identité.

## 5. MSRV

Décision : **MSRV unique 1.87** pour tout le workspace (`rust-version` de `[workspace.package]`, hérité
par chaque crate ; seule l'app desktop déclare 1.92, imposé par Tauri).

Constat : le workspace déclarait 1.80 pour `vault-core`, mais avec le `Cargo.lock` en place le cœur ne
compile pas en dessous de 1.87 :

- 1.80 : `blake3` 1.8.7 dépend de `cpufeatures` 0.3, publié en édition 2024 (Rust 1.85) ;
- 1.85 : `fastcdc` 5.0 appelle `is_multiple_of` sur des entiers non signés, stable en 1.87, sans
  déclarer de `rust-version`.

La déclaration était donc fausse, et aucune CI ne la vérifiait. Les autres crates déclaraient 1.85
(`fuser` 0.18, `winfsp` 0.13), valeur tout aussi fausse puisqu'elles dépendent du cœur.

Alternative écartée : rétrograder `blake3` et `fastcdc` pour tenir une version plus ancienne. Elle fige
une dépendance cryptographique et le découpeur (donc les frontières, cf. § 2) pour un gain nul :
aucune cible connue n'exige un compilateur plus ancien que 1.87.

Vérification : `cargo +1.87 test -p vault-core --locked`, exécuté en CI par le job `msrv`. Relever le
MSRV passe par une PR dédiée qui en donne la raison ; une mise à jour de dépendance qui le relève fait
échouer ce job.
