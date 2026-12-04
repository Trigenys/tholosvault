# ADR-0010 — Mesure de H-CDC-A (packing en extents) : packer v0 hors format, seuil de gain non bloquant

- **Statut** : proposé
- **Date** : 2026-12-04

## Contexte

Le format v1 compresse chaque morceau CDC (64–256 KiB) dans sa propre frame zstd. La thèse H-CDC-A
(programme R&D, TV-RD-007) affirme que regrouper des morceaux consécutifs en *extents* de
128 KiB à 4 MiB réduit un coût pondéré J d'au moins 10 % sans dégrader le rappel de déduplication,
puisque l'identité reste portée par le `ChunkId` de chaque morceau.

Le rapport [Antériorité et preuves extents scellés](../recherche/reports/Antériorité%20et%20preuves%20extents%20scellés.md) sépare deux familles :

- **C1-core** : extents contigus dans l'ordre canonique de l'archive (ordre de première occurrence),
  identité par morceau inchangée. Retenu ici.
- **C1-S** : regroupement par similarité de contenu ou réordonnancement des morceaux avant
  compression. Exclu : antériorité couverte par les brevets EMC US9411815B1 et US10216754B1 ; toute
  reprise passe par un ADR dédié après analyse de liberté d'exploitation.

## Options considérées

1. **Changer le format tout de suite** (section d'index d'extents en v2) : prématuré tant que le
   gain n'est pas mesuré ; casse le contrat v1 pour une hypothèse.
2. **Mesurer hors format** : une fonction pure dans `vault-core` planifie, compresse et vérifie les
   extents depuis une archive v1 existante ; le banc compare J à la ligne de base v1. Retenue.
3. **Optimum global** (programmation dynamique sur les coupes) : plus coûteux, dépend d'un modèle de
   taille compressée par plage ; reporté si le glouton montre un gain.

## Décision

Module `vault_core::extent`, sans effet sur le writer, le reader ni le format v1 :

- `plan_extents` : glouton à décision marginale sur l'ordre canonique, entièrement en entiers
  (`i128` saturant, sans flottant ni division) ; bornes `EXTENT_MIN` = 128 KiB, `EXTENT_MAX` =
  4 MiB ; un morceau plus grand que le maximum forme un extent isolé. La taille compressée de
  l'extent ouvert vient d'un `ExtentSizer` injecté (`SumSizer`, `ZstdPrefixSizer`).
- `compress_extent` / `verify_extent` : frame zstd autonome par extent ; décodage en profil borné
  (`decompress_bounded`) puis recalcul du `ChunkId` de chaque morceau, erreur indexée sur le
  premier morceau fautif.
- `evaluate` : J exact sur les frames réelles,
  `J = α·stocké + β·décompressé + γ·requêtes + δ·métadonnées` (poids en millièmes
  d'octet-équivalent), une requête par frame décodée, sans cache ni coalescence de plages.

### Protocole

Thèse `CDC-A` du banc, profil `ci` : corpus `code`, `binary` (graines H1), `small1` (graine H3) et
versions v1/v2 de H6, empaquetés au niveau zstd 3 (niveau H6), parité désactivée. Ligne de base :
une frame par morceau (archive v1). Trois profils de poids :

| Profil | α | β | γ | δ | Charge |
|---|---|---|---|---|---|
| `archive` | 1000 | 1 | 4 096 000 | 1000 | lectures de 1 MiB (une par MiB logique) + une passe complète |
| `montage` | 1000 | 1 | 4 096 000 | 1000 | lectures de 4 KiB (une par bloc de 4 KiB), sans passe |
| `fetch` | 1000 | 1 | 65 536 000 | 1000 | une passe complète, requête à 64 KiB-équivalent |

Un octet stocké et un octet de métadonnées valent un octet ; un octet décompressé vaut 1/1000
(décodage zstd ~1 Gio/s contre stockage et transfert) ; une requête vaut 4 KiB (accès local,
ordre de grandeur d'une page) ou 64 KiB (aller-retour distant). Lecture aléatoire : fichier tiré au
prorata de sa taille, départ uniforme ; l'espérance exacte de `evaluate` est contrôlée par
échantillonnage (`lookup_samples` lectures, écart ≤ 1 % exigé, sinon la thèse échoue).

### Seuils dérivés a priori

- `cdca.chunkid_unchanged` = 1, **bloquant** : invariant du ticket.
- `cdca.dedup_recall_delta` = 0, **bloquant** : les morceaux nouveaux de v2 recalculés depuis les
  extents décodés égalent ceux des tables.
- `cdca.j_gain_pct.archive.{code,binary,small}` ≥ 10 %, **non bloquant** jusqu'à trois exécutions
  de référence en CI (même règle que l'ADR-0009 et la leçon I-008). Un gain de 2 à 4 % est un
  résultat négatif à publier comme tel, pas un succès partiel.
- Informatives : `montage` et `fetch`, gain en octets stockés, taille moyenne d'extent,
  réutilisation d'extents et amplification de transfert entre versions.

### Première mesure (poste de développement, profil `ci`, 2026-12-04)

Invariants tenus : `cdca.chunkid_unchanged` = 1, `cdca.dedup_recall_delta` = 0. Gain de J en
profil `archive` : 1,58 % (`code`), 3,24 % (`binary`), 1,16 % (`small`), sous le seuil de 10 % :
**résultat négatif** au sens de ce protocole. Le stockage gagne pourtant 9,0 % (`code`) et 32,1 %
(`small`) ; le gain est absorbé par le coût de décompression des lectures de 1 MiB. `fetch` :
24,3 % sur `binary` (moins de requêtes), ~0 % ailleurs ; `montage` : −1,0 à +8,5 %. Entre
versions : 16 % des extents de v2 réutilisables, amplification de transfert 3,3× par rapport au
delta par morceau. Une seule exécution : à confirmer par trois exécutions de référence en CI avant
toute conclusion sur H-CDC-A.

## Conséquences

- Le format v1, le `ChunkId` et la racine d'archive sont inchangés ; le banc le vérifie (empreinte
  BLAKE3 du fichier d'archive avant et après).
- Profil `montage` probablement négatif : une lecture de 4 KiB décode tout l'extent. C'est attendu
  et publié ; un format à extents devra garder un chemin « une frame par morceau » ou un cache.
- Biais du `ZstdPrefixSizer` : un vidage de l'encodeur par morceau surestime la frame d'un seul
  tenant ; le glouton est donc légèrement conservateur. J est jugé sur les frames réelles.
- Risque entre versions : une insertion décale toutes les coupes d'extent suivantes de l'ordre
  canonique, d'où une réutilisation d'extents faible et une amplification de transfert mesurées
  par `cdca.extent_reuse.versions` et `cdca.transfer_amplification.versions`. Piste suivante
  (ticket à ouvrir si confirmé) : frontières d'extent ancrées sur le contenu (coupe quand le
  `ChunkId` satisfait un masque), sans similarité ni réordonnancement.
- Écarts au plan initial :
  - la charge compte des *passes* de fichiers (`file_passes`) plutôt qu'un nombre de lectures de
    fichiers, ce qui garde le glouton et `evaluate` cohérents sans connaître le nombre de fichiers ;
  - le glouton estime les décodages d'un extent ouvert par la somme des références non contiguës
    de ses membres (au lieu des seules références du dernier morceau) ;
  - `evaluate` renvoie une erreur sur une incohérence de longueur ou d'indice plutôt que de paniquer ;
  - une requête est une frame décodée, sans coalescence de plages HTTP.

## Dérogation RAIDER

Aucune. Logique dans `vault-core` (réutilisable par le CLI et le banc), paramètres injectés,
décision déterministe, format inchangé.
