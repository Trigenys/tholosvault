# Antériorité OSS : regroupement des chunks CDC en conteneurs compressés (évaluation de C1)

Sources consultées le 2026-12-04 : fichiers bruts lus avec `gh api repos/<owner>/<repo>/contents/<path>` sur la branche par défaut. Commits HEAD relevés : erofs/erofs-utils `5f61b0fd301c`, mhx/dwarfs `42d06b854e2b`, dragonflyoss/nydus `6f990faa110a`, borgbackup/borg `07c5fcda381f`, restic/restic `f6b8187e1065`, kopia/kopia `f1d4cf22c384`, zpaq/zpaq `9ab539f644e3`, systemd/casync `b4b7e5606f78`, containerd/stargz-snapshotter `1b99c0189aee`. Les numéros de ligne renvoient à ces versions et peuvent dériver.

Rappel C1 : identifiants de chunk inchangés (BLAKE3 de chaque chunk FastCDC), regroupement au scellement de chunks similaires dans des extents zstd de 128 KiB à 4 MiB selon un ordre déterministe fondé sur le seul contenu, chunks lus au démarrage placés en tête, parité RS et plages HTTP alignées sur les extents.

## Q1 — Quels outils réordonnent par similarité de contenu avant de compresser des groupes ? Avec quelle métrique ?

### Takeaway
Un seul outil du corpus réordonne vraiment par similarité de contenu : **DwarFS** (`--order=similarity|nilsimsa`). Il ordonne des inodes ou fragments, pas des chunks CDC. Ses blocs de 1 à 64 MiB sont l'unité de compression et il ne garde aucun identifiant par chunk. **zpaq** trie par extension de nom de fichier puis par taille décroissante (métadonnées, pas de contenu). **EROFS** n'a que `--sort=none|path`, et l'ordre de **eStargz** est dicté par des fichiers prioritaires (préchargement), pas par la similarité. Tous les autres outils remplissent leurs packs dans l'ordre d'arrivée, parfois volontairement aléatoire (restic).

### Cited Findings
**DwarFS (similarité, oui, mais au niveau inode/fragment)**
- `--order=none|path|revpath|similarity|nilsimsa|explicit:file=` fixe l'ordre d'écriture des inodes. `similarity` utilise « une fonction de hachage de similarité simple » et `nilsimsa` une fonction plus fine, plus lente. Le doc parle d'un « algorithme déterministe sensible à la localité avec recherches de candidats bornées » — [doc/mkdwarfs.md l.469-489](https://github.com/mhx/dwarfs/blob/42d06b854e2b119c09423563d6aa7f1b3b5655ac/doc/mkdwarfs.md#L469)
- Algorithme nilsimsa : approximation déterministe d'un plus-proche-voisin glouton en distance de Hamming sur des empreintes de 256 bits. Les empreintes identiques sont regroupées d'abord. Les autres sont triées selon plusieurs projections pseudo-aléatoires fixes (`passes`, 8 par défaut) avec une fenêtre de candidats (`window`, 24 par défaut). Les ex aequo sont départagés par « canonical rank », et `seed` (0 par défaut) donne le même ordre pour la même graine. Coût O(n log n) — [doc/mkdwarfs.md §Nilsimsa Ordering l.1485-1520](https://github.com/mhx/dwarfs/blob/42d06b854e2b119c09423563d6aa7f1b3b5655ac/doc/mkdwarfs.md#L1485)
- L'ordre de similarité s'applique à des « fragments (ou fichiers s'ils ne sont pas découpés en fragments par un catégoriseur) ». `--max-similarity-size` place les fragments plus gros en tête, triés par taille décroissante — [doc/mkdwarfs.md l.494-500](https://github.com/mhx/dwarfs/blob/42d06b854e2b119c09423563d6aa7f1b3b5655ac/doc/mkdwarfs.md#L494)
- Les catégoriseurs (`--categorize`) séparent les données par catégorie (par ex. PCM/FLAC), avec ordre, segmenteur et compression par catégorie — [doc/mkdwarfs.md l.93-95, 113-118](https://github.com/mhx/dwarfs/blob/42d06b854e2b119c09423563d6aa7f1b3b5655ac/doc/mkdwarfs.md#L93)
- Le bloc (`-S`, 2^20 à 2^26 conseillé, soit 1 à 64 MiB) est l'unité de compression. Lire 1 000 octets dans une image à blocs de 16 MiB oblige à décompresser au moins un bloc entier — [doc/mkdwarfs.md l.97-107](https://github.com/mhx/dwarfs/blob/42d06b854e2b119c09423563d6aa7f1b3b5655ac/doc/mkdwarfs.md#L97), [§Virtual Block Size l.1131-1150](https://github.com/mhx/dwarfs/blob/42d06b854e2b119c09423563d6aa7f1b3b5655ac/doc/mkdwarfs.md#L1131)
- La déduplication de DwarFS ne passe pas par des chunks CDC : déduplication de fichiers entiers par hash, puis un « segmenteur » à hachage glissant (`--window-size`, `--window-step`, `--max-lookback-blocks`) qui cherche des correspondances dans les blocs précédents — [doc/mkdwarfs.md l.189-240](https://github.com/mhx/dwarfs/blob/42d06b854e2b119c09423563d6aa7f1b3b5655ac/doc/mkdwarfs.md#L189), [§Scanning l.1427-1440](https://github.com/mhx/dwarfs/blob/42d06b854e2b119c09423563d6aa7f1b3b5655ac/doc/mkdwarfs.md#L1427)
- Intégrité par section (bloc) : XXH3-64 et SHA-512/256 dans l'en-tête de section, numéro de section explicite pour la récupération. Aucune empreinte par chunk — [doc/dwarfs-format.md l.106-152](https://github.com/mhx/dwarfs/blob/42d06b854e2b119c09423563d6aa7f1b3b5655ac/doc/dwarfs-format.md#L106)

**zpaq (tri par métadonnées, pas par contenu)**
- « Sort the files to be added by filename extension and decreasing size » : la clé est faite des 5 premiers octets de l'extension (insensible à la casse) puis de la taille décroissante arrondie à 16 Kio — [zpaq.cpp l.2217-2243](https://github.com/zpaq/zpaq/blob/9ab539f644e3/zpaq.cpp#L2217)
- Les fragments (CDC par hachage glissant, déduplication SHA-1) sont accumulés dans des blocs de 2^(20+N)−4096 octets, et le bloc est l'unité de compression — [zpaq.cpp l.2193-2201, l.2385-2420](https://github.com/zpaq/zpaq/blob/9ab539f644e3/zpaq.cpp#L2193)
- Lire un fragment exige d'extraire le bloc en mémoire jusqu'au dernier fragment utile — [zpaq.cpp l.2769-2772](https://github.com/zpaq/zpaq/blob/9ab539f644e3/zpaq.cpp#L2769)

**EROFS / erofs-utils (pas de similarité)**
- `--sort=none|path` (entrée tar) : `path` (par défaut) suit l'ordre de génération de l'arbre — [man/mkfs.erofs.1 l.417-427](https://github.com/erofs/erofs-utils/blob/5f61b0fd301c7e7cf7db11b9ddf800a4b1810565/man/mkfs.erofs.1#L417)
- `-E dedupe` : déduplication globale des données compressées. `lib/dedupe.c` cherche avec un hachage glissant sur une fenêtre, filtre par xxh64 puis confirme par SHA-256 du préfixe et `memcmp` — [lib/dedupe.c l.63-140](https://github.com/erofs/erofs-utils/blob/5f61b0fd301c7e7cf7db11b9ddf800a4b1810565/lib/dedupe.c#L63). C'est une recherche de correspondance exacte, pas un réordonnancement.
- `-E fragments` / `all-fragments` placent les queues (ou les fichiers entiers) dans un « packed inode » compressé en pclusters. `fragdedupe` déduplique par un hash CRC32C des 64 derniers octets — [man l.84-129](https://github.com/erofs/erofs-utils/blob/5f61b0fd301c7e7cf7db11b9ddf800a4b1810565/man/mkfs.erofs.1#L84), [lib/fragments.c l.39-79, 130-186](https://github.com/erofs/erofs-utils/blob/5f61b0fd301c7e7cf7db11b9ddf800a4b1810565/lib/fragments.c#L39)
- `ztailpacking` place la queue compressée dans les métadonnées de l'inode. `-C` fixe la taille max d'un pcluster (big pcluster) — [man l.40-42, 151-152](https://github.com/erofs/erofs-utils/blob/5f61b0fd301c7e7cf7db11b9ddf800a4b1810565/man/mkfs.erofs.1#L40)

**eStargz (ordre de préchargement, pas de similarité)**
- Deux zones, fichiers prioritaires puis non prioritaires, séparées par un fichier repère `.prefetch.landmark` (ou `.no.prefetch.landmark`) — [docs/estargz.md §Prioritized Files and Landmark Files l.226-245](https://github.com/containerd/stargz-snapshotter/blob/1b99c0189aee/docs/estargz.md#L226). C'est l'antériorité la plus proche du principe C1 « chunks de démarrage en tête ».

**Ordre d'arrivée (aucune similarité)**
- restic : chaque blob va dans un packer **tiré au hasard** parmi 2 (`defaultPackerCount`), pour qu'on ne puisse pas déduire quel fichier occupe quel pack — [internal/repository/packer_manager.go l.42, l.160-187 (`pickPacker`, `randomInt`)](https://github.com/restic/restic/blob/f6b8187e1065/internal/repository/packer_manager.go#L160)
- kopia : compression et chiffrement par content, puis ajout au pack en attente du préfixe. Le pack est vidé dès `MaxPackSize` atteint — [repo/content/content_manager.go l.259-340](https://github.com/kopia/kopia/blob/f1d4cf22c384/repo/content/content_manager.go#L259)
- Nydus (master actuel) : les chunks plus petits que `--chunk-group-minimum-size` (2 MiB par défaut) sont « packed in order » dans des chunk groups, et le groupe est l'unité de compression, de fetch et de cache — [docs/nydus.md l.343-375](https://github.com/dragonflyoss/nydus/blob/6f990faa110a/docs/nydus.md#L343)
- borg (master) : objets regroupés dans des packs, sans critère d'ordre documenté autre que l'écriture — [docs/internals/data-structures.rst l.204-212](https://github.com/borgbackup/borg/blob/07c5fcda381f/docs/internals/data-structures.rst#L204)

### Inferences
- Aucun outil du corpus n'applique un ordre de similarité **à des chunks CDC dont l'identifiant reste stable**. DwarFS ordonne des inodes ou fragments puis découpe en blocs et déduplique par segmenteur. Ses « chunks » sont des plages (bloc, offset, taille), pas des objets adressés par contenu.
- La partie « regrouper par similarité pour la compression » de C1 a donc une antériorité directe (DwarFS similarity/nilsimsa, déterministe à graine fixe). La nouveauté éventuelle tient à la combinaison avec des identifiants de chunk stables et vérifiables, des extents bornés (128 KiB à 4 MiB) et l'alignement RS et HTTP.

### Gaps
- squashfs-tools (`-sort`, blocs de fragments) : sources non relues dans cette passe. De mémoire, `-sort` est une liste de priorités fournie par l'utilisateur et les fragments regroupent les queues de fichiers, sans similarité. **Non vérifié.**
- Le code de l'ordonnanceur `similarity` de DwarFS (la fonction de hash exacte) n'a pas été lu, seule la doc l'a été.

## Q2 — Quels outils produisent des octets reproductibles ?

### Takeaway
DwarFS (`--reproducible`), EROFS (`-T` et `-U` pour des builds reproductibles) et le format catar de casync revendiquent explicitement la reproductibilité. restic est non déterministe par construction (packer aléatoire, chiffrement à IV aléatoire), et kopia et borg dépendent de l'ordre d'arrivée et du chiffrement. Pour les autres, rien n'a été trouvé.

### Cited Findings
- DwarFS `--reproducible` produit des images bit-identiques : il équivaut à `--no-create-timestamp` + `--no-history-timestamps` et implique `--uuid=nil`. La ligne de commande reste enregistrée dans l'historique — [doc/mkdwarfs.md l.540-548](https://github.com/mhx/dwarfs/blob/42d06b854e2b119c09423563d6aa7f1b3b5655ac/doc/mkdwarfs.md#L540). La phase de construction est parallèle mais « en s'assurant que les images produites sont reproductibles » — [§INTERNAL OPERATION l.1416-1423](https://github.com/mhx/dwarfs/blob/42d06b854e2b119c09423563d6aa7f1b3b5655ac/doc/mkdwarfs.md#L1416)
- EROFS : `-T #` fixe l'horodatage « for reproducible builds », `-U` fixe ou efface l'UUID, `--all-time` et `--mkfs-time` contrôlent l'application du temps — [man/mkfs.erofs.1 l.161-190, 345](https://github.com/erofs/erofs-utils/blob/5f61b0fd301c7e7cf7db11b9ddf800a4b1810565/man/mkfs.erofs.1#L161)
- casync : « a well-defined, reproducible, random-access serialization format for directory trees » (catar) — [README.md l.36-40](https://github.com/systemd/casync/blob/b4b7e5606f78/README.md#L36)
- restic : le choix de packer est aléatoire (`crypto/rand`) — [packer_manager.go l.6, l.160-187](https://github.com/restic/restic/blob/f6b8187e1065/internal/repository/packer_manager.go#L160). Le format pack est `IV || Ciphertext || MAC` — [doc/design.rst l.156-157](https://github.com/restic/restic/blob/f6b8187e1065/doc/design.rst#L156)

### Inferences
- Le déterminisme de C1 (même entrée, mêmes octets d'archive) a des précédents (DwarFS, EROFS, casync catar). Chez DwarFS, il n'est garanti qu'avec des options fixes (graine nilsimsa, nombre de passes, taille de bloc).
- Comme les outils de sauvegarde (restic, kopia, borg) chiffrent avec des IV ou nonces aléatoires, ils ne sont pas des comparables pertinents pour la reproductibilité.

### Gaps
- Reproductibilité non vérifiée pour zpaq (en-têtes datés), zchunk, Nydus (le nom de blob est son SHA-256, ce qui suggère mais ne prouve pas un build déterministe), eStargz, squashfs (`-mkfs-time`, `-all-time` existent de mémoire, non vérifié ici) et PBS.

## Q3 — Unité de compression (chunk ou pack) et granularité de l'accès aléatoire

### Takeaway
Deux familles se dégagent. (a) **Compression par chunk ou objet, pack = simple conteneur** : restic, kopia, borg, casync/desync, zchunk, PBS, rdedup, bup. L'accès aléatoire reste par chunk (une lecture par plage) mais la compression ne profite pas de la redondance entre chunks. (b) **Compression par groupe** : DwarFS (bloc), zpaq (bloc), EROFS (pcluster ou packed inode), Nydus master (chunk group), SOCI (span). Lire un chunk oblige à décompresser tout le groupe. C1 se place volontairement dans la famille (b), avec des groupes bornés et des identifiants de chunk préservés.

### Cited Findings
- restic : blobs data et tree, chacun compressé en zstd individuellement (types 0b10/0b11 avec longueur non compressée), stockés dans des packs séparés par type — [doc/design.rst l.197-217](https://github.com/restic/restic/blob/f6b8187e1065/doc/design.rst#L197)
- kopia : `maybeCompressAndEncryptDataForPacking` par content, `CompressionHeaderID` enregistré par content dans l'index — [content_manager.go l.271-335](https://github.com/kopia/kopia/blob/f1d4cf22c384/repo/content/content_manager.go#L271)
- borg (master) : `ctype` et `clevel` dans les métadonnées de chaque objet. « reading one object is a single ranged read from its pack file » — [data-structures.rst l.204-245](https://github.com/borgbackup/borg/blob/07c5fcda381f/docs/internals/data-structures.rst#L204). Dernières versions publiées : 2.0.0b25 (2026-09-27) et 1.4.6rc1 (2026-11-16), d'après `gh api repos/borgbackup/borg/releases`.
- casync : chunks stockés « in individual, compressed files » dans le chunk store, et index (caibx) = tableau linéaire hash + taille — [README.md l.18-34](https://github.com/systemd/casync/blob/b4b7e5606f78/README.md#L18). desync implémente le même format (index, chunk store), avec `mount-index` FUSE qui récupère les chunks à la lecture — [folbricht/desync README.md l.9-17](https://github.com/folbricht/desync/blob/HEAD/README.md)
- zchunk : chunks compressés indépendamment, avec un « dict stream » optionnel partagé par tous les chunks (dictionnaire zstd), et une somme de contrôle par chunk dans l'index — [zchunk_format.txt l.5-10, 89, 125-160](https://github.com/zchunk/zchunk/blob/HEAD/zchunk_format.txt). C'est une autre façon de capter la redondance entre chunks sans les regrouper.
- PBS : un chunk = données (éventuellement chiffrées) + CRC-32, adressé par checksum dans `.chunks/`. Index fixes ou dynamiques — [docs/technical-overview.rst l.42-57](https://github.com/proxmox/proxmox-backup/blob/HEAD/docs/technical-overview.rst#L42)
- rdedup : chunking fastcdc, gear ou bup ; compression zstd, deflate, xz2, bzip2 ou none, configurable par dépôt — [README.md l.44-46](https://github.com/dpc/rdedup/blob/HEAD/README.md#L44)
- bup : hashsplit (rollsum) puis écriture directe de packfiles git sans passer par des objets séparés — [DESIGN.md l.133-212, l.311-318](https://github.com/bup/bup/blob/HEAD/DESIGN.md#L311)
- Nydus master : « Groups, not file chunks, are the unit of compression, on-demand fetch and cache readiness ». Une `ChunkGroupIndexTable` donne la correspondance bloc → groupe en O(1), et le blob meta porte un digest **BLAKE3 par chunk group** (un chunk seul garde son digest de contenu) — [docs/nydus.md l.38-41, l.343-375](https://github.com/dragonflyoss/nydus/blob/6f990faa110a/docs/nydus.md#L343). Les non-objectifs excluent la déduplication par contenu de chunk ou entre couches — [l.46-48](https://github.com/dragonflyoss/nydus/blob/6f990faa110a/docs/nydus.md#L46)
- SOCI : zTOC = TOC + « zInfo », des points de reprise de l'état du décompresseur. Un span est une portion décompressible indépendamment — [docs/glossary.md l.19-25](https://github.com/awslabs/soci-snapshotter/blob/HEAD/docs/glossary.md#L19). erofs-utils sait générer un zinfo compatible SOCI pour un tar gzip — [man/mkfs.erofs.1 l.307-308](https://github.com/erofs/erofs-utils/blob/5f61b0fd301c7e7cf7db11b9ddf800a4b1810565/man/mkfs.erofs.1#L307)
- eStargz : un gros fichier peut être découpé en plusieurs membres gzip (« chunks »). La TOC donne une empreinte par fichier ou chunk pour une vérification indépendante — [docs/estargz.md l.9, 36-54](https://github.com/containerd/stargz-snapshotter/blob/1b99c0189aee/docs/estargz.md#L36)

### Inferences
- Le précédent le plus proche de la **mécanique** C1 (chunks regroupés dans des groupes compressés, digest BLAKE3, fetch HTTP par groupe, index de groupe en O(1)) est Nydus master. Ses groupes suivent cependant l'ordre des fichiers, et il exclut explicitement la déduplication par contenu de chunk.
- Le précédent le plus proche de l'**ordonnancement** C1 est DwarFS (nilsimsa déterministe), mais sur des blocs de 1 à 64 MiB sans identifiants de chunk.

### Gaps
- Pour desync, zchunk, PBS, rdedup et bup, les fichiers ont été lus sur HEAD sans relever le SHA exact.
- Le format interne d'un pack borg (§pack-format) n'a pas été lu en entier.

## Q4 — Un outil combine-t-il regroupement par similarité, accès aléatoire vérifiable par chunk et code d'effacement ?

### Takeaway
**Aucun dans ce corpus.** La combinaison n'existe nulle part. DwarFS a la similarité et le déterminisme, mais ni identifiant ou vérification par chunk (intégrité par bloc) ni code d'effacement. Nydus a les groupes, BLAKE3 par groupe et le fetch par groupe, mais ni similarité ni RS. Les outils de sauvegarde ont la vérification par chunk, mais ni compression de groupe ni similarité ni RS. Aucun outil étudié ne documente de parité Reed-Solomon.

### Cited Findings
- DwarFS : intégrité XXH3-64 et SHA-512/256 **par section**. En cas de corruption, on récupère les sections en les parcourant et en « choisissant la majorité » (copies multiples), pas par parité — [doc/dwarfs-format.md l.106-152](https://github.com/mhx/dwarfs/blob/42d06b854e2b119c09423563d6aa7f1b3b5655ac/doc/dwarfs-format.md#L106)
- Nydus : digest BLAKE3 par chunk group, et CRC dans le cache local (`LocalBlobCache` : décodage de groupe, CRC, remplissage à la demande) — [docs/nydus.md l.174, l.349](https://github.com/dragonflyoss/nydus/blob/6f990faa110a/docs/nydus.md#L349)
- borg (master) : `borg check` vérifie les packs, avec `--max-age` et `--max-duration` pour des vérifications partielles. Aucune parité mentionnée — [data-structures.rst l.74-78](https://github.com/borgbackup/borg/blob/07c5fcda381f/docs/internals/data-structures.rst#L74)
- zchunk : somme de contrôle par chunk et signatures du fichier — [zchunk_format.txt l.5-10, 35-43](https://github.com/zchunk/zchunk/blob/HEAD/zchunk_format.txt)

### Inferences
- Je n'ai trouvé aucun outil qui combine les cinq propriétés de C1 (identifiants de chunk stables, ordre de similarité déterministe, extents bornés, tête de démarrage, RS et HTTP alignés sur les extents). Chaque brique a un précédent : DwarFS pour la similarité déterministe, Nydus pour les groupes avec BLAKE3 et fetch par groupe, eStargz pour la zone prioritaire, zchunk pour le dictionnaire partagé, restic, kopia et borg pour les packs de chunks adressés par contenu.
- C1 a de fortes chances de ne pas être brevetable en tant que concept, puisque chaque brique est publique, mais sa combinaison n'est pas documentée dans l'OSS consulté.

### Gaps
- La parité RS n'a été cherchée que dans les documents lus. On ne peut pas exclure qu'un fork ou un outil hors corpus (par ex. par2 combiné à DwarFS, ou des systèmes de stockage objet) le fasse.
- squashfs, Nydus RAFS v5/v6 historique (le master actuel déclare ne plus être compatible RAFS v5/v6 — [docs/nydus.md l.46-47](https://github.com/dragonflyoss/nydus/blob/6f990faa110a/docs/nydus.md#L46)) et le code de SOCI v2 n'ont pas été analysés en détail.
- Le contenu observé de plusieurs dépôts (borg avec packs, Nydus chunk groups) reflète leur état fin 2026. Une version publiée peut différer de la branche par défaut.
