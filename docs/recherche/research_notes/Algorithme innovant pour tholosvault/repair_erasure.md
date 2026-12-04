# Codes d'effacement et auto-réparation pour une archive mono-fichier adressée par contenu (tholosvault)

Contexte : archive Rust, chunks FastCDC, zstd par chunk, arbre de Merkle BLAKE3, parité Reed–Solomon (~5 %) dans l'archive, trailer répliqué avec CRC32C, commande `repair`.
Notes rédigées le 2026-12-04. Les README GitHub de catid/leopard et catid/wirehair consultés à cette date décrivent des versions « Leopard2 » / « WH2 » plus récentes que les versions historiquement connues : leurs chiffres sont auto-déclarés et ne constituent pas des résultats de recherche relus par des pairs.

## 1. RS rapides et alternatives (Leopard/FFT, Cauchy, ISA-L, fontaines, PAR2/PAR3, LDPC) — débits

### Takeaway
Le RS en O(n log n) fondé sur la FFT dans une base polynomiale nouvelle (Lin, Al-Naffouri, Han, Chung, IEEE TIT 2016), avec Leopard-RS et le crate Rust `reed-solomon-simd` comme implémentations, est aujourd'hui le meilleur choix « Adopt » pour tholosvault. Il encode à plusieurs GiB/s par cœur, décode à environ 0,7–1,4 GiB/s et reste MDS jusqu'à 32 768 + 32 768 shards. Les codes fontaine (Wirehair, RaptorQ) ne sont pas MDS : ils échouent avec une probabilité non nulle sans symboles supplémentaires. Ils n'apportent rien quand la parité a une taille fixe connue à l'avance. PAR3 est la référence de conception la plus proche de tholosvault : BLAKE3, déduplication, incrémental, choix de la matrice.

### Cited Findings
- **Article fondateur FFT-RS** : S.-J. Lin, T. Y. Al-Naffouri, Y. S. Han, W.-H. Chung, « Novel Polynomial Basis with Fast Fourier Transform and Its Application to Reed-Solomon Erasure Codes », *IEEE Trans. Information Theory* 62(11):6284–6299, 2016, arXiv:1404.3458. C'est la base de Leopard-RS — [catid/leopard](https://github.com/catid/leopard)
- Leopard : bibliothèque C/C++ de RS systématique, sur GF(2^8) jusqu'à 256 coordonnées et GF(2^16) jusqu'à 65 536. La longueur de code est limitée par K + R ≤ 65 536. Le README de 2026 ne donne que des ratios de vitesse « Leopard2 vs Leopard1 » (par exemple encodage ×1,42 pour K=1000, R=200, blocs de 64 KiB) et précise que ce ne sont pas des garanties — [catid/leopard](https://github.com/catid/leopard)
- Chiffre historique de Leopard (auteur) : « Leopard Encoder(8.192 MB in 128 pieces, 128 losses): Input=2102.67 MB/s », avec un décodage environ 3 fois plus lent dans ce cas — [catid/leopard Benchmarks.md](https://github.com/catid/leopard/blob/master/Benchmarks.md) (cité via le résultat de recherche ; fichier non relu en entier)
- **`reed-solomon-simd` (Rust)** : GF(2^16) en O(n log n), dérivé de Leopard via reed-solomon-16. Backends SSSE3, AVX2 et Neon avec sélection à l'exécution, plus un fallback pur Rust. De 1 à 32 768 shards originaux et de 1 à 32 768 shards de récupération. Mesures de l'auteur sur un cœur AVX2 d'un Ryzen 5 3600, avec des shards de 1 KiB :

  | Original : Récupération | Encodage | Décodage |
  |---|---|---|
  | 1000 : 100 | 5,61 GiB/s | ≈ 1,0 GiB/s |
  | 1024 : 1024 | 4,85 GiB/s | 1,30–1,42 GiB/s |
  | 32 768 : 32 768 | 1,60 GiB/s | ≈ 0,67 GiB/s |
  | 32 : 32 | 10,2 GiB/s | 254 MiB/s |

  L'auteur le déclare le plus rapide des crates testés (reed-solomon-erasure, -16, -novelpoly, leopard-codec), sauf au décodage avec ≲ 42 shards de récupération. Les débits sont comptés sur les données totales (original + récupération) — [AndersTrier/reed-solomon-simd](https://github.com/AndersTrier/reed-solomon-simd)
- **ISA-L (Intel)** : RS sur GF(2^8) avec des noyaux vectoriels. Un exemple Intel de 2017 traite 256 Mo en 46 ms, soit ≈ 5,5 Go/s ; les paramètres k/m ne sont pas donnés — [Intel ISA-L code sample](https://intel.com/content/www/us/en/developer/articles/code-sample/intel-isa-l-erasure-code-and-recovery.html). Le benchmark de décodage d'ISA-L inclut l'inversion de matrice avant la boucle chronométrée, ce qui rend la comparaison avec l'encodage délicate. Il faut aussi distinguer le débit utile (données) du débit logique (données + parité) — [oneuptime, 2026](https://oneuptime.com/blog/post/2026-09-04-benchmark-erasure-coding-ssd-throughput/markdown) (blog, source secondaire)
- Les instructions vectorielles accélèrent l'EC de « plusieurs ordres de grandeur » par rapport aux tables de consultation — [arXiv:1909.02871](https://arxiv.org/pdf/1909.02871)
- **Wirehair** (fontaine, catid) : O(N), non MDS. Le surcoût moyen est d'environ N + 0,02 paquet. Recevoir exactement K paquets sous 10 % de pertes IID réussit dans 98,3–99,6 % des cas selon la version et la taille de bloc. Débits historiques WH1 avec des blocs de 1300 o : pour N = 1024, encodage ≈ 5,3 Go/s et récupération ≈ 6,4 Go/s ; pour N = 32 768, encodage ≈ 2,4 Go/s et récupération ≈ 2,6 Go/s. K est limité à 64 000 — [catid/wirehair](https://github.com/catid/wirehair)
- **RaptorQ (RFC 6330), crate Rust `raptorq` 2.0.1** : encodage ≈ 22 Gbit/s avec 10 symboles et ≈ 7,2 Gbit/s avec 20 000 symboles (Ryzen 9 9950X3D, auteur). La probabilité de reconstruction après K + h symboles vaut 1 − 1/256^(h+1), soit ≈ 0,4 % d'échec à h = 0. Le seul chiffre de décodage trouvé est ancien (v1.1.0) : 217 Mbit/s pour 50 000 symboles — [docs.rs raptorq](https://docs.rs/crate/raptorq/latest)
- **PAR3 (spécification « near-final »)** :
  - Le champ est une puissance quelconque de 2^8 (8, 16 ou 128 bits) ; PAR2 était limité à 16 bits.
  - Trois types de matrices : Cauchy, qui produit un vrai RS ; « sparse random », jusqu'à N/ln(N) fois plus rapide mais avec une petite probabilité d'échec ; « explicit » pour LDPC/Tornado.
  - Hachage roulant CRC-64-ISO pour retrouver des blocs déplacés ; empreinte BLAKE3 tronquée à 16 octets à la place de MD5.
  - Indices sur 64 bits, ce qui supprime les limites de 2^16 de PAR2.
  - Déduplication par chunks, sauvegardes incrémentales chaînées par InputSetID, tail packing.
  - Les paquets Start, Matrix et Root ne sont pas reconstructibles par la parité : la spécification recommande de les répéter dans le fichier.
  - Modes « Par-inside-Par » et « Par-inside-ZIP ».
  - Revérification des checksums à la fin de la récupération.
  - Sources : [Spécification Parchive v3.0](https://parchive.github.io/doc/Parity_Volume_Set_Specification_v3.0.html), [Parchive/par3cmdline](https://github.com/Parchive/par3cmdline)
- Statut de PAR3 : « near-final », avec une implémentation de référence en cours (2022) — [par3cmdline](https://github.com/Parchive/par3cmdline). Un fil de discussion juge que PAR3 « n'a jamais été finalisé » et indique que MultiPar a dû retirer son support expérimental — [par2cmdline issue #130](https://github.com/Parchive/par2cmdline/issues/130) (avis de forum)
- Yutaka Sawada (auteur de MultiPar) est crédité dans Leopard-RS. Selon l'auteur de FastECC (source secondaire ancienne), MultiPar calcule 1000 blocs de parité à ≈ 50 Mo/s mais seulement ≈ 2 Mo/s avec 32 000 blocs. Cela illustre l'effondrement du RS en O(n²) face à la FFT — [Bulat-Ziganshin/FastECC](https://www.github.com/Bulat-Ziganshin/FastECC)

### Inferences
- Pour tholosvault, **Adopt `reed-solomon-simd`** : Rust pur avec SIMD, MDS, nombre de shards suffisant pour des milliers de chunks par stripe. Le coût de décodage (≈ 1 GiB/s/cœur) reste négligeable devant les E/S disque d'une réparation.
- Les fontaines ne se justifient que si la quantité de parité doit croître sans réencodage (parité « rateless » ajoutée a posteriori). Même dans ce cas, le côté MDS du RS-FFT avec GF(2^16) évite toute probabilité d'échec. Garder RaptorQ ou Wirehair comme option pour une réplication réseau, pas pour la parité dans le fichier.
- PAR3 valide trois choix de tholosvault : BLAKE3, déduplication et chaînage incrémental. Il suggère en plus deux points : (a) une empreinte et un hachage roulant pour retrouver des blocs **déplacés** (décalage d'octets après une troncature ou une insertion) ; (b) la répétition des paquets critiques non protégés par la parité.

### Gaps
- Aucun benchmark tête-à-tête ISA-L / klauspost/reedsolomon / reed-solomon-simd sur une même machine n'a été trouvé. Aucun chiffre GFNI ou AVX-512 fiable n'a été trouvé.
- LDPC pour le stockage : aucune source primaire récente consultée (seul le type de matrice « explicit » de PAR3 y fait référence).
- Notes techniques de Yutaka Sawada sur PAR3/FFT : non trouvées.

## 2. Localité : LRC, Optimal-LRC, Clay, régénérants, piggybacking, wide stripes — applicabilité intra-fichier

### Takeaway
Toute cette famille optimise le **trafic réseau et les lectures disque de réparation** dans des systèmes distribués où un nœud entier tombe. Dans une archive mono-fichier, la réparation lit de toute façon le fichier localement. Le gain transposable est donc la **localité de lecture** : réparer un chunk corrompu en lisant un petit groupe plutôt que tout le stripe. Une LRC à deux niveaux (parités locales XOR par groupe, plus RS global) est le seul concept qui se transpose directement. Clay, MSR et piggybacking apportent peu dans ce cadre.

### Cited Findings
- **LRC Azure** : Huang et al., « Erasure Coding in Windows Azure Storage », USENIX ATC 2012 (Best Paper ; fondateur, antérieur à 2016). Une LRC (6,2,2) reconstruit un fragment de données à partir de 3 fragments au lieu de 6 en RS. La configuration LRC 12+2+2 a un surcoût de 1,33x, contre 1,5x pour RS 6+3 — [Microsoft Research](https://www.microsoft.com/research/publication/erasure-coding-in-windows-azure-storage/), [slides ATC12](https://www.usenix.net/sites/default/files/conference/protected-files/huang_atc12_slides_0.pdf)
- **Wide LRC (Google)** : Kadekodi, Silas, Clausen, Merchant, « Practical Design Considerations for Wide Locally Recoverable Codes », FAST 2023. La fiabilité d'une wide LRC est très sensible à des choix de conception négligés. Les « Uniform Cauchy LRCs » améliorent de 33 % la fiabilité sur les événements d'indisponibilité observés dans un cluster Google. L'article propose aussi une construction simple de LRC optimales en distance — [USENIX FAST23](https://www.usenix.org/conference/fast23/presentation/kadekodi)
- **ECWide** : Hu et al., « Exploiting Combined Locality for Wide-Stripe Erasure Coding in Distributed Storage », FAST 2021. La localité de parité est combinée à la localité topologique : jusqu'à −90,5 % de temps de réparation d'un chunk pour une redondance de 1,063x seulement — [USENIX FAST21](https://www.usenix.org/conference/fast21/presentation/hu), [code](https://github.com/YuchongHu/ecwide)
- **UniLRC** (arXiv 2505.06819, 2025) : nouvelles wide LRC à « localité unifiée ». L'article reproche à ECWide de n'optimiser que le placement, pas la construction du code — [arXiv](https://arxiv.org/abs/2505.06819)
- **Clay codes** : Vajha et al., « Clay Codes: Moulding MDS Codes to Yield an MSR Code », FAST 2018. Ce sont des codes MSR construits par couplage de couches d'un code MDS. Dans Ceph, à 1,25x de surcoût : trafic de réparation ÷2,9, lectures disque ÷3,4, temps de réparation ÷3. Le plugin a été intégré à Ceph — [USENIX FAST18](https://www.usenix.org/conference/fast18/presentation/vajha)
- Critique de Clay (FAST 2026, LESS) : la sous-paquetisation est exponentielle et la réparation multiplie les lectures non contiguës de sous-blocs. LESS propose des codes dérivés de RS à sous-paquetisation petite et configurable — [fast26-cheng.pdf](https://www.usenix.org/system/files/fast26-cheng.pdf)
- **Elastic transformation** : Tang, Cheng et al., INFOCOM 2023. Transforme un code de base quelconque en code à bande passante de réparation réduite, avec une sous-paquetisation réglable (prototype HDFS) — [PDF](https://keyuncheng.github.io/files/publications/infocom23et.pdf). Set Transformation (arXiv 2405.02713, 2024) gagne encore 2–6,6 % de bande passante par rapport aux codes ET — [arXiv](https://arxiv.org/abs/2405.02713)
- **Piggybacking** : Rashmi, Shah, Ramchandran, « A piggybacking design framework for read-and download-efficient distributed storage codes », IEEE TIT 63(9):5802–5820, 2017. Économie moyenne de 25 à 50 % sur les lectures et téléchargements pour réparer des nœuds de parité — [arXiv:1302.5872](https://arxiv.org/pdf/1302.5872). Motivation pratique : environ 50 To/jour de trafic inter-rack évitable sur le cluster entrepôt de Facebook (HotStorage 2013) — [USENIX HotStorage13](https://www.usenix.org/conference/hotstorage13/solution-network-challenges-data-recovery-erasure-coded-distributed-storage)
- WiseCode (OSDI 2026) classe Clay et RS-ET parmi les « vector codes » sous-paquetisés — [osdi26-cai.pdf](https://www.usenix.org/system/files/osdi26-cai.pdf)

### Inferences
- **Transposition intra-fichier proposée** : une LRC à deux niveaux.
  - Niveau local : une parité XOR, ou RS(g+1), par groupe de g chunks contigus en adresse logique (par exemple g = 16–64). Elle répare une corruption isolée en lisant seulement le groupe : une réparation incrémentale rapide, utile pour `mount` et un self-heal à la lecture.
  - Niveau global : RS-FFT sur l'ensemble pour les rafales.
  - Pour le même budget de ~5 %, cela coûte un peu de capacité de correction globale contre une réparation locale en O(g) au lieu de O(stripe). Hypothèse à mesurer, pas un résultat publié pour ce cas.
- Les codes MSR (Clay, ET, LESS) minimisent les octets transférés depuis d'autres nœuds. Dans un seul fichier, ce coût n'existe pas : **Learn, ne pas Build**.
- Le travail sur les wide stripes rappelle qu'avec un seul grand stripe (n très grand, 5 % de parité), toute réparation lit tout le stripe. D'où l'intérêt de stripes bornés ou d'une localité explicite.

### Gaps
- Aucune publication trouvée sur une LRC appliquée **à l'intérieur d'un fichier d'archive** (au-delà de PAR3, qui permet plusieurs matrices).
- Le texte complet de Kadekodi 2023 n'a pas été lu (construction exacte non vérifiée).
- Optimal-LRC (Tamo–Barg, 2014, fondateur) n'a pas été consulté directement.

## 3. Entrelacement et disposition tenant compte des rafales ; protection des métadonnées ; études d'injection de fautes

### Takeaway
Les erreurs de secteur latentes et les erreurs flash non corrigibles sont **spatialement corrélées** : 20 à 60 % des erreurs ont une voisine à moins de 10 secteurs. Les shards d'un même stripe doivent donc être éloignés physiquement (entrelacement). Les métadonnées critiques doivent être répliquées à des emplacements distants et pouvoir s'identifier elles-mêmes. Le travail CORDS (FAST 2017) montre qu'avoir de la redondance ne suffit pas : il faut tester systématiquement, par injection de fautes, que le code l'utilise réellement.

### Cited Findings
- **Secteurs latents (LSE)** : Bairavasundaram et al., SIGMETRICS 2007 (fondateur). Localité spatiale et temporelle significative. Un disque ayant déjà une LSE est plus susceptible d'en développer d'autres. Plus de 60 % des erreurs sont détectées par scrubbing — [PDF](https://pages.cs.wisc.edu/~remzi/Classes/739/Fall2015/Papers/latent-sigmetrics07.pdf)
- Schroeder, Damouras, Gill, « Understanding Latent Sector Errors and How to Protect Against Them », FAST 2010 et ACM TOS (fondateur). Selon les slides, 20 à 60 % des erreurs ont une voisine à moins de 10 secteurs. L'article traite aussi la redondance intra-disque et le scrubbing ; le texte complet n'a pas été relu ici — [PDF FAST10](https://static.usenix.org/events/fast10/tech/full_papers/schroeder.pdf), [slides](https://static.usenix.org/events/fast10/tech/slides/schroeder.pdf)
- Résumé d'EMC sur le scrubbing : environ 50 % des LSE sont à moins d'environ 10 Mo de distance logique — [slides Oprea FAST10](https://static.usenix.org/events/fast10/tech/slides/oprea.pdf) (cité via le résultat de recherche)
- **Flash** : Schroeder, Lagisetty, Merchant, « Flash Reliability in Production: The Expected and the Unexpected », FAST 2016, sur six ans de flottes Google. Le RBER ne prédit pas les erreurs non corrigibles. Les slides indiquent que 26 à 60 % des disques ont au moins une erreur non corrigible, soit 2 à 6 jours-disque sur 1000 ; un autre résumé donne 20 à 63 % (incohérence à vérifier dans l'article). Les SSD ont un taux de remplacement plus bas que les HDD mais davantage d'erreurs non corrigibles — [USENIX](https://usenix.org/node/194415), [Google Research](https://research.google/pubs/flash-reliability-in-the-field-the-expected-and-the-unexpected/), [slides FMS](https://files.futurememorystorage.com/proceedings/2016/20160811_S303F_Shroeder.pdf)
- **CORDS** : Ganesan, Alagappan, Arpaci-Dusseau, Arpaci-Dusseau, « Redundancy Does Not Imply Fault Tolerance », FAST 2017, pp. 149–166. Dans huit systèmes distribués, une seule faute d'un bloc du FS local provoque perte, corruption ou indisponibilité. La redondance est sous-utilisée, et le traitement des crashs est confondu avec celui des corruptions. Outils : errfs (FUSE d'injection) et errbench — [USENIX FAST17](https://www.usenix.org/conference/fast17/technical-sessions/presentation/ganesan), [version ACM TOS](https://dassl-uiuc.github.io/pdfs/papers/cords-tos.pdf)
- **ZFS ditto blocks** : les métadonnées sont stockées plusieurs fois, sur des disques différents si possible. Avec copies=1, la plupart des métadonnées existent en 2 copies ; jusqu'à 3 si l'utilisateur demande plus de copies de données. La propriété `redundant_metadata` arbitre entre performance d'écriture et nombre de copies — [Oracle docs](https://docs.oracle.com/en/operating-systems/solaris/oracle-solaris/11.4/manage-zfs/copies-property.html), [freebsd review](https://reviews.freebsd.org/rGfaf0f58c69607a15e2d1563567afb815842805de)
- **btrfs** (fil de 2014) : profil DUP pour les métadonnées. Remarque : les superblocs ne sont qu'une petite partie des métadonnées, donc les répliquer ne couvre pas l'essentiel — [linux-btrfs (Hugo Mills)](https://lore.kernel.org/linux-btrfs/20140517142457.GB2537@carfax.org.uk/)
- PAR3 recommande de répéter les paquets non reconstructibles (Start, Matrix, Root). Chaque paquet porte un magic, un checksum, une longueur et un InputSetID, ce qui le rend auto-identifiant : un paquet au checksum invalide est ignoré, et les autres sont retrouvés par balayage — [Spécification PAR3](https://parchive.github.io/doc/Parity_Volume_Set_Specification_v3.0.html)

### Inferences
- **Disposition recommandée** :
  - Ne pas regrouper la parité à la fin du fichier en un seul bloc contigu, car une rafale de fin de fichier (troncature) emporte à la fois la parité et le trailer. Répartir la parité en plusieurs segments.
  - Affecter les shards d'un stripe par entrelacement (shard i du stripe s à l'offset i·S + s), pour qu'une rafale de L octets touche au plus ⌈L/taille_shard⌉ shards **par stripe**.
  - Les données de corrélation (< 10 secteurs, ~10 Mo) donnent l'ordre de grandeur de rafale à absorber.
- **Métadonnées** :
  - Trailer répliqué en tête et en queue, plus éventuellement au milieu, comme les superblocs.
  - Chaque segment de parité et chaque bloc d'index s'identifient eux-mêmes : magic, version, UUID d'archive, index de stripe et de shard, CRC32C/BLAKE3. Une archive dont le trailer est perdu reste alors reconstructible par balayage.
  - Protéger l'index lui-même par RS, ce qui suppose de connaître la géométrie de parité depuis plusieurs répliques.
- **Tests** : construire un harnais d'injection à la CORDS (octet inversé, secteur à zéro, rafale, troncature, sur chaque structure : trailer, index, parité, chunk). L'utiliser comme garde-fou CI ; c'est la prévention « failure memory » de RAIDER.

### Gaps
- Pas de source primaire consultée sur bcachefs (réplicas de métadonnées, `metadata_replicas`) ni sur le comportement actuel de btrfs DUP.
- Pas de chiffre trouvé sur la taille typique des rafales en octets pour la flash grand public (USB, SD) : un gap important pour les supports d'archivage.

## 4. Réparation inter-versions et adressée par contenu

### Takeaway
L'adressage par contenu (BLAKE3 par chunk) permet une réparation « gratuite » : tout chunk corrompu dont le hash est connu peut être récupéré **depuis n'importe quelle source** (archive voisine, cache, dépôt distant, fichiers d'origine re-chunkés), puis vérifié par le hash. Les outils existants (casync/desync seeds, restic repair packs) font de la réutilisation de chunks, mais aucun ne combine RS local et récupération inter-sources. C'est une piste d'innovation pour tholosvault. Contrepartie connue : la déduplication amplifie l'impact de la perte d'un chunk partagé.

### Cited Findings
- **casync** : chunks identifiés par SHA512-256 du contenu non compressé, stockés dans un « chunk store ». `--seed=PATH` permet d'utiliser des fichiers ou répertoires locaux comme source de chunks ; la sortie préexistante sert de seed par défaut. Stocker plusieurs versions d'un même flux dans un même store est très efficace — [man casync](https://man.archlinux.org/man/extra/casync/casync.1.en), [systemd/casync](https://github.com/systemd/casync)
- **desync** : reflink des blocs correspondants depuis les seeds (Btrfs/XFS) et « self-seed » (le fichier en cours d'écriture devient lui-même une source) — [folbricht/desync](https://pkg.go.dev/github.com/folbricht/desync). Écueil : reflinker depuis une sortie préexistante écrasée échoue ; le contournement est un snapshot passé en seed (casync issue #240) — [casync #240](https://www.github.com/systemd/casync/issues/240)
- **restic `repair packs`** (expérimental, `RESTIC_FEATURES=repair-packs-v1`) : extrait les blobs intacts des packs endommagés, reconstruit l'index et retire les packs fautifs. `repair snapshots` retire ensuite les références à des blobs disparus, avec une perte de données limitée. Seul `check --read-data` détecte les blobs corrompus — [man restic-repair-packs](https://man.archlinux.org/man/restic-repair-packs.1.en), [restic troubleshooting](https://restic.readthedocs.io/en/stable/077_troubleshooting.html)
- **PAR3 incrémental** : une sauvegarde incrémentale référence l'InputSetID parent et réutilise ses blocs. C'est un modèle de chaînage de versions avec parité — [Spécification PAR3](https://parchive.github.io/doc/Parity_Volume_Set_Specification_v3.0.html)
- **Déduplication et fiabilité** :
  - La déduplication amplifie l'impact d'une perte : un chunk partagé perdu touche tous les fichiers qui le référencent.
  - PFP calcule la parité par fichier avant la déduplication — [SRDS 2018 PFP](https://ranger.uta.edu/~jiang/publication/Conferences/2018/2018-SRDS-Improving%20Reliability%20of%20Deduplication-based%20Storage%20Systems%20with%20Per-File%20Parity.pdf)
  - L'étude de simulation de Fu, Han, Lee et al. juge la fiabilité « débattable » et mesure les pertes au niveau chunk et au niveau fichier — [par.nsf.gov](https://par.nsf.gov/servlets/purl/10100342)
  - Les métriques « chunk reliability » et « chunk loss severity » de Nam et al. sont citées dans une revue de l'EC — [Lee et al., ACM TOS 2024 survey](https://www.cse.cuhk.edu.hk/~pclee/www/pubs/tos24ecsurvey.pdf)
  - RAD propose un codage tenant compte du compteur de références plutôt qu'un EC uniforme des chunks uniques — même source

### Inferences
- **Réparation en cascade proposée pour `tholos repair`**, par ordre de coût et de confiance :
  1. Réplique interne : trailer ou index dupliqué.
  2. Parité locale ou LRC.
  3. Parité globale RS.
  4. **Sources externes adressées par contenu** : autres versions de l'archive, cache local de chunks, fichiers source re-chunkés via FastCDC (le même chunker reproduit les mêmes frontières), dépôt distant.

  Chaque chunk récupéré est accepté **uniquement** si son BLAKE3 correspond au hash de feuille du Merkle. Une source externe ne peut donc pas injecter de données fausses, ce qui en fait une réparation à confiance zéro sur la source.
- Les sources externes **augmentent la capacité effective de correction** : un chunk restauré depuis l'extérieur n'a plus besoin d'être décodé par RS. La parité RS est alors réservée aux chunks introuvables ailleurs. Combinaison innovante : calculer d'abord l'ensemble des effacements non résolubles par les sources externes, puis vérifier s'il tient dans la capacité RS.
- **Pondération par référence** (inspirée de RAD) : les chunks très référencés, et l'index lui-même, pourraient recevoir plus de redondance (copies ditto ou parité supplémentaire).

### Gaps
- Pas de publication trouvée sur une « réparation RS + récupération depuis des pairs ou versions par hash » dans un format d'archive. IPFS/bitswap, git packs, borg `check --repair` et zsync n'ont pas été couverts par les sources récupérées.
- Le comportement exact de borg `check --repair` (remplacement de chunks manquants par des zéros puis « healing » si le chunk réapparaît) relève de la mémoire et n'est pas sourcé ici : à vérifier dans la documentation de borg.

## 5. Garanties probabilistes : ne jamais revendiquer un succès au-delà de la capacité ; vérifier après réparation

### Takeaway
Un code MDS (RS) corrige avec certitude jusqu'à m **effacements localisés**. Grâce aux hashes BLAKE3 par chunk et aux CRC par shard, tholosvault transforme toute erreur en effacement localisé, ce qui permet d'utiliser toute la capacité m au lieu de m/2. Au-delà de m effacements, la réparation doit échouer explicitement. Le succès n'est jamais revendiqué sans revérification de bout en bout : feuilles BLAKE3, racine Merkle, puis CRC du trailer.

### Cited Findings
- Les codes fontaine et les matrices « sparse random » ont une probabilité d'échec non nulle même avec suffisamment de symboles. Pour RaptorQ, l'échec vaut environ 1/256^(h+1) avec h symboles en excès — [docs.rs raptorq](https://docs.rs/crate/raptorq/latest). Pour PAR3, la matrice sparse random a « une petite probabilité d'échec dans les cas extrêmes », alors que la matrice Cauchy est toujours inversible — [Spécification PAR3](https://parchive.github.io/doc/Parity_Volume_Set_Specification_v3.0.html). Pour Wirehair, ≈ 0,4–1,8 % d'échec à exactement K paquets — [catid/wirehair](https://github.com/catid/wirehair)
- PAR3 : le checksum du paquet Root couvre tout l'ensemble d'entrée (contenu, arborescence, métadonnées), et les décodeurs revérifient ces checksums à la fin de la récupération — [Spécification PAR3](https://parchive.github.io/doc/Parity_Volume_Set_Specification_v3.0.html)
- CORDS : beaucoup de systèmes confondent la récupération après crash et la récupération après corruption, et ne détectent ni n'exploitent correctement la redondance — [FAST17](https://www.usenix.org/conference/fast17/technical-sessions/presentation/ganesan)
- Seule une vérification des données (`check --read-data`) détecte les blobs corrompus ; une vérification de l'index seul ne suffit pas — [restic troubleshooting](https://restic.readthedocs.io/en/stable/077_troubleshooting.html)

### Inferences
- **Contrat de réparation proposé** (testable) :
  1. **Diagnostic** : lister les effacements par stripe (shard dont le CRC ou le BLAKE3 ne correspond pas, ou illisible).
  2. **Décision a priori** : si effacements(stripe) > m(stripe) après sources externes, déclarer le stripe **irréparable** sans tenter de décoder. Sinon, décoder.
  3. **Vérification a posteriori** obligatoire : chaque chunk reconstruit doit correspondre à sa feuille BLAKE3, la racine Merkle est recalculée, puis le trailer est vérifié.
  4. **Rapport** :
     - réparé (vérifié) ;
     - partiellement réparé (liste des chunks ou fichiers perdus, comme `repair snapshots` de restic) ;
     - irréparable.
  5. **Écriture** dans un nouveau fichier puis renommage atomique, sans modification en place, pour une réparation idempotente et rejouable.
- Ne jamais utiliser le décodage RS « à erreurs non localisées » (correction de m/2 erreurs) : il peut faire un mauvais décodage silencieux. Les hashes rendent cette fonctionnalité inutile.
- Le risque résiduel de faux succès est borné par la probabilité de collision BLAKE3 (256 bits). C'est négligeable, mais le rapport doit le dire, en distinguant « vérifié cryptographiquement » de « CRC seul » pour le trailer.

### Gaps
- Aucune source quantitative trouvée sur les taux de faux succès des outils de réparation existants (par2, restic, borg).
- Aucun modèle publié de MTTDL pour une archive mono-fichier avec parité interne ; il faudra le simuler à partir des distributions LSE et flash ci-dessus.
