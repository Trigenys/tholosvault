# H-CDC-C — Elias–Fano, points de contrôle et Zstd paginé

## Références

- Vigna, Quasi-Succinct Indices (WSDM 2013) : https://vigna.di.unimi.it/ftp/papers/QuasiSuccinctIndices.pdf
- Ottaviano & Venturini, Partitioned Elias-Fano Indexes (SIGIR 2014) : https://doi.org/10.1145/2600428.2609615
- Implémentation Rust existante, à évaluer avant réécriture : https://github.com/vigna/sux-rs/blob/main/src/dict/elias_fano.rs
- Documentation Zstd : https://meta.github.io/zstd/doc/api_manual_latest.html ; format seekable : https://github.com/meta/zstd/blob/dev/contrib/seekable_format/zstd_seekable_compression_format.md

## Résultats de #101

CI 47408660226, Linux et Windows, mêmes résultats. 24 tests Python.
Corpus CDC : 299 références, recette brute 1196 octets, recette+positions
3588, ancien modèle paginé 3969, adaptatif 3349, fallback modélisé 2925,
7698 recherches. Sources du cœur : 15 références, brut 60, brut+positions
180, ancien et adaptatif 675, fallback 195, 1530 recherches. Il s'agit
de corpus archivés avec le packer réel, pas de données de clients. Le
modèle ne représente pas la taille d'archive ni le RSS.

## Pilote Elias–Fano

Pour n positions croissantes, l=floor(log2(max/n)) borné à zéro ;
partie basse de l bits par position, partie haute unaire avec bit
à (v>>l)+i. Select1 échantillonné toutes les 32 positions ; recherche
par dichotomie sur at(i), pas le predecessor optimisé de sux-rs.
Deux références : tableau u64 et points de contrôle tous les 256
chunks, recherche puis scan des longueurs déjà disponibles. Le pilote
conserve les longueurs dépliées dans un array('I') partagé pour le
checkpoint, ce qui n'est pas le chemin indirect refs->chunks du
lecteur réel. Coût buffer mesuré, hors objets Python, allocations,
longueurs partagées et index global. Ne pas présenter en RSS.
Les latences sont des médianes de trois moyennes de lots de 3000
requêtes, pas des p50/p95 individuelles. Python vs bisect natif C :
ne pas généraliser aux versions Rust.

Exécuté localement : python -m unittest -v test_verify_ef ;
3 tests, 3003 suites monotones (3 cadences select et 10 queries
par suite), valeurs u64 extrêmes et bornes. python ef_probe.py :
4 listes de 65536 longueurs, graine 61102, 262144 valeurs EF
comparées, 12000 positions aléatoires. Résultats buffers en octets,
temps en microsecondes/requête (médiane des lots).

| Corpus | u64 | EF | Checkpoints | u64 µs | EF µs | Checkpoint µs |
|---|---:|---:|---:|---:|---:|---:|
| Constant | 524288 | 172032 | 2056 | 0.419 | 13.309 | 11.334 |
| Uniforme | 524288 | 174087 | 2056 | 0.380 | 13.397 | 9.471 |
| Mixte | 524288 | 166151 | 2056 | 0.379 | 14.761 | 9.204 |
| Atypiques | 524288 | 98336 | 2056 | 0.331 | 55.670 | 0.532 |

EF est compact mais ce pilote n'est pas compétitif en vitesse.
La présence de grands trous ralentit select échantillonné.
Les checkpoints réduisent les buffers de positions de 99,61 %,
mais ne garantissent pas une accélération. Le résultat atypique
est fortement dépendant des requêtes uniformes en octets, qui
visent principalement les longs chunks au début des pages.
Évaluer des requêtes uniformes en indices et traces réelles aussi.

## Zstd

Adaptateur expérimental libzstd, tag 8. Le candidat est comparé aux
modes existants par taille réelle ; le décodeur limite à 1024 octets
de sortie et exige une frame ordinaire unique avec taille de contenu
exacte, sans suffixe. Ce n'est pas une qualification complète pour
entrées non fiables : limite fenêtre, mémoire interne, authentification
et politique de ressources restent à vérifier. Pas de nouveau format.

Exécution locale libzstd 1.5.7 : python -m unittest -v test_verify_zstd_page.
2 tests, 768 pages de longueur 1..256, 493 sélections Zstd face au
seul mode brut, troncatures, concaténation, taille incorrecte rejetées.
Ne pas confondre 493 avec sélection face aux huit modes adaptatifs.
Le script measure_zstd_hybrid.py utilise les huit modes réels de
#101 comme référence, décode chaque page et compare les payloads ;
qualification CI Ubuntu à venir. Dépendance système optionnelle
pour les tests Windows ; une absence de libzstd n'est pas une preuve.

## Décision

Ne pas remplacer ChunkStarts. Priorité : mesurer un index de
checkpoints Rust contre le vrai lecteur, sur longueurs indirectes,
pas de 16/32/64/128/256 et traces séquentielles/aléatoires.
Tester sux-rs ou autre bibliothèque existante dans un banc isolé,
licence/MSRV à vérifier. Mesurer construction, RAM réelle, latences
p50/p95/p99 et cache froid/chaud. Préserver la référence simple si
les gains de mémoire ne compensent pas la latence. Pour fichiers
courts, conserver le mode brut. Aucun changement de production.
