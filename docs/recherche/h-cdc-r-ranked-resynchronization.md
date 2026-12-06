# H-CDC-R — TholosCDC Ranked Resynchronization

## Objectif et antériorités

Un candidat complet de segmentation, pas une grammaire d'index ni un codec.
FastCDC (ATC 2016) https://www.usenix.org/conference/atc16/technical-sessions/presentation/xia ;
Design of Fast CDC (2020) https://doi.org/10.1109/TPDS.2020.2984632 ;
comparatif https://arxiv.org/abs/2610.13704 ; AE/RAM/MAXP et SeqCDC déjà
qualifiés. Les seuils multiples, sélections de rangs et replis sur extrema
ont des antériorités ; pas de nouveauté ou de brevet revendiqué.

## R1 figé

Profil min/avg/max 64/128/256 Kio. Empreinte de sélection à 32 bits
calculée à partir des 8 octets précédant une frontière : deux mots LE,
XOR avec rotation 13, mélange entier modulo 2^32 (voir score).
Cette empreinte n'est jamais une identité cryptographique.
Pour chaque chunk, examiner les positions admissibles à partir de min.
Premier score <= 50535 : couper immédiatement. Si aucun avant max
et qu'il reste plus de max octets, couper au dernier minimum de score
dans la fenêtre. Si EOF est atteint sans ancre primaire, absorber
le reste (<= max). Fin terminale éventuellement < min.
Contrôle : même score et logique, seuil 55108, mais coupe forcée à max
si aucune ancre. Le seuil du contrôle est calibré séparément.
La fenêtre de score est entièrement locale ; la sélection gloutonne
reste dépendante de la frontière précédente. Ne pas promettre une
localité absolue : les répétitions symétriques constituent un contre-exemple.
Déterminisme, couverture exacte, progression, min hors EOF, max strict
par construction ; O(n) pour profil max/min constant, car chaque pas
avance d'au moins min et examine au plus max-min+1 positions.
Mémoire auxiliaire O(1) hors résultat (Rust in-memory) ; implémentation
streaming non réalisée, lookahead conceptuel borné à max+1.
BLAKE3 reste l'identité des chunks. Aucun changement de production.

## Pilote réellement exécuté le 4 décembre 2026

Python NumPy 2.3.5, SHA256+longueur pour égalité de contenu.
python bench/tools/ranked_probe.py ; variante --r2.
Cible 128 Kio, 3 flux aléatoires de 4 Mio pour calibration,
3 graines séparées de holdout. Grille 49 seuils 2^b, b=13..19
inclus, choix écart absolu sur train, tie plus petit seuil.
R1 : contrôle 55108, train 128397,06, holdout 135300,13 ;
R1 50535, train 129720,74, holdout 132451,71. Tolérance exploratoire
5 % sur holdout pour les deux. Évaluation : 7 catégories, 3 graines,
2 Mio par base, 4 éditions (insertion, suppression, remplacement de
127 octets, déplacement de 4096), soit 84 transitions par algorithme.
Les graines et règles exactes sont dans le script. Réutilisation logique
cumulée (doublons comptés), frontières intérieures remappées, tailles
moyennes des bases. Pas de comparaison FastCDC locale, pas de débit Rust.

| Catégorie | Fixe % | Contrôle % | R1 % | Moyenne contrôle / R1 (octets) | Frontières perdues contrôle / R1 |
|---|---:|---:|---:|---:|---:|
| Zéro | 95,312 | 90,625 | 86,458 | 262144 / 262144 | 39 / 54 |
| Constant | 95,312 | 90,625 | 84,375 | 262144 / 262144 | 39 / 54 |
| Période17 | 89,062 | 78,125 | 76,041 | 262144 / 233016,9 | 39 / 62 |
| Période4096 | 64,062 | 59,375 | 90,608 | 262144 / 233016,9 | 39 / 30 |
| Low4 | 51,562 | 46,875 | 87,505 | 262144 / 196608 | 39 / 0 |
| Aléatoire | 51,562 | 90,254 | 90,465 | 123361,9 / 133860,8 | 2 / 0 |
| Mixte | 51,562 | 79,727 | 90,195 | 185042,8 / 165564,6 | 10 / 0 |

Les différences de taille empirique sur certains corpus empêchent
d'attribuer tout le gain à la règle de repli. Résultat positif sur
certaines catégories, négatif sur constantes et période17. Ne pas
promouvoir R1 au rang de meilleur algorithme.

## R2 — départage proche de la cible (résultat négatif conservé)

Variante : parmi minima égaux, choisir le plus proche de avg
(à égalité plus tôt). Nouvelles graines train/holdout/évaluation,
décalées de 100. Contrôle 55108 : moyenne train 131072, holdout
136770,78. R2 46340 : train 132451,71, holdout 139810,13
(+6,67 %, hors tolérance 5 %). Réutilisation R2 : zéro/constant
84,375 %, période17 76,561 %, période4096 95,312 %, low4 90,813 %,
aléatoire 92,433 %, mixte 89,505 %. R2 n'est pas sélectionné pour
le banc Rust : la calibration échoue et les régions uniformes
restent en retrait. Ne pas recalibrer sur ce holdout.

## Qualification native

Le mode --ranked du banc cdc_compare ajoute contrôle et R1 aux
références fixe, FastCDC v2020 de production et SeqCDC. Le rapport
original de trois algorithmes reste inchangé pour les qualifications
amont ; le rapport distinct cdc-ranked.json vérifie 56 fichiers,
BLAKE3, couverture, tailles, déterminisme, réutilisation logique
et unique, localité par régions et temps bruts. Le vérificateur
recalcule les agrégats de taille, localité et débit à partir des
observations, pas les empreintes des fichiers. Vecteurs NumPy
indépendants figés dans les tests Rust. Le banc local Rust n'est
pas disponible ; la CI doit compiler, exécuter et fournir les
premiers chiffres comparatifs réels.

## Critères de promotion

Pas de promotion sans comparaison à moyenne empirique comparable
par catégorie (tolérance 5 %), corpus réel versionné distinct de
l'entraînement, mesures de débit et de mémoire reproductibles,
réutilisation unique et logique, stabilité, couverture, taille max,
qualification streaming et coûts complets (payload, métadonnées,
réparation). Une baisse de réutilisation significative ou de débit
ne doit pas être masquée par une moyenne. Comparer aussi les
références AE/RAM/MAXP et Chonkers à conditions comparables.
Si le compromis n'est pas Pareto, conserver FastCDC. Une adaptation
aux régions répétitives devra être localement déterministe et
évaluée séparément sur de nouvelles graines, pas une règle
globale au niveau du fichier. Aucun changement avant ADR TV-RD-030.

## Tranche pratique — 6 décembre 2026

CI 47414661439 : six jobs verts, Windows bench échoue dans verify_ranked.py sur durée nulle. Le vérificateur conserve les zéros (résolution de l'horloge), compte les observations à médiane nulle et publie null pour leur débit agrégé ; ni clamp ni suppression silencieuse. Linux : R1 réutilisation vs FastCDC en % : aléatoire 82,23/59,85 ; p4096 66,54/33,33 ; mixte 73,12/71,20 ; p17 45,83/41,67 ; low4 68,68/73,67 ; constant 75/83,33 ; zéro 79,17/83,33. Moyennes différentes : pas de verdict d'avantage à taille contrôlée. Débit R1 environ 2,7–4,75 fois inférieur à FastCDC selon catégorie (CI partagée).

Optimisation AVX2 de R1 à frontières identiques : calcul de huit scores indépendants par VPSHUFB dans deux voies de 128 bits, opérations u32 modulo 2^32, première ancre via masque et bit de poids faible, minima par voie et dernier index en cas d'égalité, réduction scalaire et fin scalaire. Référence Rust https://doc.rust-lang.org/core/arch/x86_64/fn._mm256_shuffle_epi8.html ; détection AVX2 au runtime et repli scalaire. Chargement 16 octets strictement dans la tranche. Aucun changement de score, seuil, identités ni frontières. CI : six algorithmes dans le rapport distinct, égalité des frontières et métriques de réutilisation scalaire/accéléré obligatoire, backend déclaré. Tests différentiels 246000 cutpoints AVX2 si disponible et 5125 séquences entières (fallback inclus).

Pilote C++ local g++ -O3 -std=c++17, CPU x86_64 AVX2 : 246000 comparaisons réussies ; 4 fichiers synthétiques de 16 Mio, cinq répétitions, médiane en Mio/s (scalaire/AVX2) zéro 772,96/4535,97 ; période17 842,66/4474,07 ; low4 628,80/3445,73 ; aléatoire 1028,16/5365,17. Ce pilote est une implémentation C++ du même calcul, pas un résultat Rust ou comparaison avec FastCDC sur le même hôte. CI Rust nécessaire. Ni débit de production, ni correction des régressions répétitives revendiqués.

Extension de qualification le même jour : maxima 127/128/255/256/511/512/513, skip min>max, garde pos<=limit pour éviter la soustraction unsigned sous zéro après un lot exact. Pilote C++ exécuté à nouveau : 553500 cutpoints conformes. Médianes de cinq répétitions (Mio/s scalaire/AVX2) zéro 733,683/4319,51 ; période17 787,048/4202,7 ; low4 631,861/2845,1 ; aléatoire 940,616/5229,05. Les variations entre exécutions sont conservées ; gains 4,50–5,89x pour cette seconde exécution, ni comparaison Rust ni comparaison FastCDC. Source indépendante reproductible bench/tools/ranked_avx2_probe.cpp (g++ -O3 -std=c++17). Tests Rust étendus aux mêmes tailles. Le vérificateur de rapports possède un test de durée nulle, de durée négative et de divergence SIMD.
