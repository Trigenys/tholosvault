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
  Espérances exactes par intervalles de positions de départ (aucun échantillonnage).

Deux leviers, mesurés séparément puis combinés (itération du 2026-12-04) :

- **Décodage arrêté au morceau lu** (`DecodeModel::Prefix`) : `read_chunk_from_extent` décode la
  frame en flux et s'arrête à la fin du morceau demandé, puis vérifie son `ChunkId`. La sortie
  produite vaut exactement la fin du morceau dans l'extent (prouvé par test, ainsi que la
  consommation partielle de la frame) ; zstd décode par blocs d'au plus 128 KiB, donc le travail
  réel peut dépasser d'au plus un bloc, non compté. Le terme β du glouton et d'`evaluate` compte
  le préfixe (fin la plus lointaine atteinte dans l'extent) au lieu de l'extent entier.
- **Frontières ancrées sur le contenu** (`BoundaryMode::Anchor`, `AnchorCost`) : un extent se ferme
  après un morceau dont les `bits` de poids faible du `ChunkId` (8 premiers octets, petit-boutiste,
  déjà dans la table) sont nuls, s'il atteint le minimum ; fermeture forcée au maximum. Banc :
  3 bits (une ancre pour 8 morceaux). `AnchorCost` garde en plus la fermeture du glouton à coût.
  Déterministe, sans réordonnancement ni similarité ; `ChunkId` lu, jamais produit.

Modes du banc : `cost` (glouton v0, frame entière, ids de métriques historiques), `prefix`,
`anchor`, `anchor_cost`, `combined` (ancres + coût + préfixe) ; ids `cdca.<mode>.…`.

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

### Deuxième mesure : leviers séparés et combinés (même poste, profil `ci`, 2026-12-04)

Invariants tenus dans les cinq modes (`chunkid_unchanged` = 1, `dedup_recall_delta` = 0, sommé sur
les modes). `cost` est le v0 re-mesuré avec `evaluate` exact : mêmes chiffres à 0,01 point près.
Gains de J en % (`code` / `binary` / `small`) :

| Mode | `archive` | `fetch` | `montage` | Stocké | Extent moyen (KiB) | Réutilisation v1→v2 | Amplification |
|---|---|---|---|---|---|---|---|
| `cost` (avant) | 1,58 / 3,24 / 1,16 | 0,16 / 24,30 / 0,08 | −1,02 / −0,49 / 8,50 | 8,98 / −0,27 / 32,08 | 152 / 607 / 125 | 0,164 | 3,29× |
| `prefix` | 2,48 / 3,39 / 2,54 | 0,25 / 24,39 / 0,18 | 0,15 / −0,10 / 9,03 | 9,85 / −0,27 / 32,14 | 234 / 607 / 125 | 0,152 | 3,37× |
| `anchor` | −0,38 / 1,68 / 0,99 | −0,03 / 20,08 / 0,07 | −4,31 / −21,25 / 8,65 | 10,06 / −0,55 / 32,19 | 245 / 1024 / 133 | 0,182 | 3,28× |
| `anchor_cost` | 1,57 / 2,82 / 1,16 | 0,16 / 20,67 / 0,08 | −1,02 / −0,49 / 8,67 | 8,89 / −0,19 / 32,08 | 150 / 431 / 125 | 0,197 | 3,26× |
| `combined` | 2,58 / 2,93 / 2,55 | 0,25 / 20,74 / 0,18 | 0,15 / −0,11 / 9,80 | 9,44 / −0,19 / 32,12 | 193 / 431 / 125 | 0,240 | 3,25× |

Lecture honnête :

- **Décodage arrêté** : supprime la pénalité `montage` (−1,0 → +0,15 sur `code`) et double à peu
  près le gain `archive` sur `code` et `small` (+0,9 et +1,4 point), mais reste loin des 10 % :
  le levier attaque β, et β ne pèse que 1/1000 par octet. **Toujours négatif** au sens du seuil.
- **Ancres** : sur les versions H6, la réutilisation passe de 16 % à 18 % (ancres seules) et 24 %
  (combiné), l'amplification de 3,29× à 3,25× : gain marginal. Le corpus H6 modifie 10 % des
  fichiers et en supprime 5 % ; la moitié `code` est faite de fichiers de 1 à 64 KiB, chacun un seul
  morceau : un extent d'au moins 128 KiB contient presque toujours un fichier changé, quelle que soit
  la place des frontières. La resynchronisation après insertion est prouvée sur données synthétiques
  (test `anchors_resynchronise_after_insertion` : ≥ 90 % d'extents réutilisés après une insertion en tête,
  strictement plus que le glouton), mais le plancher imposé par `EXTENT_MIN` et la densité de modifications domine
  sur H6. Les ancres seules dégradent `montage` sur `binary` (−21 %, extents de 1 MiB décodés en
  entier) : à ne pas utiliser sans décodage arrêté.
- **Combiné** : meilleur compromis mesuré (aucun profil nettement négatif, meilleure réutilisation),
  sans atteindre le seuil. **H-CDC-A reste réfutée** au sens de ce protocole sur le profil `ci` ;
  une seule exécution, à confirmer par trois exécutions de référence.

## Conséquences

- Le format v1, le `ChunkId` et la racine d'archive sont inchangés ; le banc le vérifie (empreinte
  BLAKE3 du fichier d'archive avant et après).
- Profil `montage` : négatif avec décodage de la frame entière (une lecture de 4 KiB décode tout
  l'extent) ; neutralisé par le décodage arrêté. Un format à extents devra lire en flux, et
  probablement garder un cache de préfixe.
- Biais du `ZstdPrefixSizer` : un vidage de l'encodeur par morceau surestime la frame d'un seul
  tenant ; le glouton est donc légèrement conservateur. J est jugé sur les frames réelles.
- Risque entre versions : une insertion décale toutes les coupes d'extent suivantes de l'ordre
  canonique, d'où une réutilisation d'extents faible et une amplification de transfert mesurées
  par `cdca.extent_reuse.versions` et `cdca.transfer_amplification.versions`. Les frontières
  ancrées corrigent le décalage mais pas la densité de modifications : sur H6, l'amplification reste
  ~3,3×. Un format à extents ne doit donc pas remplacer le delta par morceau pour la
  synchronisation ; il le complète au mieux pour le stockage froid.
- Écarts au plan initial :
  - la charge compte des *passes* de fichiers (`file_passes`) plutôt qu'un nombre de lectures de
    fichiers, ce qui garde le glouton et `evaluate` cohérents sans connaître le nombre de fichiers ;
  - le glouton estime les décodages d'un extent ouvert par la somme des références non contiguës
    de ses membres (au lieu des seules références du dernier morceau) ;
  - `evaluate` renvoie une erreur sur une incohérence de longueur ou d'indice plutôt que de paniquer ;
  - une requête est une frame décodée, sans coalescence de plages HTTP.

## Antériorité des frontières ancrées

Fermer un regroupement de morceaux quand l'empreinte d'un morceau satisfait un masque est connu ;
aucune nouveauté n'est revendiquée pour ce levier :

- Lillibridge et al., *Sparse Indexing: Large Scale, Inline Deduplication Using Sampling and
  Locality*, HP Labs, USENIX FAST 2009 : segments de morceaux délimités par empreinte.
- Bhagwat et al., *Extreme Binning: Scalable, Parallel Deduplication for Chunk-based File Backup*,
  IEEE MASCOTS 2009 : regroupement par fichier et empreinte représentative.
- Super-morceaux (*superchunks*) de la déduplication distribuée (Dong et al., *Tradeoffs in
  Scalable Data Routing for Deduplication Clusters*, USENIX FAST 2011) : frontières de
  super-morceaux tirées des empreintes de morceaux.

Le décodage zstd en flux arrêté est un usage standard de la bibliothèque. Ce qui reste propre au
projet est seulement la mesure : coût J exact, invariants `ChunkId` et rappel, comparaison par mode.

## Dérogation RAIDER

Aucune. Logique dans `vault-core` (réutilisable par le CLI et le banc), paramètres injectés,
décision déterministe, format inchangé.
