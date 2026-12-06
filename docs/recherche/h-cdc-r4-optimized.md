# R4 — accélération des replis à sémantique inchangée

## État initial

#105 et #106 fusionnées. CI 47647160701 : cinq jobs réussis, desktop
non concerné ; 32 tests Python sur chaque OS, 70 agrégats. R4
réutilise 75,624 % de low4 contre 73,670 % pour FastCDC, avec
moyenne 161319 contre 149797 octets (+7,69 %, hors tolérance).
Débit Linux low4 : FastCDC 3796,51, R3 AVX2 3549,63,
R4 AVX2 409,61 Mio/s. Windows : 2544,04 / 2028,19 / 378,29.
Pas d'avantage de débit sur low4. Les chiffres proviennent du
banc de segmentation mémoire, pas d'un pack complet.

## Optimisations

Mode 5 du chemin AVX2, identité expérimentale R4-optimized :
aucune modification de seuil, ordre de sélection, phase, score,
borne de huit candidats, ni de règle EOF. Les modes précédents
sont conservés comme témoins. Sur processeur sans AVX2, le mode
5 retombe sur le scalaire de même sémantique que R4.
Le balayage secondaire calcule huit scores de fenêtre 16 octets
simultanément, en réutilisant les scores droits comme scores
gauches du lot suivant. Comparaison non signée au seuil,
première ancre via le bit actif de plus faible poids, queue
scalaire. Le test périodique compare le premier octet de 32
positions à la fois, puis les huit octets de chaque candidat
dans l'ordre original et la totalité de l'échantillon ; la
limite de huit candidats reste exacte. La rotation minimale
est inchangée. Aucun accès hors tranche (gardes des lots),
aucune dépendance supplémentaire ni changement de format.

## Pilote indépendant réellement exécuté le 6 décembre 2026

C++17 g++ -O3, x86_64 Intel Xeon Platinum 8370C, détection AVX2.
389920 comparaisons de première ancre secondaire (5 catégories,
n=16..1024, quatre min, huit max et quatre seuils, bornes valides).
6000 comparaisons de périodes (6 catégories, 1000 cas chacune).
Tous conformes. Mesure microbench isolée : fichier low4 16 Mio,
fenêtres disjointes de 256 Kio (63 fenêtres complètes avec
lookahead), sept répétitions, médiane en microsecondes :
32608,1 scalaire / 6673,1 AVX2 (4,89x).
Détection de période 4096 : 10000 appels, sept répétitions,
19785 / 2140,46 microsecondes (9,24x). Cette dernière mesure
exclut la rotation minimale, inchangée ; elle ne représente pas
le coût complet du repli. Aucun débit global R4 Rust déduit de
ces deux mesures. Source du microbench : bench/tools/r4_fallback_avx2_probe.cpp.
Compiler avec g++ -O3 -std=c++17 ; exécuter sur x86_64 AVX2.
Les tests Rust reproduisent les invariants sur leurs propres
fixtures déterministes.

## Qualification

Le rapport --ranked contient 11 méthodes, dont R4-optimized.
Le banc exige l'égalité des frontières R4 scalaire, R4 AVX2
et R4-optimized ; le vérificateur compare également réutilisation
et localité. Tests unitaires de frontières de lots, seuils
extrêmes, motifs courts/longs, perturbations et couverture
des fichiers complets. La CI native est nécessaire : pas de
toolchain Rust locale. Les chiffres de débit globaux sont
à obtenir dans le même rapport, sur le même runner.
Prochaine étape : streaming borné avec lookahead max+1 et
équivalence indépendante de la fragmentation des lectures ;
qualification à tailles empiriques comparables et corpus réels.
Aucune modification de vault-core.
