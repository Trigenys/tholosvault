# Compression adaptative et compatible accès aléatoire : techniques et outils (2019–2026) pour tholosvault

Contexte rappelé : tholosvault = archive montable Rust (FastCDC 64–256 KiB, zstd niveau 15 par chunk, Merkle BLAKE3, parité Reed–Solomon, lecture aléatoire, montage FUSE/WinFsp ; à venir : dictionnaires, regroupement des chunks en extents, recompression bit-exacte du DEFLATE). Notes de recherche, sources inline ; ce qui n'a pas pu être vérifié est en « Gaps ».

## Q1 — Compression structurée / sensible au format (OpenZL, dictionnaires zstd, patch-from, format seekable, LDM, managed compression, dictionnaires brotli/zstd HTTP, LZ4/LZAV)

### Takeaway
Le plus grand levier « prêt à adopter » pour des chunks de 64–256 KiB est le **dictionnaire zstd entraîné** (et sa généralisation : `--patch-from`, dictionnaires par catégorie, ré-entraînement géré façon Meta) ; OpenZL apporte des gains forts (×2,06 contre ×1,31 pour zstd -3 sur un fichier SAO) mais **uniquement sur données structurées**, et retombe sur zstd pour le texte/non structuré. Le format seekable zstd confirme que le modèle « trames indépendantes + table d'index » de tholosvault est l'état de l'art standard.

### Cited Findings
- OpenZL (Meta, annoncé le 6 oct. 2025) : framework de compression sans perte pour données structurées, séquence configurable de transformées réversibles avant codage entropique ; un « trainer » hors ligne produit une config à partir d'une description de format — [Engineering at Meta, 2025](https://engineering.fb.com/2025/10/06/developer-tools/openzl-open-source-format-aware-compression-framework/)
- Chiffres OpenZL (fichier SAO de Silesia, M1, clang-17) : zstd -3 = 5 531 935 o (×1,31, 220 Mo/s comp., 850 Mo/s décomp.) ; xz -9 = 4 414 351 o (×1,64, 3,5 / 45 Mo/s) ; OpenZL = 3 516 649 o (×2,06, 340 / 1 200 Mo/s) — [Engineering at Meta, 2025](https://engineering.fb.com/2025/10/06/developer-tools/openzl-open-source-format-aware-compression-framework/)
- OpenZL n'apporte rien sans structure : sur texte pur (enwik, dickens) il retombe sur zstd avec des performances quasi identiques ; sur CSV le parsing plafonne la compression à ~64 Mo/s — [Engineering at Meta, 2025](https://engineering.fb.com/2025/10/06/developer-tools/openzl-open-source-format-aware-compression-framework/)
- **Décodeur universel** : chaque trame transporte son graphe résolu ; un seul binaire décode toutes les trames, même quand les configs de compression évoluent (rétrocompatibilité des anciennes trames) — [Engineering at Meta, 2025](https://engineering.fb.com/2025/10/06/developer-tools/openzl-open-source-format-aware-compression-framework/)
- Article : « OpenZL: A Graph-Based Model for Compression », Collet, Terrell, Handte, Rozenblit et al. (13 auteurs), arXiv:2510.03203 (v1 3 oct. 2025, v2 30 oct. 2025) ; modèle = DAG de codecs modulaires ; seul chiffre de l'abstract : délais de développement internes « de mois à jours » — [arXiv 2510.03203](https://arxiv.org/abs/2510.03203)
- « Managed Compression » chez Meta a été créé à l'origine pour automatiser la compression par dictionnaire zstd ; chaque cas d'usage est surveillé, échantillonné, ré-entraîné périodiquement, et reçoit une nouvelle config si elle s'avère meilleure — [Engineering at Meta, 2025](https://engineering.fb.com/2025/10/06/developer-tools/openzl-open-source-format-aware-compression-framework/)
- Les dictionnaires « vieillissent » quand les données changent ; RocksDB ré-entraîne et ne livre le nouveau dictionnaire que s'il est nettement meilleur — [RocksDB blog, 2021](https://rocksdb.org/blog/2021/05/31/dictionary-compression.html)
- zstd : plus les données sont petites, plus elles sont difficiles à compresser ; un dictionnaire entraîné améliore « dramatiquement » le ratio sur petites données, à condition d'une corrélation entre échantillons — [zstd docs](https://facebook.github.io/zstd)
- `--patch-from` = en pratique une compression par dictionnaire avec windowSize > srcSize ; zstd 1.5.7 améliore nettement son ratio : niveau 15 de 6 383 341 o (v1.5.6) à 6 003 514 o (v1.5.7), soit ~6,3 % ; niveau 22 de 4 560 051 à 4 225 283 o (~7,9 %) — [zstd releases](https://github.com/facebook/zstd/releases?page=1) ; [zstd(1) man](https://manpages.debian.org/testing/zstd/zstd.1)
- v1.4.9 : « nouveaux algorithmes pour le Long Distance Matcher » (#2483) et `--patch-from` plus fort aux hauts niveaux grâce aux améliorations `--long` — [zstd CHANGELOG (miroir NetBSD)](https://ftp.netbsd.org/pub/NetBSD/NetBSD-current/src/external/bsd/zstd/dist/CHANGELOG) ; [wiki « Zstandard as a patching engine »](https://github.com/facebook/zstd/wiki/Zstandard-as-a-patching-engine)
- Format seekable zstd (v0.1.0, 2017, fondateur) : trames zstd compressées indépendamment + trame « skippable » finale contenant la table d'index (tailles compressée/décompressée, checksum optionnel = 32 bits bas de XXH64), compatible avec un décodeur zstd standard ; aucune taille de trame recommandée — [zstd seekable format spec](https://github.com/facebook/zstd/blob/dev/contrib/seekable_format/zstd_seekable_compression_format.md)
- RFC 9842 « Compression Dictionary Transport » (sept. 2025, P. Meenan / Google, Y. Weiss / Shopify, Standards Track) : en-têtes `Use-As-Dictionary` / `Available-Dictionary` (hash SHA-256 du dictionnaire) ; codages de contenu brotli et zstd avec dictionnaire négocié ; cas d'usage : version précédente comme dictionnaire de la suivante (delta) et contenu commun partagé — [RFC 9842](https://www.rfc-editor.org/rfc/rfc9842.html)
- LZAV 4.0 (Silesia) : 577 Mo/s comp. / 3 080 Mo/s décomp. contre LZ4 1.9.4 à 700 / 4 570 Mo/s, avec ~14,2 % d'économie de stockage revendiquée vs LZ4 — [avaneev/lzav](https://github.com/avaneev/lzav)
- lz4_flex (Rust pur) : ~347 Mio/s comp. / 3 168 Mio/s décomp. sur dickens (Ryzen 7 5900HX, build unsafe, chiffres anciens liés à Rust 1.69) — [lz4_flex README (miroir Android)](https://android.googlesource.com/platform/external/rust/android-crates-io/+show/255511d5/crates/lz4_flex/README.md)

### Inferences
- **Dictionnaire adressé par contenu** : le mécanisme RFC 9842 (dictionnaire identifié par SHA-256) se transpose directement : un dictionnaire zstd stocké comme objet de l'archive, identifié par son hash BLAKE3 et inclus dans le Merkle, référencé par chaque chunk. Ça garde la vérification par chunk (le chunk compressé reste vérifiable seul ; la décompression requiert le dictionnaire, lui-même vérifié une fois et mis en cache).
- **Ré-entraînement « managed » sans casser la lecture** : le principe du décodeur universel d'OpenZL (la trame dit comment la décoder) = mettre l'identifiant de dictionnaire / de codec dans l'en-tête de chunk. Ça permet plusieurs générations de dictionnaires dans une même archive (Retroactive au sens RAIDER).
- `--patch-from` est pertinent pour les **versions successives** d'une archive (snapshots, sauvegardes incrémentales) : chunk non dédupliqué par CDC mais proche d'un chunk antérieur → compresser avec le chunk antérieur comme dictionnaire. Coût : dépendance de lecture vers un autre chunk (un saut de plus), à borner (profondeur de chaîne = 1).
- OpenZL n'a d'intérêt que pour des catégories structurées (colonnes numériques, Parquet, CSV, données scientifiques). Pour une archive généraliste, c'est un codec de catégorie optionnel, pas un remplacement de zstd.
- LZ4/LZAV : utile seulement comme mode « lecture ultra-rapide » (images de jeux, conteneurs) ; à niveau 15, zstd reste le bon défaut ratio/vitesse de décodage.

### Gaps
- Pas trouvé de chiffre public récent et sourcé sur le gain de ratio d'un dictionnaire zstd sur des blocs de **64–256 KiB** (les gains documentés concernent surtout des enregistrements de quelques Ko). Le gain attendu décroît avec la taille du chunk : à mesurer sur les corpus de tholosvault.
- Le billet Meta d'origine sur « Managed Compression » n'a pas été retrouvé (seulement cité par le billet OpenZL).
- Licence d'OpenZL non confirmée dans les pages lues (à vérifier dans le LICENSE de facebook/openzl). Licence de LZAV non confirmée.
- Lizard et la sélection de codec assistée par ML : pas de source 2019–2026 solide trouvée dans le temps imparti.

## Q2 — Recompression bit-exacte (preflate-rs, precomp, JPEG XL, Lepton, packJPG, brunsli)

### Takeaway
La brique Rust à adopter est **preflate-rs** (Microsoft, Apache-2.0) : elle sépare un flux DEFLATE en texte clair + données de reconstruction (« typiquement bien sous 1 % »), ce qui permet de recompresser le texte clair en zstd ; pour le JPEG, l'ordre de grandeur de gain sans perte est **~20–23 %** (Lepton, brunsli, JPEG XL).

### Cited Findings
- preflate-rs : recompression sans perte de DEFLATE ; reconstruit le flux DEFLATE d'origine bit-exact à partir du texte clair + paramètres ; texte clair recompressible en zstd/brotli/LZMA ; licence Apache-2.0 (Microsoft) — [microsoft/preflate-rs](https://github.com/microsoft/preflate-rs)
- Surcoût des corrections : ~0,01 % pour la plupart des niveaux zlib ; ~1 % pour zlib-ng niveaux 4–5 et libdeflate ; jusqu'à 2,70 % pour miniz_oxide niveau 2 ; compresseurs inconnus = round-trip garanti mais surcoût plus élevé — [microsoft/preflate-rs](https://github.com/microsoft/preflate-rs)
- preflate-rs : corrections codées en CABAC (codec partagé avec Lepton), paramètres sérialisés avec `bitcode`, traitement par morceaux (mémoire bornée), octet de version en tête des conteneurs, versions incompatibles rejetées ; crate « container » qui détecte les flux DEFLATE dans ZIP/PNG/JPEG ; « utilisé en production dans des systèmes de stockage cloud » (non nommés) — [microsoft/preflate-rs](https://github.com/microsoft/preflate-rs)
- precomp-cpp (C. Schneider, Apache-2.0, copyright 2006–2021) : zlib/DEFLATE (PDF, PNG, ZIP), bzip2, GIF, JPG (packJPG + brunsli), MP3 (packMP3), utilise preflate v0.3.5 (D. Steinke) ; exemple silesia.zip 67 633 896 o : 7-Zip LZMA2 ultra = 67 405 052 o (99,7 %), precomp = 47 122 779 o (69,7 %) — [schnaader/precomp-cpp](https://github.com/schnaader/precomp-cpp)
- Lepton (Dropbox, NSDI 2017, fondateur) : ~22–23 % d'économie sans perte sur JPEG, bit-exact ; > 203 PiB de JPEG compressés, > 46 PiB économisés (fév. 2017) ; Apache, plus maintenu par Dropbox — [Dropbox tech blog](https://dropbox.tech/infrastructure/lepton-image-compression-saving-22-losslessly-from-images-at-15mbs) ; [Horn et al., NSDI 2017 / arXiv 1704.06192](https://arxiv.org/abs/1704.06192)
- JPEG XL : recompression des JPEG existants ~20 % plus petits avec reconstruction octet pour octet ; capacité réalisée à l'origine en intégrant brunsli — [Alakuijala et al., arXiv 2506.05987 (2025)](https://arxiv.org/abs/2506.05987) ; [jpeg.org/jpegxl](https://jpeg.org/jpegxl)
- brunsli : ~22 % de réduction avec récupération octet pour octet — [brunsli (fork GitHub)](https://github.com/jervisfm/brunsli)

### Inferences
- Gain attendu de la recompression DEFLATE : très dépendant du corpus. Sur un ZIP (silesia.zip) on passe de ~0 % (LZMA2 sur le zip) à ~30 % (precomp) ; DOCX/XLSX/PPTX, PNG, PDF (FlateDecode) et JAR/APK sont les cibles naturelles. Pour un format avec Merkle par chunk, **le chunk stocké est le texte clair + blob de corrections**, et la vérification porte sur le flux reconstruit (hash du fichier d'origine) : il faut hacher les octets d'origine, pas la représentation intermédiaire, pour garder la promesse « bit-exact vérifiable ».
- Tension avec l'accès aléatoire : un flux DEFLATE recompressé doit être reconstruit **séquentiellement** depuis son début. Pour un PNG ou un membre ZIP de quelques Mo, acceptable ; pour un gros flux (PDF de 500 Mo, .gz géant), il faut des points de reprise (checkpoints de l'état DEFLATE) : **piste d'innovation** (cf. Q-synthèse).
- Le CABAC de preflate-rs/Lepton est déterministe par conception mais le format des corrections est versionné : figer la version de preflate-rs dans le format tholosvault (identifiant de codec + version) et garder un décodeur de chaque version.
- JPEG : Lepton n'est plus maintenu ; JPEG XL (libjxl, `jpegli`/transcodage) est la voie maintenue. En Rust, l'intégration passera par FFI ou un crate tiers (non vérifié).

### Gaps
- Aucun chiffre public de preflate-rs sur des corpus DOCX/PDF/PNG (le README donne le surcoût des corrections, pas le gain final).
- Pas de chiffre vérifié sur packJPG seul en 2019–2026.
- Débit de reconstruction de preflate-rs (Mo/s) non trouvé : critique pour la lecture montée.

## Q3 — Systèmes de fichiers compressés en lecture seule (DwarFS, EROFS, SquashFS, composefs)

### Takeaway
DwarFS montre l'effet massif de **segmentation inter-fichiers + tri par similarité** (ratio ×153 contre ×14,6 pour SquashFS sur un corpus Perl très redondant) au prix de gros blocs (16–64 MiB) ; EROFS montre la voie inverse : petites unités alignées, compression à **taille de sortie fixe**, big pclusters, fragments et dédup de données compressées, pour une meilleure lecture aléatoire. Aucun benchmark tiers ne compare les trois dans les mêmes conditions.

### Cited Findings
- DwarFS : analyse de segmentation à travers les blocs (réduit la taille non compressée et peut améliorer le cache) ; option `-B` = référence à des morceaux de fichiers jusqu'à 2 blocs précédents ; tri des fichiers par hash de similarité, ordre par défaut = **nilsimsa** ; blocs de 16 MiB par défaut, 64 MiB en `-l9` (SquashFS : 128 KiB par défaut) ; codecs zstd (défaut), lzma (meilleur ratio, décompression ~10× plus lente), brotli — [mhx/dwarfs README](https://github.com/mhx/dwarfs)
- Benchmark DwarFS (auto-déclaré) sur 47,49 GiB / 1,9 M fichiers Perl : DwarFS lzma 0,310 GiB (ratio 153,2) contre SquashFS 3,245 GiB (14,63) et 7-Zip 1,219 GiB ; temps de compression 2 min 13 s contre 5 min 37 s — [mhx/dwarfs README](https://github.com/mhx/dwarfs)
- Lecture aléatoire (auto-déclaré, fio) : DwarFS ~20 GiB/s contre ~230 MiB/s pour squashfuse (FUSE, pas le pilote noyau : comparaison non équivalente) — [mhx/dwarfs README](https://github.com/mhx/dwarfs)
- « Catégoriseurs » DwarFS : détection/saut des fichiers incompressibles, FLAC pour le PCM audio ; corpus Sonniss : ratio 1,846 contre 1,362 pour 7-Zip — [mhx/dwarfs README](https://github.com/mhx/dwarfs)
- EROFS : big pclusters (Linux 5.13), fichiers à chunks (5.15), déduplication de données compressées où un pcluster sert plusieurs extents de taille variable (6.1), fragments (queues de fichiers fusionnées dans un inode spécial), algorithmes LZ4 / MicroLZMA / DEFLATE / Zstandard **choisis par inode**, compression à **taille de sortie fixe** (entrée variable → blocs compressés fixes, avantage aux LZ77 à fenêtre glissante), métabox (6.17+) — [Documentation noyau EROFS](https://docs.kernel.org/filesystems/erofs.html)
- Benchmark indépendant (sigma-star, 2022, Raspberry Pi 3) : EROFS meilleur en lecture grâce aux lectures alignées, quel que soit le compresseur à blocs de 4 KiB ; mais SquashFS reste raisonnable si l'espace est la priorité — [sigma-star blog, 2022](https://sigma-star.at/blog/2022/07/squashfs-erofs/)
- Feuille de route EROFS : support Zstd, accélérateurs Intel QAT/IAA, code Rust expérimental — [Phoronix](https://Phoronix.com/news/EROFS-Roadmap-Zstd-Intel-IAA)
- Un article de FAST '26 (Huang et al.) cite EROFS, SquashFS, FastCDC, Finesse, la compression delta (Gdelta) et la déduplication pour périphériques embarqués ; contenu non extrait (PDF compressé illisible par l'outil) — [USENIX FAST '26, fast26-huang.pdf](https://www.usenix.org/system/files/fast26-huang.pdf)

### Inferences
- tholosvault (chunks 64–256 KiB compressés indépendamment) se place entre SquashFS (128 KiB) et EROFS ; il ne capte pas la redondance **inter-chunks non identique**, que DwarFS capte via gros blocs + tri par similarité. Les dictionnaires (Q1) et le regroupement de chunks similaires en extents sont les deux manières de récupérer une partie de ce gain sans gros blocs.
- La **compression à taille de sortie fixe** d'EROFS est intéressante pour l'alignement sur la parité RS et sur les blocs disque (pas de padding de queue) ; ça découple la granularité de lecture physique de la granularité CDC.
- Le choix de codec **par inode / par catégorie** (EROFS, catégoriseurs DwarFS) valide une table de codecs par chunk dans tholosvault.
- La dédup de données compressées d'EROFS (un pcluster → plusieurs extents) ressemble à ce que fait déjà la dédup CDC de tholosvault au niveau des chunks.

### Gaps
- composefs : non couvert dans le temps imparti (composefs vise surtout le partage/la vérification fs-verity d'objets adressés par contenu, pas la compression — à vérifier).
- Pas de benchmark tiers DwarFS vs EROFS vs SquashFS, zstd, même charge de lecture aléatoire. Une page « EROFS vs SquashFS 2026 » (lists.proteanos.com) annonçant ~3× d'IOPS 4K n'a pas pu être vérifiée : écartée.
- Licence DwarFS non lue dans la partie récupérée du README (le dépôt contient LICENSE + REUSE.toml ; à vérifier, probablement GPL-3.0 d'après la mémoire : non confirmé ici).

## Q4 — Heuristiques de compressibilité et regroupement de petits fichiers similaires

### Takeaway
L'état de l'art opérationnel reste simple et rapide (btrfs : échantillonnage + motifs répétés + fréquence d'octets + entropie de Shannon) ; le **réordonnancement par similarité** est le levier le plus récent et chiffré : jusqu'à **42,9 %** de stockage en moins avec 91–99 % des IOPS aléatoires conservés (Huang et al., arXiv nov. 2026).

### Cited Findings
- btrfs : tests statistiques rapides avant compression = échantillonnage, détection de longs motifs répétés, fréquence d'octets, entropie de Shannon ; l'heuristique seule ne pose pas le bit NOCOMPRESS (seul l'échec réel du compresseur le fait) ; heuristiques améliorées depuis le noyau 4.15 ; `compress-force` les contourne — [btrfs docs, Compression](https://btrfs.readthedocs.io/en/stable/Compression.html) ; [btrfs(5)](https://man.archlinux.org/man/btrfs.5.en)
- Patch d'origine (T. Titovets, 2017) : seuils ~70 % et ~90 % de l'entropie maximale, plus un comptage de paires pour les échantillons à haute entropie (faux négatifs de l'entropie d'octets) — design initial, le code a évolué — [LKML 2017](https://lore.kernel.org/20170701165602.31189-1-nefelim4ag@gmail.com/)
- « Similarity-Aware Client-Side Reordering for Server-Side Storage Compression in Distributed File Systems », Y. Huang, Z. Chen, Y. Ma, J. Yang, Y. Chen, G. Tan, D. Tao, arXiv:2611.22847 (17 nov. 2026) : réordonnancement des blocs côté client dans des fenêtres bornées, choix entre dispositions candidates par **compression légère sur échantillons**, métadonnées locales à la fenêtre pour restaurer l'ordre logique ; SkyFS + zstd sur OpenZFS ; jusqu'à **−42,9 %** de stockage physique, lecture séquentielle 94–108 %, IOPS aléatoires 91–99 % de la référence ; coût principal = construction de la disposition à l'écriture — [arXiv 2611.22847](https://arxiv.org/abs/2611.22847)
- compsort (OCaml) : réordonne les fichiers d'une archive pour améliorer xz ; clustering simple par seuils de similarité décroissants, l'agglomératif donne des résultats mitigés, l'auteur soupçonne la fonction de distance — [compsort](https://ocaml.org/p/compsort/0.9.2/README.html) ; [annonce discuss.ocaml.org](https://discuss.ocaml.org/t/ann-compsort-reorder-files-in-archives-for-improved-compression/15436)
- gwern : trier par nom ou contenu avant compression expose la redondance ; il n'existe pas d'ordre déterministe local (les voisins d'un fichier dépendent de fichiers lointains) — [gwern.net/sort](https://gwern.net/sort)
- Réordonnancement d'enregistrements par clustering + TSP avant compression (CASCON 2024) — [Qinxin et al., CASCON 2024](https://www.eecs.yorku.ca/~aan/research/paper/Cascon2024_Qinxin.pdf)
- DwarFS trie par nilsimsa (voir Q3) — [mhx/dwarfs](https://github.com/mhx/dwarfs)

### Inferences
- Pour tholosvault : heuristique « btrfs-like » par chunk (échantillon de quelques Ko, entropie d'octets + paires) pour sauter zstd-15 sur les chunks incompressibles (médias, déjà compressés) ; rester déterministe (échantillonnage à positions fixes, pas aléatoire) ; décision consignée dans l'en-tête de chunk (codec = « stocké »).
- La remarque de gwern (pas d'ordre déterministe local) est un vrai problème pour l'**idempotence** : un tri global par similarité change l'ordre quand on ajoute un fichier. Solution à explorer : ordre défini par une clé de similarité locale (ex. min-hash le plus petit du chunk = « super-feature », comme Finesse / déduplication par ressemblance), qui est déterministe par chunk et ne dépend pas du reste du corpus.
- Le résultat de Huang et al. (−42,9 % avec IOPS aléatoires quasi préservés) est l'argument chiffré le plus direct pour un « packing de chunks similaires en extents » dans tholosvault.

### Gaps
- Aucune publication 2019–2026 trouvée qui compare SimHash vs MinHash vs TLSH vs nilsimsa **comme critère de regroupement pour la compression** ; TLSH n'apparaît dans aucun résultat lié à la compression.
- Pas d'étude chiffrée sur la précision (faux positifs/négatifs) des estimateurs d'entropie pour la décision « compresser ou non ».

## Q5 — Compression apprise (LLMZip, ts_zip, NNCP, cmix) — HORS PÉRIMÈTRE (ADR requis)

### Takeaway
Ratios records (≈0,94–1,2 bit/octet sur enwik8) mais décodage de l'ordre du Ko/s au Mo/s, souvent GPU, avec des problèmes de déterminisme matériel : **incompatible avec une lecture aléatoire montée** ; à classer hors périmètre (règle projet : neuronal = ADR obligatoire), éventuellement « archive froide » seulement.

### Cited Findings
- Nacrith (préprint 2026) : 0,9389 bpb sur enwik8 ; même comparaison : ts_zip ~1,11 bpb, NNCP ~1,19 bpb (chiffres de l'auteur) ; ts_zip = RWKV-169M quantifié 8 bits + codage arithmétique — [arXiv 2602.19626](https://arxiv.org/abs/2602.19626)
- nncp v3.2 et cmix v20 : 2,8 et 7,2 jours pour décoder 1 Go de texte (enwik9) — cité dans L3TC — [AAAI (L3TC)](https://ojs.aaai.org/index.php/AAAI/article/download/33446/35601)
- Débit max relevé ~181 Ko/s à ratio 7,17 sur NVIDIA A100 — [VLDB 2026 ADMS workshop](https://www.vldb.org/2026/Workshops/VLDB-Workshops-2026/ADMS/ADMS26_3.pdf)
- LLMZip traite le modèle comme une boîte noire en négligeant le déterminisme matériel nécessaire au décodage ; la compression par LLM n'est intéressante que si l'économie de stockage dépasse le coût de décodage (archive froide) — [arXiv 2611.05871](https://arxiv.org/pdf/2611.05871)

### Inferences
- Le décodage doit reproduire exactement les probabilités de l'encodeur : flottants GPU non déterministes = risque de corruption silencieuse, contraire au contrat « bit-exact vérifiable » de tholosvault.
- Hors périmètre déclaré ; seule une piste « codec froid optionnel, CPU entier/quantifié déterministe » pourrait faire l'objet d'un ADR.

### Gaps
- Pas de benchmark homogène des vitesses de décodage ts_zip / LLMZip / NNCP sur même matériel.

## Q6 — Outils GitHub et crates Rust utiles (licences)

### Takeaway
Briques réutilisables identifiées : preflate-rs (Apache-2.0), precomp-cpp (Apache-2.0, référence), Lepton (Apache, non maintenu), OpenZL (licence à vérifier), DwarFS (référence d'architecture, licence à vérifier), lz4_flex (MIT d'après un miroir), zstd seekable (spécification dans le dépôt zstd).

### Cited Findings
- microsoft/preflate-rs — Apache-2.0 — [GitHub](https://github.com/microsoft/preflate-rs)
- schnaader/precomp-cpp — Apache-2.0 — [GitHub](https://github.com/schnaader/precomp-cpp)
- dropbox/lepton — Apache, plus maintenu — [Dropbox tech blog](https://dropbox.tech/infrastructure/lepton-image-compression-saving-22-losslessly-from-images-at-15mbs)
- facebook/openzl — dépôt cité par le billet Meta ; licence non lue — [Engineering at Meta](https://engineering.fb.com/2025/10/06/developer-tools/openzl-open-source-format-aware-compression-framework/)
- mhx/dwarfs — LICENSE + dossier LICENSES + REUSE.toml ; licence non lue — [GitHub](https://github.com/mhx/dwarfs)
- lz4_flex — MIT selon un miroir Gitee (à confirmer en amont) — [miroir](https://gitee.com/rustup/lz4_flex)
- avaneev/lzav — licence non confirmée — [GitHub](https://github.com/avaneev/lzav)
- lzbench (benchmark de référence pour codecs) — [inikep/lzbench](https://github.com/inikep/lzbench)

### Inferences
- Adopt : preflate-rs (Rust natif, licence permissive, CABAC déterministe, versionné). Learn : DwarFS (segmenter, nilsimsa, catégoriseurs), EROFS (sortie fixe, codec par inode). Adapt : format seekable zstd et principe du décodeur universel OpenZL pour l'en-tête de chunk.

### Gaps
- Licences zstd-rs (crate `zstd`), `zstd-safe`, crates de hachage de similarité (nilsimsa, tlsh, simhash) non vérifiées dans cette session.

## Synthèse — où un algorithme innovant reste possible (inférences, non sourcées comme faits)

1. **Dictionnaires adressés par contenu dans le Merkle** + ré-entraînement géré par génération (Q1) : faible risque, gain mesurable surtout sur petits fichiers / petits chunks.
2. **Regroupement déterministe de chunks similaires en extents** via clé de ressemblance locale (super-features MinHash) plutôt qu'un tri global, pour concilier gain type DwarFS / Huang et al. (−42,9 %) avec idempotence et accès aléatoire (Q3, Q4). Aucun travail trouvé ne combine CDC + extents de similarité + vérification Merkle par chunk.
3. **Recompression DEFLATE avec points de reprise** (checkpoints d'état DEFLATE/fenêtre 32 KiB tous les N Mo) pour permettre la lecture aléatoire dans de gros flux reconstruits (Q2) : non couvert par preflate-rs/precomp d'après les sources lues.
4. **Compression à taille de sortie fixe** alignée sur les stripes Reed–Solomon (Q3) : supprime le padding et simplifie la parité.
5. Codec structuré type OpenZL par catégorie (Q1) : seulement si les corpus cibles contiennent beaucoup de données tabulaires/numériques.
