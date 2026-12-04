# Streaming paresseux vérifiable et FS en espace utilisateur pour tholosvault (2018–2026)

Contexte : tholosvault = chunks FastCDC, zstd par chunk, arbre Merkle BLAKE3, `read_range`, `tholos fetch` (HTTP Range aligné sur les chunks, vérification par chunk, reprise), montages lecture seule FUSE (Linux) et WinFsp (Windows). Problèmes constatés : FUSE ≈ 0,26× le débit du cœur (allers-retours lookup/getattr/read, pas le décodage) ; débit HTTP agrégé très inférieur à curl.

Note de méthode : recherche limitée (~17 appels). Plusieurs PDF (CoFS FAST'26, papier SOCI Amazon Science) n'ont pas pu être extraits en texte ; seuls les résumés/abstracts ont été lus. Chaque chiffre ci-dessous est attribué à sa source ; les chiffres des éditeurs (Alibaba, AWS) sont des auto-déclarations.

## Q1 — Lazy pulling d'images de conteneurs : quoi, et quels chiffres ?

### Takeaway
Le constat fondateur (Slacker, FAST 2016 — antérieur à la période, fondateur) reste le moteur de tout le domaine : 76 % du temps de démarrage est du téléchargement alors que 6,4 % des données suffisent. Les systèmes 2020–2026 (DADI, Gear, Nydus, eStargz, SOCI, Starlight, CoFS) gagnent 3× à 9× sur le temps de démarrage, et la frontière actuelle se déplace du format vers le chemin noyau (éviter l'aller-retour userspace pour lookup et lecture de données déjà en cache).

### Cited Findings
- Slacker (Harter et al., FAST 2016, fondateur) : le téléchargement d'image représente 76 % du temps de démarrage, mais en moyenne seules 6,4 % des données sont nécessaires pour commencer un travail utile (chiffre repris par AWS) — [AWS Containers blog, « Under the hood: lazy loading container images with SOCI and Fargate »](https://aws.amazon.com/blogs/containers/under-the-hood-lazy-loading-container-images-with-seekable-oci-and-aws-fargate)
- DADI (Li, Yuan, Du, Ma, Liu, Hsu — Alibaba, USENIX ATC 2020, p. 727–740) : service d'image **au niveau bloc** (format overlaybd), remplace download-unpack-start par un transfert à la demande à grain fin — [USENIX ATC'20](https://www.usenix.org/conference/atc20/presentation/li-huiba)
- DADI : démarrage à froid de 10 000 conteneurs sur 1 000 hôtes en ~4 s (affirmation du projet, non vérifiée dans le papier) — [data-accelerator.github.io](https://data-accelerator.github.io/blog/DADI) ; temps « pull + démarrage » 5× plus court en 2019 selon Alibaba — [Alibaba Cloud blog](https://www.alibabacloud.com/blog/dadi-alibaba-clouds-open-source-accelerated-container-image-technology_597956)
- Gear (format d'image au niveau fichier, index mono-couche + fichiers récupérés à la demande, intégré à Docker) : −54 % de stockage registre, démarrage jusqu'à 5× plus rapide, −84 % de bande passante — [HAL/INRIA, « Gear: Enable Efficient Container Storage and Deployment with a New Image Format »](https://hal-univ-tlse3.archives-ouvertes.fr/INRIA/hal-03363179)
- Starlight (Chen, Liaqat, Gabel, de Lara — U. Toronto, NSDI 2022) : refonte du protocole de déploiement, du FS et du format de stockage pour WAN/edge ; 3,0× plus rapide qu'une référence état de l'art, 1,9× plus rapide en moyenne que la meilleure alternative ; les approches « par morceaux » peuvent empirer quand le RTT croît — [USENIX NSDI'22](https://www.usenix.org/conference/nsdi22/presentation/chen-jun-lin), [code](https://github.com/mc256/starlight)
- eStargz : extension rétro-compatible des couches gzip OCI pour le lazy pull (TOC par fichier) — [containerd/stargz-snapshotter docs](https://github.com/containerd/stargz-snapshotter/blob/2713db58dc69454d4ed5cffdd277560e5c52aa25/docs/estargz.md)
- SOCI (Thompson, Mesard, Butler, Rajakumar, Wang — AWS, arXiv 2607.06868, juillet 2026) : index externe sur images OCI **non modifiées** (fichiers → plages d'octets dans les couches compressées), FUSE servant les accès par HTTP Range, index stocké comme artefact OCI referrer ; pull à froid ~20 s → ~2,8 s sur une image de 1,3 Go (7,4×), 9,3× sur 2,5 Go ; **point de bascule : le lazy loading gagne sous 80 % de densité d'accès, au-delà le pull complet parallèle est plus rapide** ; 18,4 M tâches/jour sur Fargate au Prime Day 2025 — [arXiv:2607.06868](https://arxiv.org/abs/2607.06868)
- SOCI en pratique : −61 % de temps de démarrage (runners GitHub Actions, 0,5 vCPU) — [Medium case study](https://medium.com/p/1d75229cb5b3) ; −30 % (Spring Boot sur Fargate) — [dev.to](https://dev.to/aws-builders/improve-container-boot-time-by-lazy-loading-with-soci-2b9d) ; 21 s vs 6 min 59 s pour un Deep Learning Container sur EC2 — [AWS ML blog](https://aws.amazon.com/blogs/machine-learning/reducing-container-cold-start-times-using-soci-index-on-dlami-and-dlc/) ; AWS précise que toutes les images n'en bénéficient pas — [AWS News Blog](https://aws.amazon.com/blogs/aws/aws-fargate-enables-faster-container-startup-using-seekable-oci)
- Nydus / RAFS v6 : EROFS over fscache fusionné dans Linux 5.19, objectif : garder le chargement à la demande dans le noyau, sans retour en espace utilisateur pour les données en cache ; images RAFS v6 compressées montables même partiellement disponibles — [CNCF blog (Jingbo Xu), 2022](https://www.cncf.io/blog/2022/11/15/the-evolution-of-the-nydus-image-acceleration/), [Alibaba Cloud blog](https://www.alibabacloud.com/blog/faster-container-image-loading-speed-with-nydus-rafs-and-erofs_599012)
- Contre-mesure indépendante : selon les slides CoFS (FAST'26), Nydus-erofs est **plus lent** que Nydus-fuse à cause d'une longue chaîne d'appels fscache, avec des problèmes d'éviction fscache, et le prefetch en arrière-plan gaspille de la bande passante sur des données inutiles — [FAST'26 slides Wang et al.](https://www.usenix.org/system/files/fast26_slides_wang-li.pdf)
- CoFS (Li Wang, Jinxu Du, Yang Yang, Qingbo Wu, Tao Liu, Haoze Wu — KylinSoft, FAST 2026) : FUSE étendu ; comme l'arbre d'image est figé, construction à la création d'une **fonction de hachage parfaite minimale (MPHF)** stockant les métadonnées dans un tableau dense ; lookup résolu **depuis le noyau** en < 1 E/S dans la plupart des cas ; seconde MPHF sur chemin complet pour résolution parallèle ; données en cache dans des fichiers creux du FS hôte lus depuis le noyau ; lookup jusqu'à +86 % vs fuse-loopback — [USENIX FAST'26](https://www.usenix.org/conference/fast26/presentation/wang-li)
- Cas LLM : Nydus ne récupère que les métadonnées au « pull » (~0,7 s) puis streame le modèle via FUSE ; il faut activer le prefetch pour obtenir le gain — [Microsoft Tech Community, « Dissecting LLM container cold start »](https://techcommunity.microsoft.com/blog/linuxandopensourceblog/dissecting-llm-container-cold-start-where-the-time-actually-goes/4508831)
- FaaSnap (Ao, Porter, Voelker — UCSD, EuroSys 2022) : snapshots de VM Firecracker ; « loading sets » (working set compacté, pages fusionnées en régions, disposition du fichier pour consolider les lectures disque), paging concurrent ; jusqu'à 3,5× plus rapide que l'état de l'art, seulement 3,5 % plus lent que les snapshots en mémoire — [EuroSys'22 PDF](https://www.sysnet.ucsd.edu/~voelker/pubs/faasnap-eurosys22.pdf)

### Inferences
- tholosvault a déjà l'équivalent du TOC/zTOC (index chunk → offset) ; la leçon SOCI la plus actionnable est le **seuil de densité d'accès (~80 %)** : au-delà, basculer d'un mode lazy à un pull complet parallèle (ce que `tholos fetch` devrait décider automatiquement par fichier ou par archive).
- La leçon FaaSnap (loading set réordonné physiquement) s'applique directement : à l'écriture, regrouper dans le conteneur les chunks d'un « set de démarrage » observé pour transformer N lectures aléatoires en quelques Range contiguës.
- CoFS montre que l'arbre figé d'une archive immuable autorise une MPHF pour le lookup : tholosvault (immuable) est exactement dans ce cas.

### Gaps
- Chiffres détaillés de DADI (tableaux d'évaluation), de Nydus EROFS-fscache vs FUSE, et de CoFS vs Nydus/eStargz : PDF non extraits.
- « Tarzan » et papiers « zero-copy » 2022–2026 sur le lazy pull : non trouvés dans le temps imparti.
- Prefetch appris sur traces (landmark eStargz `prefetch landmark`, Nydus prefetch list) : non sourcé ici.

## Q2 — Performance FUSE / WinFsp / alternatives Windows

### Takeaway
Le surcoût FUSE est dominé par les transitions et la taille des requêtes ; les leviers sont (1) éviter le userspace pour les métadonnées (cache entry/attr, MPHF noyau), (2) augmenter la taille des READ (max_pages + readahead), (3) les nouveaux transports (io_uring, passthrough, ring per-core RFUSE). Côté Windows, WinFsp avec `FileInfoTimeout` infini active le Cache Manager et la lecture anticipée ; cfapi est une alternative « placeholder » pour l'hydratation partielle.

### Cited Findings
- « To FUSE or Not to FUSE » (Vangoor, Tarasov, Zadok — FAST 2017, fondateur) : FUSE utilisable en production mais l'adéquation dépend fortement de la charge — [USENIX FAST'17](https://www.usenix.org/conference/fast17/technical-sessions/presentation/vangoor), [PDF FSL](https://www.fsl.cs.stonybrook.edu/docs/fuse/fuse-performance-fast17.pdf) ; surcoût de 20–80 % cité sur linux-fsdevel pour les scénarios cibles — [LKML](https://lore.kernel.org/linux-fsdevel/CAJfpegtqPYfE_s711+FUj5SCbQzGjUPpwtxyQ=7bdgNzu0NUaQ@mail.gmail.com/)
- RFUSE (Kyu-Jin Cho et al., FAST 2024) : anneaux par cœur partagés noyau/userspace + polling hybride, moins de changements de contexte et de copies ; compatible avec les FS FUSE existants sans modification ; débit comparable aux FS noyau sur périphériques rapides — [USENIX FAST'24](https://www.usenix.org/conference/fast24/presentation/cho), [code](https://github.com/snu-csl/rfuse)
- FUSE over io_uring (Bernd Schubert, Linux 6.14+) : RFC sur Xeon 32 cœurs, créations/s 3 944 → 10 121 à 1 thread (×2,57) grâce à l'absence de migration de cœur — [LWN 976031](https://lwn.net/Articles/976031/), [doc noyau](https://docs.kernel.org/7.3/filesystems/fuse/fuse-io-uring.html) ; Linux 7.3 ajoute pools de buffers io_uring et zéro-copie avec « gains très nets » (chiffres non extraits) — [Phoronix](https://phoronix.com/news/Linux-7.3-FUSE) ; LSFMM+BPF 2026 : gaspillage mémoire dû à une taille de buffer unique — [LWN 1085618](https://lwn.net/Articles/1085618/)
- FUSE passthrough (Linux 6.9) : read/write/splice/mmap délégués à un fichier backing — [doc noyau](https://docs.kernel.org/next/filesystems/fuse/fuse-passthrough.html) ; ~95 % du natif (test d'écriture mergerfs sur tmpfs) — [mergerfs docs](https://trapexit.github.io/mergerfs/config/passthrough) ; régression rapportée sur petits fichiers (nov. 2024) — [LKML](https://lkml.rescloud.iu.edu/2411.3/04917.html)
- max_pages (noyau ≥ 4.20) : max 256 pages (1 MiB), défaut 32 (128 KiB) — [mergerfs fuse_msg_size](https://trapexit.github.io/mergerfs/config/fuse_msg_size) ; mais les lectures bufferisées restent plafonnées par la fenêtre readahead (128 KiB, 256 KiB avec POSIX_FADV_SEQUENTIAL) : un read() de 1 MiB devient 4 FUSE_READ de 256 KiB ; patch 2026 pour laisser le serveur relever max_readahead via FUSE_INIT (statut de fusion non confirmé) — [patchew, Jim Harris (NVIDIA), juin 2026](https://patchew.org/linux/20260602204430.18427-1-jim.harris@nvidia.com/), [LKML v2 bdi->io_pages](https://lkml.iu.edu/2607.2/03598.html)
- WinFsp : revendique des performances rivalisant ou dépassant NTFS dans de nombreux scénarios ; avec `FileInfoTimeout` infini, WinFsp utilise le Cache Manager NT (sinon non) — [WinFsp Performance Testing](https://winfsp.dev/doc/WinFsp-Performance-Testing/) ; contre-témoignage 2018 : « plusieurs fois plus lent que NTFS sur SSD » — [groupe winfsp](https://groups.google.com/g/winfsp/c/9KZUd7Eq3n0) ; `-o FileInfoTimeout=-1` active la lecture anticipée et approche un partage Samba (anecdotique, rclone) — [forum rclone](https://forum.rclone.org/t/vfs-is-slow-when-reading-in-small-8-bytes-chunks/40161)
- Cloud Files API (cfapi, OneDrive) : `CfHydratePlaceholder` garantit qu'une plage d'octets est présente sur disque ; le fournisseur peut sur-lire et faire plusieurs TRANSFER_DATA par FETCH_DATA ; offsets alignés 4 KiB ; une fois hydratées, les données sont servies par NTFS sans aller-retour fournisseur — [Microsoft Learn cfapi](https://learn.microsoft.com/windows/win32/api/cfapi/nf-cfapi-cfhydrateplaceholder), [CF_OPERATION_TRANSFER_DATA](https://learn.microsoft.com/en-us/windows/win32/api/cfapi/ne-cfapi-cf_operation_transfer_data_flags) ; réponses Q&A non officielles : hydratation partielle peu exploitée et timeouts sur grands répertoires — [Microsoft Q&A](https://learn.microsoft.com/en-ca/answers/questions/1285988/cfapi-how-to-hydrate-placeholder-file-partially)

### Inferences
- Le ratio 0,26× est cohérent avec des READ de 128 KiB et des lookups/getattr non cachés : actions immédiates côté tholosvault = `entry_timeout`/`attr_timeout` très longs (archive immuable), `FOPEN_KEEP_CACHE`, `max_pages=256`, readahead relevé (ou `FOPEN_DIRECT_IO` + gros read applicatifs), multi-thread du serveur ; puis io_uring quand fuser/le noyau le permettent.
- Passthrough n'est utile que si les chunks décodés sont matérialisés dans un fichier cache local (modèle « cache plat déchiffré/décompressé ») : alors lecture répétée ≈ native. C'est l'équivalent Linux de l'hydratation cfapi.
- Windows : WinFsp avec `FileInfoTimeout=-1` est le premier levier ; cfapi offre un modèle « hydratation vérifiée puis NTFS natif » proche du cache passthrough.

### Gaps
- Chiffres de débit séquentiel RFUSE et io_uring en lecture : non extraits.
- ExtFUSE (eBPF), splice, DAX/virtiofs, ProjFS : non sourcés dans cette passe.
- Pas de benchmark cfapi vs WinFsp trouvé.

## Q3 — Ordonnancement des requêtes Range

### Takeaway
Les bonnes pratiques documentées sont simples : plages de 8–16 Mo, nombreuses connexions parallèles (≈1 par 85–90 Mo/s), alignement sur la structure d'écriture. L'écart avec curl vient vraisemblablement de requêtes trop petites (un chunk CDC ≈ quelques dizaines de Ko) et d'une parallélisation insuffisante, pas du protocole.

### Cited Findings
- AWS : tailles typiques de byte-range 8 Mo ou 16 Mo ; connexions concurrentes sur différentes plages d'un même objet pour augmenter le débit agrégé ; lire aligné sur les parts d'upload — [AWS whitepaper « Use byte-range fetches »](https://docs.aws.amazon.com/whitepapers/latest/s3-optimizing-performance-best-practices/use-byte-range-fetches.html)
- AWS : une requête concurrente par 85–90 Mo/s visés, ~15 requêtes pour saturer 10 Gb/s — [AWS whitepaper horizontal scaling](https://docs.aws.amazon.com/whitepapers/latest/s3-optimizing-performance-best-practices/horizontal-scaling-and-request-parallelization-for-high-throughput.html)
- Outils AWS PowerShell v5 : parts de 8 Mo et 10 connexions parallèles par défaut — [AWS Developer Tools blog](https://aws.amazon.com/blogs/developer/introducing-multipart-download-support-for-aws-tools-for-powershell-v5/)
- Starlight : les approches existantes se dégradent quand le RTT augmente ; il faut repenser le protocole (moins d'allers-retours) — [NSDI'22](https://www.usenix.org/conference/nsdi22/presentation/chen-jun-lin)
- cfapi autorise explicitement la sur-lecture par le fournisseur pour la performance — [Microsoft Learn](https://learn.microsoft.com/en-us/windows/win32/api/cfapi/ne-cfapi-cf_operation_transfer_data_flags)

### Inferences
- Coalescer les chunks contigus manquants en plages de 4–16 Mo (avec tolérance de « trous » courts : télécharger un petit chunk déjà présent coûte moins qu'un RTT), puis vérifier chunk par chunk au fil du flux.
- Deux files : lectures bloquantes (FUSE) à priorité deadline, prefetch en best-effort avec budget de bande passante ; single-flight par chunk pour éviter les doublons entre FUSE et prefetch.

### Gaps
- Aucune source trouvée sur multi-range (`multipart/byteranges`) et support CDN, HTTP/2 vs HTTP/3 pour Range, BBR : à rechercher.
- Aucun papier académique trouvé sur l'ordonnancement deadline bloquant/prefetch pour le lazy pull.

## Q4 — Streaming vérifiable

### Takeaway
Bao/bao-tree (BLAKE3) est la référence Rust : arbre BLAKE3 natif, plages vérifiables, « chunk groups » configurables (1 Ko à 1 Mo, 16 Ko par défaut dans iroh-blobs) pour réduire la taille de l'outboard. BitTorrent v2 et composefs/fs-verity montrent deux autres compositions vérification + accès partiel.

### Cited Findings
- bao : streaming vérifié BLAKE3 (section 6.4 de la spec BLAKE3) ; mode outboard (arbre séparé des données) — [n0-computer/abao](https://github.com/n0-computer/abao)
- abao/bao-tree : chunk groups de 1 Ko (compatible bao) à 1024 Ko, défaut 16 Ko ; outboards pré- et post-ordre (post-ordre avantageux pour fichiers append-only) ; format réseau compatible bao — [abao](https://github.com/n0-computer/abao), [bao-tree docs](https://docs.rs/crate/bao-tree/0.16.1)
- iroh-blobs : streaming vérifié avec groupes de 16 chunks ; outboard inline dans la base de métadonnées, ou fichier, ou absent si le blob < un groupe ; l'API « hazmat » de BLAKE3 permet désormais d'accéder à l'état interne sans fork — [iroh-blobs DESIGN.md](https://docs.rs/crate/iroh-blobs/0.97.0/source/DESIGN.md), [iroh blog BLAKE3 hazmat](https://iroh.computer/blog/blake3-hazmat-api)
- BitTorrent v2 (BEP 52) : arbre Merkle par fichier sur blocs de 16 KiB (`pieces_root`), « piece layers » = racine du sous-arbre de chaque pièce, messages hash request/response pour vérifier une feuille jusqu'à la racine (source : implémentations Rust, pas la spec) — [irontide-core merkle.rs](https://docs.rs/crate/irontide-core/1.0.1/source/src/merkle.rs)
- composefs : overlayfs + image EROFS métadonnées seules + store de contenu adressé ; digest fs-verity de chaque fichier dans xattr `trusted.overlay.metacopy`, vérifié à l'accès ; image elle-même vérifiable par fs-verity ; lookup paresseux / data-only layers upstream vers Linux 6.6 — [containers/composefs README](https://github.com/containers/composefs/blob/main/README.md), [LWN 933616](https://lwn.net/Articles/933616/), [blog GNOME A. Larsson](https://blogs.gnome.org/alexl/category/composefs)

### Inferences
- tholosvault vérifie par chunk CDC (feuilles de taille variable) ; Bao vérifie par blocs de taille fixe d'un flux. Le point de friction : une preuve de plage Bao porte sur le flux d'octets d'un fichier, alors que la déduplication CDC partage des chunks entre fichiers. Un arbre à deux niveaux (Merkle de chunks dédupliqués adressés par contenu + manifeste par fichier signé) réconcilie les deux, à la manière composefs (contenu adressé + métadonnées vérifiées).
- Les chunk groups de bao-tree sont l'analogue de « vérifier par groupe pour réduire l'outboard » ; tholosvault a déjà ce grain naturel (le chunk).

### Gaps
- dm-verity détaillé, IPFS (UnixFS/CAR range), coût d'une preuve de plage en octets : non sourcés.

## Q5 — Où reste-t-il de la nouveauté ?

### Takeaway
Les briques existent séparément (lazy pull, prefetch par traces, vérification Merkle, passthrough noyau, MPHF de lookup) ; aucune source trouvée ne combine **ordonnancement conjoint fetch + décodage + vérification + réparation RS** sous contrainte de deadline, ni preuves de plage compatibles avec la déduplication CDC. Ce sont des pistes de nouveauté plausibles, à confirmer par recherche bibliographique ciblée.

### Cited Findings
- Le prefetch en arrière-plan gaspille de la bande passante (Nydus) — [FAST'26 slides CoFS](https://www.usenix.org/system/files/fast26_slides_wang-li.pdf) ; il est pourtant nécessaire pour obtenir le gain du lazy pull — [Microsoft Tech Community](https://techcommunity.microsoft.com/blog/linuxandopensourceblog/dissecting-llm-container-cold-start-where-the-time-actually-goes/4508831)
- Seuil de densité d'accès à 80 % au-delà duquel le pull complet bat le lazy — [SOCI, arXiv:2607.06868](https://arxiv.org/abs/2607.06868)
- Loading sets FaaSnap : réordonner physiquement le working set pour consolider les lectures — [FaaSnap EuroSys'22](https://www.sysnet.ucsd.edu/~voelker/pubs/faasnap-eurosys22.pdf)
- MPHF à la construction pour lookup noyau en < 1 E/S sur arbre figé — [CoFS FAST'26](https://www.usenix.org/conference/fast26/presentation/wang-li)

### Inferences (pistes, non validées par la littérature)
- **Ordonnanceur conjoint coût-conscient** : pour chaque chunk manquant, choisir entre (a) Range du chunk, (b) Range coalescée englobante, (c) reconstruction par parité RS à partir de chunks déjà présents/plus proches, sous deadline FUSE ; objectif = minimiser le temps jusqu'à la première lecture bloquante. La réparation RS comme **source alternative** (type coded fetching) en cas de serveur lent n'a pas été trouvée dans les sources lues.
- **Bascule adaptative lazy → pull complet** pilotée par la densité d'accès observée (généralisation en ligne du seuil 80 % de SOCI) et par le BDP mesuré.
- **Layout d'écriture guidé par traces** (loading set à la FaaSnap) compatible CDC : le chunking reste déterministe (dédup préservée) mais l'ordre physique des chunks dans l'archive suit la trace d'accès ; l'index permet tout ordre.
- **Preuves de plage dédup-compatibles** : Merkle sur la séquence de hachages de chunks par fichier (feuilles = hash de chunk adressé par contenu) ; une preuve de plage = chemin dans l'arbre du fichier + chunks dont le hash suffit — vérifiable sans re-hacher l'archive entière.
- **Métadonnées FUSE sans aller-retour** : MPHF + tableau d'attributs dense dans l'en-tête de l'archive, combinée à des timeouts infinis (archive immuable) ; avec io_uring/passthrough pour les données matérialisées.

### Gaps
- Pas de recherche dédiée sur « coded/erasure-coded fetching » appliqué au lazy loading (littérature stockage distribué : à vérifier avant de revendiquer la nouveauté).
- Pas de source sur le prefetch appris (ML) pour images conteneurs 2023–2026.
