# Fondamentaux : compression, décompression, archive, image ISO, coffre

Ce document repart des mécanismes de base, au niveau de l'octet, pour expliquer ce qui borne les gains de
tholosvault. Il sert de socle aux hypothèses de compression (H-CDC-A, H-Compress-A). Les chiffres cités
viennent du banc du dépôt ou de la sonde décrite à la fin.

## 1. La compression

### 1.1 Ce que l'on compresse : de l'information, pas des octets

Un fichier n'est qu'une suite d'octets. Il contient de la **redondance** quand une partie de son contenu
se prédit à partir du reste. Shannon (1948) mesure l'information d'un symbole par `−log2 p(symbole)` bits :

- un symbole certain (p = 1) coûte 0 bit ;
- un octet tiré au hasard uniforme (p = 1/256) coûte 8 bits, sans gain possible.

**Toute compression sans perte se ramène à deux étapes :**
1. un **modèle** prédit le symbole suivant à partir de ce qui précède (le *contexte*) ;
2. un **codeur entropique** dépense `−log2 p` bits pour le symbole réel.

Le codeur est quasi optimal depuis longtemps (Huffman 1952, codage arithmétique, ANS de Duda en 2009 à
2014). **Tout le gain se joue donc dans le modèle**, c'est-à-dire dans la quantité de contexte pertinent
qu'il voit. C'est le point clé de tout ce document.

En termes d'information : compresser un morceau `x` seul coûte au mieux `H(x)`. Le compresser en
connaissant un contexte `C` coûte `H(x | C)`. L'écart vaut `I(x ; C)`, l'**information mutuelle** entre le
morceau et son contexte. Quand on coupe une archive en morceaux compressés séparément, on perd exactement
cette information mutuelle entre morceaux : rien de plus, rien de moins.

### 1.2 Comment zstd le fait concrètement

zstd (Collet, Facebook, 2016 ; RFC 8878) est un compresseur LZ77 doublé d'un codage entropique moderne.

**a) Recherche de correspondances (LZ77).** L'encodeur parcourt l'entrée. À chaque position, il cherche
dans la **fenêtre** des octets déjà vus (de quelques Kio à plusieurs centaines de Mio) une répétition de
ce qui suit. Il émet des **séquences** `(longueur des littéraux, longueur de la correspondance, décalage)` :
« recopie tels octets bruts, puis recopie `L` octets situés `D` octets en arrière ». La redondance
lointaine (deux fichiers qui partagent des identifiants) n'est exploitable que si les deux occurrences
sont dans la même fenêtre, donc dans le **même flux**.

**b) Codage entropique.**
- Les littéraux sont codés par Huffman.
- Les trois champs des séquences sont codés par FSE, une variante tabulée d'ANS.

Les tables de probabilités sont décrites dans l'en-tête de chaque bloc de 128 Kio au plus, ou réutilisées
depuis le bloc précédent. Sur une petite entrée, la description de ces tables pèse lourd par rapport aux
données.

**c) Trame (frame).** Une trame contient un en-tête (taille du contenu, taille de fenêtre, identifiant de
dictionnaire), des blocs, puis une somme de contrôle optionnelle. **Une trame est l'unité de décodage
indépendante** : rien ne la relie à une autre trame, sauf un dictionnaire.

**d) Dictionnaire.** Un dictionnaire zstd est un contexte préchargé, partagé par plusieurs trames. Il a
deux parties :
- un **contenu** brut, que l'encodeur traite comme s'il avait déjà été vu juste avant les données ;
- des **tables entropiques** déjà apprises, qui évitent de les décrire dans chaque trame.

On l'entraîne sur des échantillons (algorithme COVER/fastCover : il garde les segments qui reviennent le
plus souvent). L'encodeur ne peut s'appuyer sur ce contexte qu'en sachant que le décodeur le possède aussi.

### 1.3 La forme d'un compresseur : le niveau

Le niveau (1 à 22) règle l'effort de recherche des correspondances (profondeur des chaînes de hachage,
analyse optimale) et la taille de fenêtre. Il change le ratio de quelques pourcents. Il ne change pas ce
que le modèle peut voir **au-delà de la trame**.

## 2. La décompression

Le décodeur exécute les séquences dans l'ordre : il recopie les littéraux, puis recopie `L` octets
depuis la sortie déjà produite, `D` octets en arrière. Conséquences mécaniques :

1. **Pour produire l'octet `p`, il faut avoir produit tout ce qui le précède dans la trame**, au moins
   jusqu'à la limite de la fenêtre. On ne peut pas sauter au milieu d'une trame : il n'y a ni point
   d'entrée, ni état à reprendre.
2. Le décodage est très rapide (de l'ordre du Gio/s par cœur pour zstd) parce qu'il ne fait que des
   copies. Le coût d'une lecture aléatoire est donc à peu près **proportionnel aux octets décodés avant
   la cible**.
3. Un dictionnaire ne crée pas de dépendance entre trames. On le charge une fois (quelques dizaines de
   µs), on le garde en mémoire, et chaque trame qui le référence reste décodable seule.

D'où la **tension fondamentale de tout format à accès aléatoire** :

> Plus le contexte est grand, mieux on compresse (§ 1.1) ; plus la trame est grande, plus une lecture
> ponctuelle coûte cher (§ 2.1).

Il n'existe que **trois manières** de donner du contexte au modèle sans tout décoder :

| Source du contexte | Coût en lecture | Effet sur la déduplication |
|---|---|---|
| A. Ce qui précède dans la même trame (extents, archives solides) | décoder le préfixe de la trame | l'unité stockée grossit ; une seule modification invalide l'extent |
| B. Un contexte statique partagé (dictionnaire) | chargé une fois, puis aucun | aucune : chaque morceau reste une trame indépendante |
| C. Un autre morceau désigné (delta) | décoder un morceau de plus | dépendance à une profondeur, qu'il faut borner |

TV-RD-007 a mesuré la voie A et la trouve insuffisante (ADR-0010). La voie B garde intactes les trois
promesses du produit : lecture d'un seul morceau, déduplication au morceau près, vérification par
morceau. La voie C relève du groupage par similarité, que les brevets EMC exposent au risque (rapport
d'antériorité).

## 3. L'archive

Une archive est un **conteneur** : des données plus des métadonnées (noms, tailles, droits, dates) qui
permettent de reconstruire une arborescence. Trois familles :

- **tar** (1979) : des en-têtes de 512 octets suivis du contenu, bout à bout, sans index. Pour trouver un
  fichier, on lit tout depuis le début. Compressé (`.tar.gz`, `.tar.zst`), il devient un seul flux :
  ratio maximal (voie A totale), accès aléatoire nul.
- **zip** (1989) : chaque fichier est compressé à part, et un **répertoire central** placé en fin
  d'archive donne le décalage de chacun. On accède directement à un fichier, mais sans contexte entre
  fichiers : beaucoup de petits fichiers similaires se compressent mal.
- **7z solide** : des blocs solides de plusieurs Mio à Gio. Excellent ratio, mais extraire un fichier
  oblige à décoder son bloc jusqu'à lui.

Le **format zstd seekable** (dans le dépôt contrib de zstd) découpe un flux en trames indépendantes et
ajoute une table de saut. C'est la voie A avec un index.

## 4. L'image ISO

Une image ISO 9660 (1988) n'est pas une archive au sens ci-dessus : c'est un **système de fichiers**
recopié octet pour octet.

- Le support est découpé en **secteurs logiques de 2 048 octets**.
- Les 16 premiers secteurs (32 Kio) forment une zone système. Le **descripteur de volume primaire**
  se trouve au secteur 16.
- Les **enregistrements de répertoire** donnent, pour chaque fichier, son premier secteur (LBA) et sa
  longueur. Le contenu d'un fichier est contigu.

Lire l'octet `o` d'un fichier revient à lire à l'adresse `LBA × 2048 + o` : **un calcul, aucune
décompression**. C'est pour cela qu'une ISO se monte instantanément. En contrepartie, elle n'est pas
compressée et ne déduplique rien. Une ISO compressée en bloc (`.iso.gz`) perd cette propriété.

Les images montables **compressées** qui gardent l'accès direct ne font qu'aménager la tension du § 2 :
- **SquashFS** : blocs de 128 Kio compressés à part. Les fins de petits fichiers sont regroupées dans
  des *fragments*, c'est-à-dire la voie A appliquée aux seuls petits fichiers.
- **EROFS** (Linux) : compression à taille de sortie fixe (clusters physiques de 4 Kio), pour que chaque
  lecture de bloc corresponde à une unité de décodage.
- **DwarFS** : déduplication par segments, puis gros blocs compressés (voie A poussée loin).

## 5. Le coffre (vault)

Un coffre ajoute deux idées à l'archive :

1. **L'adressage par le contenu (CAS).** L'identité d'un morceau est le hash de son contenu clair
   (`ChunkId` = BLAKE3, comme les objets de Git, les morceaux de restic et de borg, ou IPFS). Deux
   contenus identiques ont la même identité : la déduplication est gratuite et exacte.
2. **La preuve d'intégrité.** Un arbre de Merkle relie les hashes des morceaux à une racine. Vérifier la
   racine prouve chaque octet, et un octet abîmé se localise au morceau près.

tholosvault combine les deux : coffre adressé par le contenu, lisible comme une ISO (montage, lectures par
plage), réparable (parité Reed-Solomon). La découpe FastCDC place les frontières selon le contenu, pour
qu'une insertion ne décale pas tous les morceaux suivants.

## 6. Conséquence pour tholosvault

1. L'unité de vérité est le **morceau clair** (hash, déduplication, vérification). L'unité de stockage
   est la **trame zstd**. Aujourd'hui les deux coïncident, ce qui rend l'accès simple mais coupe
   l'information mutuelle entre morceaux.
2. Le gain maximal récupérable par une meilleure compression est borné par **l'écart entre « par
   morceau » et « flux solide »** du même contenu, mesuré au § 7. Aucune organisation des trames ne peut
   faire mieux que ce plafond. Seul un meilleur modèle le pourrait (transformations sémantiques, hors
   périmètre sans ADR).
3. La voie A paie ce gain en décodage et en déduplication. La voie B le récupère en partie sans toucher à
   ces deux propriétés : c'est donc la piste à mesurer en priorité.

## 7. Mesures

Outil : `bench/examples/plafonds.rs` (zstd niveau 3, sans parité, 2026-12-04, Windows x86_64). Corpus
réels : sources Rust du cache Cargo (`real-code`, 29 Mio, 2 663 fichiers), les mêmes limitées aux fichiers
≤ 4 Kio (`real-small`, 6,8 Mio, 5 056 fichiers), bibliothèques de la chaîne Rust (`real-bin`, 16,5 Mio).
Les corpus synthétiques du banc sont rappelés pour comparaison.

### 7.1 Gain sur les octets stockés, par rapport à « un morceau = une trame »

| Corpus | Morceau moyen | Ratio par morceau | Solide L3 (plafond) | Extents 1 Mio | Dictionnaire 32 Kio | Dictionnaire 112 Kio |
|---|---|---|---|---|---|---|
| real-code | 11,6 Kio | 4,41 | 24,7 % | 19,9 % | 5,4 % | 6,4 % |
| real-small | 1,6 Kio | 2,59 | 47,1 % | 45,2 % | 20,9 % | 24,4 % |
| real-bin | 171 Kio | 3,00 | 6,2 % | 3,7 % | −0,1 % | −0,4 % |
| syn-code | 15,3 Kio | 6,06 | 15,0 % | 12,2 % | 8,3 % | 6,9 % |
| syn-small | 1,1 Kio | 2,33 | 36,7 % | 35,7 % | 25,0 % | 21,6 % |
| syn-binary | 117 Kio | 1,52 | −1,9 % | −0,4 % | −0,1 % | −0,7 % |

Le dictionnaire est compté dans le total. Le flux solide au niveau 19 (45,8 % sur `real-code`) mêle l'effet du
contexte et celui du niveau : le plafond honnête est le solide **au même niveau**.

Latence de décodage par trame avec dictionnaire, rapportée à la latence sans dictionnaire. On garde le
minimum sur 5 tours, en alternant les deux cas.

| Corpus | Dictionnaire 32 Kio : moyenne / p95 | Dictionnaire 112 Kio : moyenne / p95 |
|---|---|---|
| real-small | ×0,72 / ×0,86 | ×0,69 / ×0,85 |
| real-code | ×1,01 / ×1,16 | ×1,07 / ×1,26 |
| real-bin | ×0,94 / ×0,88 | ×0,96 / ×0,89 |

Sur les petits morceaux, le dictionnaire **accélère** le décodage : les tables entropiques sont déjà chargées,
la trame n'a plus à les décrire (§ 1.2 b). Sur les morceaux moyens, un grand dictionnaire coûte plus cher
(p95 ×1,26) : il pèse sur le cache du processeur. Ces chiffres viennent d'un poste de travail, pas de l'hôte
de référence du banc (leçon B-003).

### 7.2 Décomposition de J (profil archive, ligne de base par morceau)

| Corpus | Stocké | Décompressé | Requêtes | Métadonnées |
|---|---|---|---|---|
| real-code | 38 % | 0 % | 61 % | 0 % |
| real-small | 12 % | 0 % | 88 % | 0 % |
| real-bin | 88 % | 1 % | 12 % | 0 % |

Le profil archive compte au moins une requête par fichier lu, à 4 096 octets-équivalents chacune. Sur du code
ou des petits fichiers, ce terme pèse plus que tous les octets stockés. Il ne dépend pas de la compression.

### 7.3 Ce que ces chiffres prouvent

1. **Une amélioration de compression ne réduit J que de `part stockée × gain stocké`.** Le gain stocké ne
   touche ni les requêtes ni les métadonnées. Sur `real-code`, le plafond solide donne au mieux
   0,38 × 24,7 % ≈ **9,4 %** de J, avant même le coût de décodage du préfixe. Sur `real-small` :
   0,12 × 47,1 % ≈ 5,7 %. Sur `real-bin` : 0,88 × 6,2 % ≈ 5,5 %.
2. **Le seuil de H-CDC-A (10 % de J archive) est donc hors d'atteinte par construction**, pour toute
   organisation des trames : extents, ancrage, dictionnaire ou combinaison. Ce n'est pas un défaut du
   glouton de TV-RD-007, c'est une borne. L'énigme « 9 % de gain stocké, 1,6 % de J » s'explique de la même
   façon.
3. **Les extents récupèrent l'essentiel du plafond stocké sur corpus réel** (19,9 % sur 24,7 % pour le code).
   Le corpus synthétique sous-estimait ce gain (12,2 %). Ce gain se paie quand même en décodage et en
   déduplication (§ 2).
4. **Le dictionnaire est la voie B attendue.** Il apporte 21 à 24 % sur les petits fichiers, sans dépendance
   entre trames, sans toucher au `ChunkId` et avec un décodage plus rapide (p95 ×0,85). Sur le code de taille moyenne,
   il ne donne que 5 à 6 %, conformément au rapport « Algorithme innovant ». Sur les binaires, il n'apporte rien.
5. **Le levier dominant de J est le nombre de requêtes.** Une passe sur des fichiers voisins dans l'archive
   peut se servir en une seule requête par plage contiguë. C'est une fusion de plages côté lecteur, sans
   changement de format. Elle relève de `vault-fetch` et du montage (lecture anticipée).

### 7.4 Antériorité

- **Dictionnaire par conteneur.** RocksDB entraîne un dictionnaire zstd par fichier SST et le range dans un
  bloc de métadonnées du fichier (options `max_dict_bytes` et `zstd_max_train_bytes`). Dolt a étudié trois
  variantes pour ses morceaux : zstd seul, un dictionnaire global, un dictionnaire par groupe de morceaux
  liés ([Dolt, 2024](https://www.dolthub.com/blog/2024-04-22-dolt-storage-dictionaries/)). Un retour
  d'expérience signale un gain d'environ 5 % sur des morceaux individuels
  ([Hacker News](https://news.ycombinator.com/item?id=44804301)). C'est cohérent avec `real-code`.
- **Ordre déduplication puis compression.** Comprimer avant de dédupliquer masque la redondance
  ([ZipLLM, NSDI '26](https://arxiv.org/pdf/2505.06252)). tholosvault fait déjà l'inverse : le `ChunkId` est
  pris sur le clair. Un dictionnaire préserve cet ordre.
- **Images montables.** EROFS compresse à taille de sortie fixe, avec des clusters physiques de 4 Kio par
  défaut. Il annonce environ 5 % de gain sur les petits clusters et regroupe les fins de fichiers en
  *fragments*, comme SquashFS ([conception EROFS](https://erofs.docs.kernel.org/en/latest/design.html),
  [FAQ](https://erofs.docs.kernel.org/en/latest/faq.html)). Les fragments sont la voie A ; aucun des deux
  n'utilise de dictionnaire entraîné.
- **Aucune publication trouvée** ne combine un dictionnaire entraîné par archive, un adressage par le clair, un
  arbre de Merkle et un accès par plage HTTP. Chaque brique est connue. L'apport de tholosvault serait
  l'assemblage et sa mesure, pas un algorithme nouveau. Il faut le présenter ainsi.

### 7.5 Décision proposée

| Piste | Verdict | Suite |
|---|---|---|
| H-CDC-A (extents, 10 % de J archive) | Réfutée, et bornée : plafond ≈ 9,4 % sur code réel | Clore TV-RD-007 en négatif publié (ADR-0010) |
| H-Compress-A (dictionnaire, ≥ 10 % sur fichiers ≤ 64 Kio, p95 ≤ 1,20×) | Franchie sur petits fichiers réels au poste (21–24 %, p95 ×0,85) ; à confirmer sur l'hôte de référence ; 32 Kio suffit | TV-RD-018 : banc au p95, puis ADR de format v2 (section dictionnaire, identifiant de dictionnaire dans l'en-tête de trame zstd) |
| Fusion de plages (requêtes) | Levier principal de J, aucun changement de format | Nouvelle hypothèse à poser et à mesurer dans `vault-fetch` |

Le gain du dictionnaire porte sur les **octets stockés et transférés**. Ce n'est pas un gain de 10 % de J
archive. Il faut l'annoncer en ces termes.
