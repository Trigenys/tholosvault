# H-CDC-C — Pilote d'ancres par réduction d'alphabet

## Antériorités interdisciplinaires

- Cole & Vishkin (1986), Deterministic coin tossing with applications to optimal parallel list ranking : https://www.sciencedirect.com/science/article/pii/S0019995886800237
- Kempa & Kociumaka (STOC 2019), String synchronizing sets : https://doi.org/10.1145/3313276.3316368
- Ellert & Kociumaka (STACS 2026), Time-Optimal Construction of String Synchronizing Sets : https://doi.org/10.4230/LIPIcs.STACS.2026.36
- Dynamic index and LZ factorization in compressed space (2019), signature encoding : https://doi.org/10.1016/J.DAM.2019.01.014
- Stable Local Consistency (SEA 2025) : https://doi.org/10.4230/LIPIcs.SEA.2025.14
- LCPan, Genome Biology 27, 197 (2026) : https://doi.org/10.1186/s13059-026-04088-w
- Chonkers (2025) : https://arxiv.org/abs/2509.11121

Les synchronizing sets garantissent une densité hors régions fortement
périodiques. Le présent pilote n'implémente pas leur construction
et ne revendique pas leur théorème. Il n'est pas non plus une
implémentation complète de signature encoding ni de Chonkers.

## Proposition et bornes

Compresser les runs maximaux (symbole, longueur, position). Sur les
symboles des runs, voisins distincts, appliquer trois réductions
Cole–Vishkin, en supprimant la première position à chaque passe.
La couleur est 2*l + bit_l(y), l étant l'indice du bit différent
le moins significatif entre voisins x et y. Les voisins restent
distincts : si leurs couleurs étaient identiques, les deux indices
et les bits du symbole courant seraient identiques, en contradiction
avec la définition du bit différent dans la seconde paire.
L'alphabet 256 devient au plus 16, puis 8, puis 6.

Les maxima stricts intérieurs sont des ancres. Entre deux maxima
consécutifs, la séquence de couleurs descend strictement puis remonte
strictement (sinon un autre maximum existe). Chaque portion possède
au plus cinq transitions, donc écart de 2 à 10 runs. Cette borne
ne concerne ni les extrémités, ni les distances en octets.
Une ancre de run i dépend uniquement des symboles i-4..i+1.
Un contexte complet inchangé et préservé à travers l'édition conserve
donc la décision. Les longueurs des runs et les décalages d'octets
sont suivis séparément. La propriété n'implique pas une borne fixe
en octets : un run peut être arbitrairement long.

## Exécution locale (4 décembre 2026)

Le pilote Python a examiné les 29 523 mots de longueur 1 à 9 sur
un alphabet de trois symboles pour les invariants de réduction
et d'espacement. Cinq fichiers de 65536 octets ont subi une insertion
de 127 X au milieu ; identité des ensembles d'ancres à contexte de
runs entièrement extérieur à la jonction, coordonnées remappées.

| Cas | Runs | Ancres | Écart max runs | Écart max octets | Ancres sûres préservées |
|---|---:|---:|---:|---:|---:|
| Aléatoire | 65285 | 26310 | 6 | 6 | 26307 |
| Zéros | 1 | 0 | n/a | n/a | 0 |
| Alterné | 65536 | 32765 | 2 | 2 | 32762 |
| Période 17 | 65536 | 30838 | 3 | 3 | 30834 |
| Long run | 8163 | 3269 | 6 | 57346 | 3267 |

Le dernier cas est un contre-exemple à une borne uniforme en octets
dérivée uniquement de la borne en runs. Il faut une représentation
des régions périodiques et une règle distincte de matérialisation
des chunks physiques. Aucun benchmark de débit ou de déduplication
à granularité comparable n'est effectué ici.

## Suite

Construire une hiérarchie avec identifiants stables de symboles,
règles de concaténation canoniques et coût mémoire borné ; comparer
les méthodes académiques existantes avant d'inventer une variante.
Mesurer les régions périodiques de période > 1, non résolues par
le RLE seul, et distinguer représentation logique des répétitions
et taille des trames physiques. Tester insertions/suppressions,
déplacements et substitutions à plusieurs niveaux, puis comparer
FastCDC et une baseline académique à tailles empiriques proches.
Aucun changement production.
