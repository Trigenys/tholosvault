# CDC, déduplication et agencement physique (packing) : état de l'art 2020–2026 et lacunes exploitables pour tholosvault

Périmètre : algorithmes de découpage CDC récents, découplage identité logique / conteneur physique (restore, rewriting), compression delta post-dédup, dictionnaires partagés, chargement paresseux (images de conteneurs), et pistes non exploitées pour une archive montable, vérifiable par chunk et déterministe.
Méthode : 16 appels de recherche/lecture (abstracts arXiv/USENIX, une lecture HTML complète de Gregoriadis et al. 2024, une lecture de SLIDE 2026). Les chiffres non relus dans le texte intégral sont signalés. Les travaux antérieurs à 2020 sont marqués **[fondateur]**.

## Q1 — Que rapportent les algorithmes CDC récents (SeqCDC, VectorCDC, RAM/AE/MAXP, Gear/FastCDC, DedupBench, 2024–2026) : débit, dédup, variance, entrées pathologiques ?

### Takeaway
Le débit du découpage n'est plus un goulot : les CDC « hashless » vectorisés (VRAM/VAE/VMAXP, SeqCDC vectorisé) atteignent ~10 GB/s et plus, à dédup équivalente. Les études indépendantes (Gregoriadis et al., 2024 puis ICDE 2027) montrent en revanche que les gains annoncés se dégradent sur données à basse entropie (RAM pathologique), qu'un paramétrage AE répandu est faux, et recommandent Gear+normalisation (FastCDC) ou AE. Le choix du chunker est donc un problème réglé « à 10 % près » ; la marge d'innovation est ailleurs (agencement, compression inter-chunks).

### Cited Findings
- **SeqCDC** (Udayashankar, Baba, Al-Kiswany — Univ. Waterloo, ACM Middleware 2024) : CDC sans hash, fondé sur la détection de séquences monotones d'octets et un saut de données guidé par le contenu ; 1,5× à 3,1× de débit par rapport à l'état de l'art à économies d'espace similaires ; débit croissant avec la taille cible de chunk (favorable aux gros chunks de production) — [SeqCDC Middleware'24](https://cs.uwaterloo.ca/~alkiswan/papers/SeqCDC_Middleware24.pdf), [slides](https://cs.uwaterloo.ca/~alkiswan/papers/SeqCDC_Middleware24_Slides.pdf)
- **SeqCDC vectorisé** (mêmes auteurs, arXiv 2505.21194, 2025 ; version TPDS 2026) : ~10× vs algorithmes non accélérés, 1,25–1,35× vs CDC vectorisés ; version non accélérée ~9,9–10 GB/s à 16 KB de taille moyenne, soit 2,8× FastCDC et 5,2× AE (chiffres des auteurs, sur leurs jeux de données) — [arXiv 2505.21194](https://arxiv.org/html/2505.21194v1), [TPDS 2026](https://cs.uwaterloo.ca/~alkiswan/papers/Vectorized_SeqCDC_TPDS_2026.pdf). Implémentation Rust communautaire : [crate seq_chunking](https://docs.rs/crate/seq_chunking/0.1.0/source/README.md)
- **VectorCDC** (Udayashankar, Baba, Al-Kiswany, USENIX FAST 2025, pp. 513–522) : accélère les CDC hashless (RAM, AE, MAXP → VRAM, VAE, VMAXP) avec SSE/AVX/AVX-512, NEON, VSX, via recherche arborescente et « packed scanning » sans scatter/gather ; 21–46× vs techniques de vectorisation existantes sans perte de dédup (FAST) ; version étendue ACM TOS (arXiv 2508.05797 v2, janv. 2026) : 8,35–26,2× vs CDC vectorisés existants et 15,3–207,2× vs non accélérés — [USENIX FAST'25](https://www.usenix.org/conference/fast25/presentation/udayashankar), [arXiv 2508.05797](https://arxiv.org/abs/2508.05797v2), [TOS 2026 PDF](https://cs.uwaterloo.ca/~alkiswan/papers/VectorCDC_TOS_2026.pdf). Note : les chiffres diffèrent entre versions (base de comparaison différente).
- **DedupBench** (Liu, Baba, Udayashankar, Al-Kiswany, IEEE CCECE 2023) : banc d'essai ouvert comparant ratio de dédup et débit (FSC, AE, Rabin, Gear…) — [DedupBench CCECE'23](https://cs.uwaterloo.ca/~alkiswan/papers/DedupBench_CCECE23.pdf)
- **Gregoriadis, Balduf, Scheuermann, Pouwelse, « A Thorough Investigation of CDC Algorithms » (arXiv 2409.06066, 2024, soumis à IEEE TCC)** — 5 jeux ~10 GiB (RAND, LNX 98,6 % d'entropie gzip, PDF 87,5 %, WEB 72,8 %, CODE 22,1 %) — [arXiv HTML v3](https://arxiv.org/html/2409.06066v3) :
  - Débit médian, cible 2 KiB sur RAND (MiB/s) : FSC 2 529 ; Gear64 SIMD 941 ; RAM 887 ; AE 734 ; BFBC 620 ; Gear 599 ; Gear64 scalaire 470 ; Buzhash 338 ; PCI 308 ; MII 256 ; Rabin 202. Gear SIMD ≈ 2× Gear scalaire (1 024 vs 474 MiB/s à 8 KiB). RAM ≈ 21 % plus rapide qu'AE (les auteurs de RAM annonçaient ~25 %).
  - Dédup : entre Rabin/Buzhash/Gear (fenêtre glissante) écarts < 0,01 ; Gear avec normalisation NC-2 bat Gear simple d'environ 2 points à 8 KiB sur CODE ; la dédup baisse quand la taille cible augmente, surtout sur CODE.
  - Variance : croît quand l'entropie baisse pour presque tous les algorithmes ; la normalisation (NC, cœur de FastCDC) réduit la variance de Gear avec perte de dédup marginale, même à NC-3. MII dépasse sa cible de 13–15 %.
  - Limites inédites : formule AE (h = μ/(e−1)) utilisée par Destor et DedupBench → chunks 13 % (512 B) à 39 % (8 KiB) plus petits que voulu (correction h ≈ μ − 256 pour μ ≥ 2 KiB) ; AE semble mal passer à l'échelle aux grandes tailles cibles ; **RAM pathologique sur basse entropie** (LNX, PDF, et sur CODE chunks énormes sans doublons trouvés) ; BFBC n'atteint pas sa taille cible sur données aléatoires (chunks jusqu'à ~300 KB) et ses résultats originaux ne se reproduisent pas.
  - Recommandation : Gear+NC (FastCDC) et AE ; utiliser Gear SIMD quand disponible ; éviter RAM sur texte/code.
- **Suite ICDE 2027** (mêmes auteurs, arXiv 2610.13704, oct. 2026) : 8 algorithmes, 4 charges, 4 métriques ; confirme l'erreur de paramétrage AE (chunks 13–39 % trop petits, dédup gonflée), AE = algorithme le plus équilibré ; la similarité RAM≈AE ne tient pas sur basse entropie ; MII et PCI sans avantage notable pour le stockage ; code et jeux publiés — [arXiv 2610.13704](https://arxiv.org/abs/2610.13704). Selon un résumé de recherche, RAM y a le meilleur débit et AE/SeqCDC « performent bien » — [arXiv PDF](https://arxiv.org/pdf/2610.13704) (non relu en détail).
- **Basse entropie** : l'équipe de Waterloo a un article dédié (IEEE CLOUD 2024, « LowEntropy ») traitant AE et RAM vs CDC à hash — [LowEntropy CLOUD24](https://cs.uwaterloo.ca/~alkiswan/papers/LowEntropy_CLOUD24.pdf) (PDF non lisible par l'outil : contenu et chiffres non vérifiés).
- **Chonkers** (Benjamin Berger, arXiv 2509.11121, sept. 2025) : CDC avec garanties **prouvées strictes** sur la taille des chunks et la localité des modifications (propagation bornée d'une édition), structure en couches combinable avec d'autres chunkers, et un type « Yarn » (chaîne dédupliquée en arbre de fusion) ; meilleur en pratique que ses bornes, chiffres non donnés dans l'abstract — [arXiv 2509.11121](https://arxiv.org/abs/2509.11121)

### Inferences
- Pour tholosvault (64–256 KiB), le chunker n'est pas le goulot : même Gear scalaire (~0,5–1 GB/s/cœur) suffit face à zstd + BLAKE3 ; un passage à un CDC hashless vectorisé est une optimisation, pas une innovation défendable.
- Les gros chunks réduisent la dédup (constat Gregoriadis sur CODE) : c'est l'argument pour un **découpage à deux niveaux** (petits chunks logiques pour l'identité/dédup, gros blocs physiques pour la compression et le transport) plutôt qu'un compromis unique 64–256 KiB.
- Les garanties de Chonkers (taille stricte + localité bornée) sont intéressantes pour le **déterminisme et la parité RS** (tailles bornées → stripes RS prévisibles) ; aucune adoption en archive montable trouvée.
- Les entrées pathologiques (zéros, données répétitives) restent un risque connu pour les CDC à extrema (RAM, AE) ; FastCDC avec taille max et normalisation est le choix robuste, à compléter par une détection explicite des plages nulles (sparse/zero-run) côté format.

### Gaps
- Chiffres détaillés de l'étude ICDE 2027 (tableaux par algorithme) et de l'article LowEntropy CLOUD 2024 non lus (PDF non extractible).
- Pas de mesure trouvée de ces algorithmes aux tailles 64–256 KiB (la plupart des évaluations visent 512 B–16 KiB).
- QuickCDC, RapidCDC (SoCC 2019, **[fondateur]**) et FastCDC v2020 (TPDS 2020, rolling « 2 octets par itération ») non revérifiés dans cette passe ; à citer depuis leurs sources primaires si utilisés.

## Q2 — Découplage identité logique / conteneurs physiques : packing, rewriting, restore, super-chunks, delta post-dédup, dictionnaires partagés

### Takeaway
La littérature « restore performance » (Capping, HAR, FGDefrag, sliding look-back, MFDedup) montre qu'un agencement physique conscient de la localité multiplie la vitesse de restauration par 2,6–17× pour un coût de dédup de l'ordre de 0,5–2 % de données réécrites. La compression delta post-dédup (Finesse, Odess, Palantir, LoopDelta) récupère de l'espace entre chunks similaires mais crée des chaînes de références hostiles à l'accès aléatoire. Les dictionnaires zstd partagés sont la voie industrielle (Cassandra 6.0, ScyllaDB) pour garder l'indépendance des trames tout en exploitant la redondance inter-chunks ; aucune publication ne les combine avec la vérification Merkle par chunk.

### Cited Findings
- **Capping + Forward Assembly Area** (Lillibridge, Eshghi, Bhagwat, FAST 2013) **[fondateur]** : la lenteur de restauration vient de la fragmentation ; le capping borne le nombre de conteneurs référencés par segment au prix d'un peu de dédup — [USENIX FAST'13](https://www.usenix.org/conference/fast13/improving-restore-speed-backup-systems-use-inline-chunk-based-deduplication)
- **HAR** (Fu et al., USENIX ATC 2014) **[fondateur]** : réécriture guidée par l'historique des sauvegardes ; restauration 2,6–17× plus rapide pour 0,45–1,99 % de données réécrites ; algorithme Container-Marker réduisant ~90× les métadonnées de GC — [USENIX ATC'14](https://www.usenix.org/conference/atc14/technical-sessions/presentation/fu_min), [PDF](https://csyhua.github.io/csyhua/hua-atc14-har.pdf)
- **FGDefrag** (Jiang et al., MSST 2017 / IEEE TPDS 2018) **[fondateur]** : défragmentation fine ; restauration +14 à +329 % en réécrivant 25–87 % de données en moins — [TPDS 2018](https://ranger.uta.edu/~jiang/publication/Journals/2018/2018-TPDS-Improving%20Restore%20Performance%20in%20Deduplication-based%20Backup%20Systems%20via%20a%20Fine-Grained%20Defragmentation%20Approach.pdf)
- **Sliding look-back window** (Cao et al., FAST 2019) **[fondateur]** : réécriture à fenêtre glissante, meilleur compromis que le capping quand la perte de dédup tolérée est faible — [USENIX FAST'19](https://www.usenix.org/conference/fast19/presentation/cao)
- **MFDedup** (Zou et al., FAST 2021 ; extension ACM TOS « From Hyper-dimensional Structures to Linear Structures ») : pas de réécriture mais une **classification des chunks par plage de versions** (NDF + AVAR, réorganisation hors ligne itérative) → agencement séquentiel quasi sans E/S aléatoires ; restauration 2,63–11,64× plus rapide que l'état de l'art sur 4 jeux — [USENIX FAST'21](https://www.usenix.org/conference/fast21/presentation/zou), [PDF](https://www.usenix.org/system/files/fast21-zou.pdf), [ACM TOS](https://dl.acm.org/doi/10.1145/3507921)
- **Data Domain SISL** (Zhu, Li, Patterson, FAST 2008) **[fondateur]** : agencement de segments informé par le flux pour la localité des empreintes et des données — [FAST'08](https://www.usenix.org/legacy/event/fast08/tech/full_papers/zhu/zhu_html/index.html)
- **MeGA** (dédup fine avec delta) : « Always-Forward-Reference » et agencement favorable au delta pour la restauration (venue/année non confirmées) — [ResearchGate](https://www.researchgate.net/publication/361910229_Building_a_High-performance_Fine-grained_Deduplication_Framework_for_Backup_Storage_with_High_Deduplication_Ratio)
- Réécriture hybride récente : ICCD 2025 (« Hybrid Rewrite », groupe Jiang, UTA) — [PDF](https://ranger.uta.edu/~jiang/publication/Conferences/2025/ICCD25(Hybrid%20Rewrite).pdf) (non lu).
- **Finesse** (Zhang et al., FAST 2019) **[fondateur]** : super-features à partir de sous-chunks fixes, détection de ressemblance 3,2–3,5× plus rapide que N-Transform — [USENIX FAST'19](https://www.usenix.org/conference/fast19/presentation/zhang)
- **Odess** (ACM TOS 2023) : détection de ressemblance légère, ~31,4× plus rapide que N-Transform et 7,9× qu'une autre base, à précision et ratio élevés — [Crossref 10.1145/3584663](https://api.crossref.org/works/10.1145%2F3584663)
- **Palantir** (2024, « Hierarchical Similarity Detection for Post-Deduplication Delta Compression ») : seulement repéré en référence, chiffres non confirmés — [Crossref 10.1145/3655038.3665940](https://api.crossref.org/works/10.1145%2F3655038.3665940)
- **LoopDelta** (ACM TOS 2025, Zhang et al.) : delta intégré à la dédup inline — [PDF](https://ranger.uta.edu/~jiang/publication/Journals/2025/ACM-ToS(LoopDelta).pdf) (non lu) ; **IBNR-RD** (IEEE TCC 2025) : ressemblance fondée sur les relations entre sous-blocs pour dédup globale multi-nœuds — [IEEE 10787217](https://ieeexplore.ieee.org/document/10787217)
- **Dictionnaires zstd partagés** : le format zstd ne prévoit pas l'accès aléatoire, la seekabilité vient de trames indépendantes — [spec zstd](https://github.com/meta/zstd/blob/dev/doc/zstd_compression_format.md) ; un dictionnaire améliore la compression des petits objets mais doit être présent à la décompression — [docs.rs zstd::dict](https://docs.rs/zstd/latest/zstd/dict/index.html) ; usage industriel : [ScyllaDB SSTables](https://docs.scylladb.com/manual/stable/operating-scylla/procedures/config-change/sstable-dictionary-compression.html), [Cassandra 6.0](https://axonops.com/blog/apache-cassandra-6-0-zstd-dictionary-compression/) ; exemple anecdotique : dictionnaire ~112 KB doublant le ratio sur chunks de ~730 octets (2,3× → 3,9×) — [issue GitHub](https://github.com/cq27-dev/rag-rat/issues/77) ; ralentissement de la décompression signalé avec dictionnaire sur documents courts — [zstd #4175](https://github.com/facebook/zstd/issues/4175)

### Inferences
- MFDedup est l'idée la plus transposable : dans une archive immuable, l'agencement peut être calculé **hors ligne une fois** au « seal » ; on peut donc appliquer une réorganisation globale optimale (impossible en dédup inline) sans perte de dédup.
- Les gains de dictionnaire décroissent avec la taille du chunk : à 64–256 KiB, le gain attendu d'un dictionnaire zstd est faible (ordre de quelques %, à mesurer) ; le gain réel se situe plutôt dans des **trames plus grosses que l'unité de dédup** ou dans un **delta contre une référence proche**.
- Le delta post-dédup (Finesse/Odess) introduit des dépendances de décodage ; pour rester en accès aléatoire, il faut borner la profondeur de chaîne à 1 (base toujours « non delta », approche type « Always-Forward-Reference » de MeGA), ce qui rend la vérification Merkle par chunk inchangée (on vérifie le chunk reconstruit).
- Aucune source n'articule rewriting/réorganisation avec arbre Merkle et parité RS : c'est une lacune exploitable (cf. Q4).

### Gaps
- Chiffres de Palantir, LoopDelta, ICCD'25 et MeGA non vérifiés.
- Aucune publication 2023–2026 trouvée à FAST/ATC sur l'agencement physique pour la restauration (la recherche n'a remonté que des travaux ≤ 2021) ; le sujet semble avoir glissé vers le delta et les images de conteneurs.
- Pas de mesure publiée du gain de dictionnaire zstd sur des chunks CDC de 64–256 KiB.

## Q3 — Chunking/packing pour accès aléatoire et chargement paresseux (Slacker, DADI, Nydus, eStargz, SOCI) ; agencements appris des traces

### Takeaway
Dans les images de conteneurs, la dédup fine nuit au démarrage à froid parce qu'elle disperse les chunks d'une image et multiplie les lookups ; SLIDE (arXiv, déc. 2026) montre qu'on récupère 39–67 % de dédup sans pénaliser la latence en ne réutilisant que des **séquences contiguës ≥ 128 KB**, en regroupant les segments similaires et en isolant les chunks « chauds » dans un blob privé contigu. SOCI démontre qu'un index séparé avec requêtes HTTP Range suffit au lazy-loading en production.

### Cited Findings
- **Slacker** (Harter et al., FAST 2016) **[fondateur]** : seules ~6,4 % des données d'une image sont lues à l'exécution ; démarrage ~5× plus rapide par chargement paresseux (cité via) — [arXiv 2607.05596](https://arxiv.org/pdf/2607.05596)
- **SOCI** (arXiv 2607.06868, 2026) : index seekable stocké à part, image inchangée, requêtes Range ; pull à froid d'une image Python 1,3 GB de ~20 s à ~2,8 s ; en production sur EKS et ECS Fargate depuis 2023 — [arXiv 2607.06868](https://arxiv.org/html/2607.06868v1) ; extraction parallèle bornée en mémoire dans le snapshotter SOCI — [arXiv 2607.05596](https://arxiv.org/pdf/2607.05596)
- **« The Lazy Pod That Lies »** (arXiv 2608.19412, 2026) : SOCI et Nydus passent tous deux par un démon FUSE au niveau nœud et un cache disque partagé ; analyse des coûts différés et des modes de défaillance du lazy-pull — [arXiv 2608.19412](https://arxiv.org/pdf/2608.19412)
- **SLIDE** (arXiv 2612.05677, 2026) — [arXiv 2612.05677](https://arxiv.org/html/2612.05677) :
  - Problème : CAS local de Nydus → lookups d'index sur le chemin de chargement, latence de démarrage jusqu'à 4,21× celle de Nydus à 4 KB ; ChunkDict (dédup au build) disperse les chunks entre blobs → amplification de lecture distante, +15,5 à +39,7 % de latence.
  - Conception : segments de 64 MB de chunks physiquement contigus, regroupés par similarité (Jaccard pondéré + DBSCAN), dédup seulement intra-cluster ; réutilisation uniquement des **runs dupliqués contigus ≥ 128 KB** ; bitmaps de référence pour arrêter le préchargement aux chunks non référencés ; métadonnées paginées par 64 KB à la demande ; **blob privé contigu des chunks chauds** par image ; dédup locale asynchrone via reflink XFS.
  - Résultats : −39,0 à −66,9 % de volume (proche du maximum théorique), densité de déploiement 1,64–3,02× ; latence de démarrage −7,2 à −42,8 % vs Nydus ; métadonnées −34,6 à −60,1 %.
- Données fournisseur (moins rigoureuses) : SOCI réduit le démarrage d'une image TensorRT de 30 GB de 1 430 s à 638 s sur disques lents — [Tensorfuse](https://tensorfuse.io/docs/blogs/snapshotter_graphs)

### Inferences
- Les leçons SLIDE s'appliquent directement à un montage HTTP Range de tholosvault : (1) préférer la contiguïté (runs) à la dédup maximale à petit grain ; (2) métadonnées paginées à la demande ; (3) un « hot set » contigu en tête d'archive pour le montage à froid.
- Un agencement « appris des traces » (ordre d'accès au démarrage, à la Nydus prefetch list) est pratique courante en images de conteneurs, mais aucune publication trouvée ne l'applique à une archive **déterministe** : l'ordre d'accès doit alors devenir une entrée explicite et versionnée du build (manifeste de trace), sinon le déterminisme est perdu.

### Gaps
- Pas de comparatif académique tête-à-tête eStargz / Nydus / SOCI / DADI sur mêmes charges (DADI, ATC 2020, non revérifié dans cette passe).
- Auteurs de SLIDE et SOCI non relevés (seulement identifiants arXiv).
- Aucun travail trouvé sur l'apprentissage d'agencement à partir de traces d'accès pour archives (hors images de conteneurs).

## Q4 — Idées non exploitées pour une archive en accès aléatoire, vérifiable par chunk, déterministe

### Takeaway
L'espace inexploité est l'**agencement physique calculé au scellement** : l'archive étant immuable, on peut faire hors ligne ce que la dédup inline ne peut pas (réorganisation globale à la MFDedup, regroupement par similarité à la SLIDE, delta à profondeur 1, trames de compression plus grosses que l'unité d'identité), tout en gardant l'identité logique BLAKE3 par chunk et un ordre canonique déterministe. Aucune publication trouvée ne combine CDC + réorganisation + delta borné + Merkle + parité RS + Range HTTP.

### Cited Findings
- La réutilisation restreinte aux runs contigus ≥ 128 KB et les blobs chauds contigus préservent la latence de chargement paresseux tout en gardant l'essentiel de la dédup — [SLIDE, arXiv 2612.05677](https://arxiv.org/html/2612.05677)
- Une réorganisation hors ligne par classe de versions élimine presque les E/S aléatoires en restauration (2,63–11,64×) — [MFDedup, FAST'21](https://www.usenix.org/conference/fast21/presentation/zou)
- La dédup se dégrade quand la taille cible croît et Gear+NC limite la variance — [Gregoriadis et al. 2024](https://arxiv.org/html/2409.06066v3)
- CDC à bornes de taille et de localité prouvées — [Chonkers, arXiv 2509.11121](https://arxiv.org/abs/2509.11121)
- Trames zstd indépendantes + dictionnaire partagé = redondance inter-chunks sans perdre la seekabilité (pratique industrielle) — [ScyllaDB](https://docs.scylladb.com/manual/stable/operating-scylla/procedures/config-change/sstable-dictionary-compression.html), [Cassandra 6.0](https://axonops.com/blog/apache-cassandra-6-0-zstd-dictionary-compression/)

### Inferences (pistes candidates, non validées expérimentalement)
1. **Identité fine, trame physique grosse** : chunks logiques CDC petits (ex. 8–16 KiB, meilleure dédup selon Gregoriadis) identifiés par BLAKE3 (feuilles Merkle), regroupés en « trames » physiques de 256 KiB–1 MiB compressées ensemble par zstd ; la lecture par plage récupère une trame, décompresse, vérifie chaque chunk par son hash. Compromis : amplification de lecture bornée par la taille de trame vs ratio et dédup meilleurs. Déterminisme : composition des trames fixée par un algorithme canonique (tri stable).
2. **Packing par similarité au scellement** : regrouper dans une même trame les chunks similaires (super-features Finesse/Odess) pour que zstd exploite la redondance intra-trame — gain de type « delta » sans chaîne de dépendance entre trames (profondeur 1 implicite).
3. **Dictionnaires par cluster** stockés comme objets adressés par hash dans l'arbre Merkle (vérifiables, partagés, téléchargés une fois en Range) ; utile surtout si les trames restent petites.
4. **Réorganisation hors ligne type MFDedup / SLIDE** : ordre physique = runs contigus d'abord, « hot set » (manifeste d'accès explicite et versionné, donc déterministe) en tête, puis clusters de similarité ; métadonnées paginées.
5. **Stripes RS alignés sur les trames** : avec tailles bornées (FastCDC max-size ou garanties Chonkers), la parité RS peut protéger des groupes de trames de taille prévisible, et une trame corrompue se répare sans toucher au reste.
6. **Traitement explicite des zones nulles/à basse entropie** (runs de zéros représentés comme extents creux) pour neutraliser les pathologies CDC sur basse entropie relevées par Gregoriadis et al.
- Ce qui serait **défendable** comme nouveauté : la combinaison (1)+(2)+(4) sous contrainte de déterminisme et de vérification par chunk ; chaque brique a un antécédent, mais aucune source trouvée ne les combine dans un format montable vérifiable.

### Gaps
- Aucun chiffre public pour estimer le gain de (1)/(2) sur des corpus réalistes à 64–256 KiB : à mesurer (prototype sur corpus type Linux/CODE/VM).
- Pas d'analyse trouvée du coût de vérification BLAKE3 par chunk quand plusieurs chunks partagent une trame compressée (amplification CPU), ni de l'impact sur la parité RS.
- Revue d'antériorité non exhaustive : brevets et formats propriétaires (Data Domain, Borg/restic/kopia « packs », casync, zchunk) non examinés dans cette passe ; restic/kopia regroupent déjà des blobs en packfiles, à comparer précisément avant de revendiquer la nouveauté de (1).
