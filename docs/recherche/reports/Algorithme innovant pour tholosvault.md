# Sceller des extents par similarité, garder l'identité stable

> **Rectificatif (2026-12-04).** La revue d'antériorité qui a suivi ce rapport ([Antériorité et preuves extents scellés](Antériorité%20et%20preuves%20extents%20scellés.md)) invalide deux affirmations ci-dessous. Le regroupement par similarité avant compression est publié (Migratory Compression, FAST'14), fait en open source (DwarFS, ordre nilsimsa reproductible) et revendiqué par des brevets EMC/Dell actifs jusqu'en 2034 environ. L'« ordre déterministe » n'est donc pas une nouveauté en soi. C1 est recentré sur C1-core (ordre canonique sur chunks CDC adressés par BLAKE3, vérification Merkle par chunk dans l'extent, parité RS alignée sur extents et plages HTTP, tête de démarrage scellée) ; le regroupement par similarité devient l'option C1-S, désactivée par défaut et soumise à une analyse de liberté d'exploitation.

Le candidat le plus solide pour tholosvault n'est ni un nouveau chunker ni un nouveau code correcteur, mais un **algorithme de packing au scellement** : garder l'identité logique actuelle (chunks FastCDC, `ChunkId = BLAKE3(clair)`) et regrouper de façon déterministe les chunks *similaires* en extents compressés ensemble, avec une clé de ressemblance **locale** qui rend l'ordre physique stable quand le corpus change, une vérification qui reste par chunk et une parité alignée sur les extents. Les preuves externes sont fortes mais indirectes : le réordonnancement par similarité retire jusqu'à **42,9 % du stockage physique en gardant 91–99 % des IOPS aléatoires** ([Huang et al., arXiv 2611.22847](https://arxiv.org/abs/2611.22847)), et la réutilisation limitée aux runs contigus de 128 Ko ou plus récupère **39–67 % du volume** sans pénaliser le chargement paresseux ([SLIDE, arXiv 2612.05677](https://arxiv.org/html/2612.05677)). Aucune source lue ne combine CDC, regroupement par similarité, ordre déterministe, vérification Merkle par chunk et parité Reed–Solomon dans un format montable : c'est l'angle publiable, à condition de passer une revue d'antériorité ciblée (packfiles restic/kopia/borg, DwarFS, casync, zchunk, brevets). Quatre autres candidats complètent ce choix : réparation multi-source adressée par contenu, ordonnanceur conjoint fetch/vérification/réparation, LRC intra-fichier tenant compte des rafales, et recompression DEFLATE avec points de reprise. Le chunker lui-même n'est plus un sujet d'innovation : le découpage atteint déjà des débits de l'ordre de 10 Go/s, et le choix se fait « à 10 % près ». Les gains les plus rapides viennent de réglages FUSE/WinFsp et de la fusion des plages HTTP. Ils répondent directement aux deux contre-performances connues : un montage à 0,26× du débit du cœur et un débit HTTP très inférieur à curl.

Note de contexte : le programme R&D (`docs/recherche/programme-rd-tholos.md`, backlog TV-RD-001 à 030) se trouve sur la branche `docs/programme-rd` (commit `1cc2c6b`, PR #40 non fusionnée) et pas encore sur `main`. Les renvois TV-RD ci-dessous suivent cette version.

## Le chunker est un problème réglé, la marge est dans la disposition physique

La littérature 2024–2026 sur le CDC est dominée par la vitesse. SeqCDC, sans hachage, gagne 1,5 à 3,1× de débit à économie d'espace similaire ([SeqCDC, Middleware 2024](https://cs.uwaterloo.ca/~alkiswan/papers/SeqCDC_Middleware24.pdf)). Sa version vectorisée atteint **~10 Go/s à 16 Ko de taille moyenne**, soit 2,8× FastCDC selon les auteurs ([arXiv 2505.21194](https://arxiv.org/html/2505.21194v1)). VectorCDC accélère RAM, AE et MAXP de 8 à 26× par rapport aux CDC vectorisés existants ([arXiv 2508.05797](https://arxiv.org/abs/2508.05797v2)). L'évaluation indépendante de Gregoriadis et al. tempère ces annonces. RAM devient pathologique sur données à basse entropie. Le paramétrage AE répandu produit des chunks 13 à 39 % trop petits. La recommandation retenue est **Gear avec normalisation, c'est-à-dire FastCDC**, en version SIMD quand elle existe ([arXiv 2409.06066](https://arxiv.org/html/2409.06066v3)) ; la suite ICDE 2027 le confirme ([arXiv 2610.13704](https://arxiv.org/abs/2610.13704)). Pour tholosvault, où zstd niveau 15 et BLAKE3 coûtent bien plus que le découpage, changer de chunker est une optimisation, pas une nouveauté défendable. Les mesures publiées visent d'ailleurs surtout 512 o–16 Ko, pas 64–256 Kio.

Le même article fournit en revanche l'argument structurel. **La déduplication baisse quand la taille cible augmente**, surtout sur du code ([arXiv 2409.06066](https://arxiv.org/html/2409.06066v3)). Un compromis unique à 64–256 Kio sacrifie donc soit la déduplication, soit le ratio et le nombre de requêtes. Les systèmes qui ont résolu cette tension l'ont fait en découplant l'identité de la disposition physique. MFDedup réorganise hors ligne par classes de versions et restaure **2,63 à 11,64× plus vite** ([USENIX FAST'21](https://www.usenix.org/conference/fast21/presentation/zou)). HAR accélère la restauration de 2,6 à 17× en réécrivant 0,45 à 1,99 % des données ([USENIX ATC'14](https://www.usenix.org/conference/atc14/technical-sessions/presentation/fu_min)). SLIDE isole les chunks chauds dans un blob contigu et ne réutilise que les runs de 128 Ko ou plus ([arXiv 2612.05677](https://arxiv.org/html/2612.05677)). DwarFS, avec gros blocs et tri nilsimsa, annonce un ratio de **153 contre 14,6 pour SquashFS**. Ce chiffre est auto-déclaré, sur un corpus Perl extrêmement redondant ([mhx/dwarfs](https://github.com/mhx/dwarfs)), et ne se transpose pas tel quel. Une archive immuable comme tholosvault a un avantage que la déduplication inline n'a pas : elle peut calculer une disposition globale **une seule fois, au scellement**. Le programme R&D pose déjà ce principe : identité logique stable, disposition physique adaptable.

## Classement des cinq candidats

| Rang | Candidat | Nouveauté défendable | Gain attendu (source) | Coût | Tickets principaux |
|---|---|---|---|---|---|
| **1 (principal)** | C1 — Extents scellés par similarité à clé locale | Moyenne à forte (combinaison) | jusqu'à −42,9 % de stockage dans un cadre voisin ; cible maison ≥ 10 % de coût J | Moyen | TV-RD-007, 013, 003, 018, 028 |
| 2 | C2 — Réparation multi-source adressée par contenu, décision a priori | Moyenne (lacune explicite) | non chiffré publiquement ; cible ≥ 50 % d'octets lus en moins | Faible | TV-RD-014, 015, 017 |
| 3 | C3 — Ordonnanceur conjoint fetch/vérification/réparation sous échéance | Moyenne, antériorité « coded fetching » à vérifier | lazy pull 7,4–9,3×, seuil de bascule à 80 % (SOCI) | Moyen à élevé | TV-RD-008, 010, 011, 012, 023 |
| 4 | C4 — LRC intra-fichier, entrelacement anti-rafale, superbloc auto-identifiant | Faible à moyenne | lecture de réparation 3 au lieu de 6 fragments (LRC Azure) | Faible à moyen | TV-RD-016, 014, 026 |
| 5 | C5 — Recompression DEFLATE avec points de reprise | Moyenne, antériorité gzip indexé à vérifier | ~30 % sur silesia.zip (precomp) | Moyen | TV-RD-020, 021 |

Critères de classement : force de la preuve de gain, largeur de la lacune bibliographique, coût du prototype et effet sur les priorités « critiques » du programme (Stream, Repair). C1 l'emporte parce que c'est le seul candidat dont le gain est déjà chiffré dans un cadre voisin. Il alimente en plus les deux moteurs critiques : moins de requêtes Range pour Stream, `frame_id` d'extent pour Repair. C2 vient juste derrière : sa lacune est la plus nette et son coût le plus bas, mais aucun chiffre externe n'en estime le gain.

## Candidat principal C1 : extents scellés par similarité, ordre stable

**Principe.** Les chunks FastCDC et leurs `ChunkId` restent inchangés. Au scellement, chaque chunk reçoit une clé de ressemblance calculée sur son seul contenu : des super-features de type Finesse/Odess, par exemple le plus petit min-hash de sous-blocs. Les chunks sont répartis en seaux selon cette clé, triés par `ChunkId` dans chaque seau, puis découpés en extents de 128 Kio à 4 Mio. Chaque extent est compressé en une trame zstd, avec dictionnaire optionnel par seau. Le dictionnaire est stocké comme objet adressé par BLAKE3 dans le Merkle, sur le modèle du dictionnaire identifié par hash de la [RFC 9842](https://www.rfc-editor.org/rfc/rfc9842.html). En tête d'archive, un « hot set » issu d'un manifeste de trace explicite et versionné est rangé contigu, sur le modèle FaaSnap/SLIDE. Une lecture récupère l'extent, le décompresse et vérifie chaque chunk servi contre sa feuille BLAKE3. Les stripes RS sont alignés sur des groupes d'extents de taille bornée. Les zones nulles sont représentées comme extents creux, ce qui neutralise la pathologie basse entropie relevée par Gregoriadis et al.

**Nouveauté revendiquée et antériorité.** Chaque brique a un antécédent. Le réordonnancement par similarité avec choix de disposition par compression d'échantillons vient de Huang et al., sur un FS distribué et non sur des chunks CDC ([arXiv 2611.22847](https://arxiv.org/abs/2611.22847)). Le tri nilsimsa avec gros blocs vient de DwarFS ([mhx/dwarfs](https://github.com/mhx/dwarfs)). La réutilisation par runs contigus et les blobs chauds viennent de SLIDE ([arXiv 2612.05677](https://arxiv.org/html/2612.05677)). La réorganisation hors ligne vient de MFDedup ([FAST'21](https://www.usenix.org/conference/fast21/presentation/zou)). La revendication porte sur trois propriétés absentes de ces travaux :

- un **ordre physique déterministe à clé locale**. L'observation de gwern, selon laquelle il n'existe pas d'ordre de similarité déterministe local parce que les voisins d'un fichier dépendent de fichiers lointains ([gwern.net/sort](https://gwern.net/sort)), est précisément le verrou levé ici : ajouter un fichier ne perturbe que les seaux de ses nouveaux chunks ;
- la **vérification Merkle par chunk à l'intérieur d'un extent partagé** ;
- l'**alignement extents–parité RS–plages HTTP** dans un seul format montable.

Les notes signalent explicitement que l'antériorité n'est pas épuisée. Restent à examiner avant toute phrase « premier » ou « nouveau », à consigner dans le registre TV-RD-028 :

- les packfiles de restic et de kopia, ainsi que les segments de borg, qui regroupent déjà des blobs ;
- casync et zchunk ;
- l'ordre exact de DwarFS et sa stabilité quand on ajoute des fichiers ;
- les travaux de 2025–2026 cités par Huang et al. ;
- les brevets Data Domain sur l'agencement des segments.

**Gain attendu chiffré.** Les sources fixent un plafond plausible, pas une prévision. Huang et al. observent jusqu'à −42,9 % de stockage avec 91–99 % des IOPS aléatoires et 94–108 % du débit séquentiel. Le coût principal se paie à l'écriture ([arXiv 2611.22847](https://arxiv.org/abs/2611.22847)). Pour tholosvault, le programme fixe des cibles plus modestes :

- H-CDC-A : au moins 10 % de baisse du coût `J = α·stocké + β·décompressé/lecture + γ·requêtes + δ·métadonnées` à frontières FastCDC identiques ;
- H-Compress-C : 5 à 15 % de gain sur petits fichiers, avec un p99 d'amplification d'une lecture de 4 Kio inférieur à 4 Mio.

Un dictionnaire n'apporte probablement que quelques pourcents à 64–256 Kio. Les gains documentés portent sur des objets de quelques Ko, par exemple un ratio qui passe de 2,3× à 3,9× sur des chunks d'environ 730 octets ([issue GitHub](https://github.com/cq27-dev/rag-rat/issues/77)), et un ralentissement du décodage est signalé sur les documents courts ([zstd #4175](https://github.com/facebook/zstd/issues/4175)). Le gain viendra surtout de trames plus grosses que l'unité d'identité et du voisinage par similarité.

**Hypothèse réfutable et seuil go/no-go.** *À frontières FastCDC inchangées, le packing par similarité à clé locale réduit d'au moins 10 % le coût J par rapport à « une trame zstd-15 par chunk », avec un p99 d'amplification sous 4 Mio pour une lecture de 4 Kio, un décodage p95 au plus 1,2× la référence, un rappel de déduplication inter-versions inchangé à 0,1 point près, et une stabilité de packing telle que l'ajout de 1 % de fichiers modifie au plus 5 % des extents hors ceux qui reçoivent des chunks neufs.* Ce dernier seuil est une proposition à calibrer. Go si toutes les conditions tiennent. No-go si le gain J est inférieur à 4 %. Le cas est alors consigné comme résultat négatif dans TV-RD-029, conformément à la règle du programme : « un gain de 2–4 % est un résultat négatif à publier ».

**Protocole.**

1. Préalables : identité figée (TV-RD-001, profil `ChunkProfile` TV-RD-002) et échantillons bruts du banc (TV-RD-004).
2. Corpus versionnés : arbres de sources sur 3 à 10 versions, documents bureautiques, images VM, packs Virtual Learn réels, plus le corpus pathologique TV-RD-006.
3. Quatre variantes :
   - V0 : une trame par chunk (état actuel) ;
   - V1 : packer glouton contigu de TV-RD-007 ;
   - V2 : V1 avec seaux de similarité ;
   - V3 : V2 avec dictionnaire par seau (banc TV-RD-018).
4. Métriques : octets stockés nets, dictionnaires et métadonnées compris ; octets décompressés par lecture ; nombre de requêtes Range sur trace rejouée (TV-RD-022) ; p50/p95/p99 de lecture montée ; temps de pack.
5. Déterminisme : pack double octet pour octet ; `frame_id` stable sur pack identique (TV-RD-013).
6. Stabilité : nombre d'extents modifiés après ajout ou suppression de fichiers.

Le tout est publié via le bundle de reproductibilité TV-RD-027. En phase 2, un profil CDC plus fin (8–16 Kio) devient testable sans casser v1 grâce au registre de profils, puisque la disposition absorbe le surcoût de requêtes.

**Outils.**

- **Adopt** : crate `zstd` (trames indépendantes, entraînement de dictionnaire, voir [docs.rs zstd::dict](https://docs.rs/zstd/latest/zstd/dict/index.html)), `blake3`, et le format seekable zstd comme référence d'index ([spécification](https://github.com/facebook/zstd/blob/dev/contrib/seekable_format/zstd_seekable_compression_format.md)).
- **Adapt** : super-features Finesse/Odess pour la clé locale ([Finesse, FAST'19](https://www.usenix.org/conference/fast19/presentation/zhang)), et sélection de disposition par compression d'échantillons de Huang et al.
- **Learn** : DwarFS (segmenter, catégoriseurs), EROFS (compression à taille de sortie fixe, codec par inode, voir [doc noyau](https://docs.kernel.org/filesystems/erofs.html)), SLIDE et MFDedup.
- **Build** : le packer à clé locale et le sidecar d'extents (TV-RD-003).

**Risques.**

- L'amplification de lecture peut annuler le gain sur les accès aléatoires fins.
- La qualité de la clé locale est incertaine : aucune étude ne compare SimHash, MinHash, TLSH et nilsimsa comme critère de regroupement pour la compression.
- Le temps de scellement augmente.
- Le versionnage des dictionnaires doit rester compatible avec le principe du décodeur universel, c'est-à-dire un identifiant de codec et de dictionnaire dans chaque en-tête ([Meta, OpenZL](https://engineering.fb.com/2025/10/06/developer-tools/openzl-open-source-format-aware-compression-framework/)).
- La déduplication et le regroupement entre locataires sont interdits pour les espaces confidentiels (TV-RD-024) : les seaux doivent rester confinés à un locataire.

## Quatre candidats secondaires, chacun branché sur un moteur

### C2 — Réparation multi-source, échec déclaré avant tout décodage

**Principe.** `tholos repair` traite chaque source externe adressée par contenu comme un **effaceur d'effacements**. Les sources sont : versions voisines, cache local, fichiers d'origine re-découpés par le même FastCDC, dépôt distant. Le planificateur suit cinq étapes :

1. Diagnostiquer les shards invalides par CRC ou BLAKE3.
2. Retirer ceux que les sources externes fournissent, en acceptant un chunk seulement si son hash égale la feuille Merkle. C'est une confiance zéro envers la source.
3. Déclarer le stripe irréparable, sans décoder, si les effacements restants dépassent `m`.
4. Sinon, décoder par RS en mode effacements uniquement, jamais en mode « erreurs non localisées ».
5. Revérifier les feuilles, la racine puis le trailer, et écrire un fichier neuf remplacé atomiquement.

Les modes exact (`frame_id`) et content (`clear_id`) restent séparés (TV-RD-017).

**Nouveauté et antériorité.** casync réutilise des chunks via `--seed` ([man casync](https://man.archlinux.org/man/extra/casync/casync.1.en)). desync fait du self-seed par reflink ([desync](https://pkg.go.dev/github.com/folbricht/desync)). restic `repair packs` récupère les blobs intacts ([man restic-repair-packs](https://man.archlinux.org/man/restic-repair-packs.1.en)). PAR3 chaîne des versions incrémentales avec parité ([spécification PAR3](https://parchive.github.io/doc/Parity_Volume_Set_Specification_v3.0.html)). Aucun de ces outils ne combine récupération inter-sources par hash et parité RS locale avec une décision de capacité a priori. Restent à vérifier : borg `check --repair` (dont le comportement n'est pas sourcé dans les notes), IPFS/bitswap, packs git et zsync.

**Gain et hypothèse.** Aucun chiffre publié n'existe pour ce cas : c'est à la fois la faiblesse et la lacune exploitable. Seuil H-Repair-A : sur 3 à 10 versions modifiées à 20 % au plus, au moins **50 % d'octets lus en moins** à taux de récupération égal (TV-RD-015). La propriété inverse est bloquante : au-delà de la capacité déclarée, la réparation n'annonce **jamais** un succès (fuzzing TV-RD-026). **Protocole** : corruption injectée par TV-RD-016, comparaison « RS seul » contre « inter-versions puis RS » dans le planificateur sans écriture TV-RD-014. **Outils** : Adopt `reed-solomon-simd`, MDS, jusqu'à 32 768 + 32 768 shards, ~1 Gio/s au décodage pour 1000:100 selon l'auteur ([AndersTrier/reed-solomon-simd](https://github.com/AndersTrier/reed-solomon-simd)) ; Learn casync/desync/restic ; Build le planificateur. **Risques** : la déduplication amplifie la perte d'un chunk partagé ([revue Lee et al., ACM TOS 2024](https://www.cse.cuhk.edu.hk/~pclee/www/pubs/tos24ecsurvey.pdf)), ce qui suggère une redondance pondérée par le nombre de références ; une source externe peut être indisponible ; enfin le mode content change l'identité physique.

### C3 — Ordonnanceur conjoint fetch, vérification et réparation sous échéance

**Principe.** Pour chaque chunk manquant, l'ordonnanceur à files Q0 à Q3 choisit l'option la moins coûteuse sous l'échéance FUSE, parmi trois :

- une requête Range sur le chunk seul ;
- une requête Range coalescée qui l'englobe ;
- une reconstruction RS à partir de shards déjà présents, utile quand le serveur est lent.

Il bascule aussi de lui-même du mode paresseux au pull complet parallèle quand la densité d'accès observée dépasse un seuil calibré. **Antériorité** : SOCI mesure un pull à froid ramené de ~20 s à ~2,8 s, et un point de bascule à **80 % de densité d'accès**, au-delà duquel le pull complet gagne ([arXiv 2607.06868](https://arxiv.org/abs/2607.06868)). Starlight montre que les approches par morceaux se dégradent quand le RTT augmente ([NSDI'22](https://www.usenix.org/conference/nsdi22/presentation/chen-jun-lin)). FaaSnap gagne jusqu'à 3,5× en réordonnant le working set ([EuroSys'22](https://www.sysnet.ucsd.edu/~voelker/pubs/faasnap-eurosys22.pdf)). Le prefetch de Nydus gaspille de la bande passante ([slides CoFS FAST'26](https://www.usenix.org/system/files/fast26_slides_wang-li.pdf)). La reconstruction RS comme source alternative n'apparaît dans aucune source lue. La littérature du stockage distribué sur la lecture codée contre la latence de queue doit cependant être examinée avant toute revendication : c'est le principal risque d'antériorité.

**Hypothèses.**

- H-Stream-B : au moins 40 % de requêtes en moins pour une amplification réseau de 1,20× au plus.
- H-Stream-D : la politique hybride bat les deux politiques fixes sur au moins 80 % des charges.
- Plancher industriel : 0,80× curl.

Rien n'est mesurable avant le banc H9 v2 (TV-RD-008 : serveur hors processus, `tc netem`, ETag modifié), qui est bloquant. **Outils** : Adopt la machine à états de cache et le vol unique (TV-RD-009) ; Learn SOCI et Nydus ; Build l'ordonnanceur (TV-RD-011) et le lecteur partiel (TV-RD-012, 023). **Risques** : la complexité ; l'interaction avec le cache noyau ; un gain qui disparaît si C1 réduit déjà le nombre de requêtes. Il faut donc mesurer C3 après C1.

### C4 — LRC intra-fichier, entrelacement anti-rafale et superbloc auto-identifiant

**Principe.** La parité est organisée sur deux niveaux, pour le même budget d'environ 5 % :

- une parité locale XOR ou RS(g+1) par groupe de 16 à 64 chunks ou par extent, qui répare une corruption isolée en lisant le seul groupe ;
- une parité RS-FFT globale contre les rafales.

Les shards d'un stripe sont entrelacés à distance : le shard i du stripe s est placé à l'offset i·S + s. La parité est répartie dans le fichier plutôt que regroupée en queue, et chaque segment de parité ou d'index porte ses propres marqueurs d'identité (magic, version, UUID, index de stripe, CRC32C), sur le modèle des paquets PAR3. **Preuves** : la LRC Azure reconstruit un fragment à partir de 3 fragments au lieu de 6 ([Microsoft Research](https://www.microsoft.com/research/publication/erasure-coding-in-windows-azure-storage/)). Pour le placement des shards, **20 à 60 % des erreurs de secteur latentes ont une voisine à moins de 10 secteurs** ([Schroeder et al., FAST'10](https://static.usenix.org/events/fast10/tech/full_papers/schroeder.pdf)). Enfin, CORDS montre que la redondance n'implique pas la tolérance aux fautes si on ne teste pas par injection ([FAST'17](https://www.usenix.org/conference/fast17/technical-sessions/presentation/ganesan)). **Nouveauté** : faible à moyenne. Aucune LRC à l'intérieur d'un fichier d'archive n'a été trouvée au-delà des matrices multiples de PAR3, mais la transposition reste incrémentale. Clay, MSR et piggybacking optimisent un trafic réseau qui n'existe pas dans un fichier unique : **Learn, ne pas Build**.

**Hypothèses** :

- H-Repair-D : au moins 40 % d'octets lus en moins pour un défaut unique, avec au plus 1 point de redondance supplémentaire ;
- H-Repair-C : un taux d'échec au moins 2× plus bas sous rafales de 64 Kio à 8 Mio ;
- H-Repair-B : au moins 99,99 % de récupération sur 1 à 2 corruptions de métadonnées, pour un surcoût inférieur à 0,1 %.

**Protocole** : harnais d'injection de type errfs (TV-RD-016), cartes de récupérabilité, fuzzing (TV-RD-026). **Risque** : on cède de la capacité globale contre de la localité, un échange qui ne paie que si les défauts isolés dominent. Il manque d'ailleurs des données sur les tailles de rafale des supports flash grand public.

### C5 — Recompression DEFLATE avec points de reprise pour la lecture aléatoire

**Principe.** Un adaptateur `preflate-rs` stocke le texte clair et un blob de corrections, et y ajoute tous les N Mio un point de reprise de l'état DEFLATE (fenêtre de 32 Kio et position dans le flux). Une lecture par plage dans un gros flux reconstruit peut ainsi repartir du point de reprise le plus proche au lieu du début. Le hash porte toujours sur les octets d'origine. **Preuves** : precomp ramène silesia.zip de 67,6 Mo à 47,1 Mo, soit 69,7 %, là où LZMA2 plafonne à 99,7 % ([precomp-cpp](https://github.com/schnaader/precomp-cpp)). Le surcoût des corrections de `preflate-rs` est d'environ 0,01 % pour la plupart des niveaux zlib et de 2,70 % au pire ([microsoft/preflate-rs](https://github.com/microsoft/preflate-rs)). Pour le JPEG, l'ordre de grandeur sans perte est de 20 à 23 % ([Lepton, NSDI'17](https://arxiv.org/abs/1704.06192)). **Antériorité à vérifier** : les index d'accès aléatoire pour gzip, qui mémorisent déjà des fenêtres de 32 Kio. La nouveauté tiendrait à leur couplage avec une reconstruction bit-exacte vérifiée, ce qui doit être établi avant toute revendication. **Hypothèse** H-Compress-B : au moins 5 % net sur ZIP/PNG/PDF/DOCX et 100 % de reconstructions bit-exactes ; une seule reconstruction fausse vaut no-go (TV-RD-021, ABI `SemanticAdapter` TV-RD-020). **Risques** : le débit de reconstruction de `preflate-rs` n'est pas publié, alors qu'il est critique pour la lecture montée ; le format des corrections est versionné, il faut donc garder un décodeur par version.

## Gains rapides sans nouveauté : réglages d'experts

Ces mesures ne relèvent pas de la recherche, mais elles s'attaquent aux deux échecs mesurés : le montage à 0,26× (ADR-0004) et le ratio HTTP non interprétable (ADR-0008). Elles doivent précéder toute évaluation des candidats, sinon les gains algorithmiques seront masqués par le protocole.

**Côté FUSE**, l'archive est immuable, donc `entry_timeout` et `attr_timeout` peuvent être très longs, `FOPEN_KEEP_CACHE` activé, le serveur multi-thread. `max_pages` passe à 256, soit des messages de 1 Mio contre 128 Kio par défaut. La fenêtre de readahead plafonne pourtant les lectures bufferisées : un `read()` de 1 Mio devient quatre `FUSE_READ` de 256 Kio. Il faut donc la relever, et suivre le patch 2026 qui laisse le serveur fixer `max_readahead` ([mergerfs fuse_msg_size](https://trapexit.github.io/mergerfs/config/fuse_msg_size), [patchew](https://patchew.org/linux/20260602204430.18427-1-jim.harris@nvidia.com/)). FUSE over io_uring (Linux 6.14 et plus) a multiplié par 2,57 les créations par seconde à un thread ([LWN 976031](https://lwn.net/Articles/976031/)). Le passthrough (Linux 6.9) approche ~95 % du natif dès que les chunks décodés sont matérialisés dans un fichier cache ([mergerfs passthrough](https://trapexit.github.io/mergerfs/config/passthrough)). À moyen terme, une fonction de hachage parfaite minimale (MPHF) construite au scellement donne des lookups en moins d'une E/S, avec jusqu'à +86 % par rapport à fuse-loopback ([CoFS, FAST'26](https://www.usenix.org/conference/fast26/presentation/wang-li)). C'est un Adapt direct pour une arborescence figée (H-FS-A, TV-RD-022). **Côté Windows**, `FileInfoTimeout=-1` active le Cache Manager NT et la lecture anticipée de WinFsp ([WinFsp Performance Testing](https://winfsp.dev/doc/WinFsp-Performance-Testing/)).

**Côté HTTP**, la pratique documentée est de fusionner les chunks contigus manquants en plages de **8 à 16 Mo**, en tolérant de courts trous, et d'ouvrir environ une connexion par 85–90 Mo/s visés, soit ~15 requêtes concurrentes pour saturer 10 Gb/s ([AWS, byte-range fetches](https://docs.aws.amazon.com/whitepapers/latest/s3-optimizing-performance-best-practices/use-byte-range-fetches.html), [AWS, parallélisation](https://docs.aws.amazon.com/whitepapers/latest/s3-optimizing-performance-best-practices/horizontal-scaling-and-request-parallelization-for-high-throughput.html)). La vérification se fait chunk par chunk au fil du flux, avec vol unique entre FUSE et prefetch, ETag fort et `If-Range` (TV-RD-009, 010).

**Côté format**, quatre réglages relèvent de l'adoption pure :

- un estimateur d'incompressibilité de type btrfs (entropie d'octets, comptage de paires, échantillonnage à positions fixes pour rester déterministe), qui évite zstd-15 sur les médias ([btrfs, Compression](https://btrfs.readthedocs.io/en/stable/Compression.html), TV-RD-019) ;
- zstd 1.5.7, qui gagne déjà ~6,3 % au niveau 15 en mode `--patch-from` ([zstd releases](https://github.com/facebook/zstd/releases?page=1)) ;
- `reed-solomon-simd` comme moteur RS ;
- la réplication du trailer en tête et en queue, comme les ditto blocks de ZFS ([Oracle docs](https://docs.oracle.com/en/operating-systems/solaris/oracle-solaris/11.4/manage-zfs/copies-property.html)).

Pour le chunker, si un gain de débit devenait nécessaire, la version SIMD de Gear suffit. SeqCDC et VectorCDC passent par le harnais TV-RD-005 et ne sont gardés que s'ils dépassent 2× à économie égale (H-CDC-B).

## Hors périmètre : la compression neuronale exige un ADR

La compression apprise bat les records de ratio, mais elle est incompatible avec une lecture aléatoire montée. Nacrith annonce **0,9389 bit par octet** sur enwik8, contre ~1,11 pour ts_zip et ~1,19 pour NNCP. Ces chiffres sont ceux de l'auteur ([arXiv 2602.19626](https://arxiv.org/abs/2602.19626)). En contrepartie, NNCP v3.2 et cmix v20 demandent **2,8 et 7,2 jours pour décoder 1 Go** ([L3TC, AAAI](https://ojs.aaai.org/index.php/AAAI/article/download/33446/35601)), et le meilleur débit relevé reste d'environ 181 Ko/s sur un A100 ([VLDB 2026 ADMS](https://www.vldb.org/2026/Workshops/VLDB-Workshops-2026/ADMS/ADMS26_3.pdf)). Plus grave pour le contrat de tholosvault, le décodage doit reproduire exactement les probabilités de l'encodeur. LLMZip néglige ce déterminisme matériel ([arXiv 2611.05871](https://arxiv.org/pdf/2611.05871)), et des flottants GPU non déterministes produiraient des corruptions silencieuses. Conformément à la règle du projet, toute piste de ce type (codec froid optionnel, CPU, arithmétique entière ou quantifiée déterministe) passe par un ADR dans `docs/adr/`, comme le décodage GPU et l'écriture en place. OpenZL reste dans le périmètre comme codec de catégorie optionnel. Il apporte ×2,06 contre ×1,31 pour zstd -3 sur un fichier structuré, mais retombe sur zstd pour le texte ([Meta, 2025](https://engineering.fb.com/2025/10/06/developer-tools/openzl-open-source-format-aware-compression-framework/)) : il n'a d'intérêt que si les corpus Trigenys contiennent beaucoup de données tabulaires. Les codes fontaine (RaptorQ, Wirehair) sont écartés de la parité dans le fichier : non MDS, ils gardent une probabilité d'échec non nulle ([docs.rs raptorq](https://docs.rs/crate/raptorq/latest)).

## Conclusion

L'innovation publiable de tholosvault ne se trouve dans aucune brique prise isolément, mais dans une propriété que les systèmes voisins n'ont pas eu besoin de garantir : **une disposition physique optimisée globalement qui reste déterministe et localement stable**, sous vérification par chunk et parité alignée. Les images de conteneurs, les FS compressés et la déduplication de sauvegarde ont chacun résolu une partie du problème en renonçant à l'une de ces contraintes. Une archive immuable, scellée une fois, peut toutes les tenir. C1 en est la démonstration la plus directe. C2 et C4 en sont les corollaires côté réparation : le `frame_id` d'extent et la parité alignée sont des sous-produits naturels de C1, ce qui justifie de les séquencer après lui plutôt qu'en parallèle.

Ce choix se paie en rigueur expérimentale. Les chiffres les plus séduisants (−42,9 %, ratio ×153) viennent de cadres différents, voire auto-déclarés, et rien ne garantit qu'ils survivent à des chunks de 64–256 Kio déjà compressés individuellement. L'ordre de marche est donc imposé par les preuves. D'abord les gains rapides FUSE/HTTP et le banc H9 v2, pour que les mesures soient interprétables. Ensuite C1 contre le packer glouton V1, avec un seuil de no-go à 4 % qui transforme un échec en résultat négatif publiable. Enfin la revue d'antériorité TV-RD-028 avant toute revendication, en priorité sur les packfiles restic/kopia et sur la lecture codée en stockage distribué.
