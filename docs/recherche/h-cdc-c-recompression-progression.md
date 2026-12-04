# H-CDC-C — recompression avec progression et détection de runs internes

## Sources et limites

- Artur Jeż, Approximation of grammar-based compression via recompression (2015) : https://arxiv.org/abs/1301.5842
- Information Processing on Compressed Data (2021), chapitre recompression : https://doi.org/10.1007/978-981-16-4095-7_6
- Bannai et al., The Runs Theorem : https://arxiv.org/abs/1406.0263

La recompression alternant blocs et paires est une antériorité, pas une invention Tholos. Le détecteur énumère pour chaque période p<=P les intervalles maximaux d'égalités entre octets distants de p, puis filtre par période minimale KMP. Un run de période minimale p produit exactement un tel intervalle maximal de longueur >=2p. Le scan coûte O(P*n), auquel s'ajoute le coût des vérifications KMP des candidats. Ne pas le confondre avec l'algorithme linéaire de Bannai. Les runs peuvent se chevaucher ; aucun choix de partition de ces runs n'est effectué.

## Deux références de recompression à poids borné

Tokens = octets exacts, pas identités de production. Plafond C positif. Regroupement maximal des tokens identiques, en groupes de floor(C/longueur). Les paires distinctes admissibles (poids cumulé <= C) forment un graphe orienté pondéré par leurs occurrences. Une partition aléatoire indépendante sélectionne chaque arête avec probabilité 1/4 ; l'espérance conditionnelle, assignation dans l'ordre lexicographique, permet de conserver au moins E/4 occurrences admissibles. Les paires 0→1 ne se chevauchent pas. Si une phase ne réduit pas le nombre de tokens, ni paire identique ni paire distincte n'est fusionnable. À saturation, chaque paire adjacente a un poids >C. En prenant des paires disjointes, on obtient m<=floor(2*n/C)+1. Il s'agit d'une borne sur le nombre de tokens, non d'une taille minimale individuelle ou d'une borne de débit.

**Contre-exemple de localité :** même préfixe [0,1] répété 32 fois ; suffixe [0,1,0,0,1] répété 32 fois vs son motif inversé. À C=2, les coupures de la première phase diffèrent aux 31 positions 1..31 du préfixe intact. Une partition optimisée sur les fréquences globales n'est pas une règle locale.

Seconde référence : calendrier fixé de partitions par bit de l'encodage injectif 0x01||token (entier big-endian), les deux orientations pour chaque bit 0..8C. Tout couple distinct diffère sur un bit. Un balayage complet sans réduction et non saturé serait contradictoire : soit une paire égale est compressible, soit une paire distincte admissible est sélectionnée à son bit/orientation. Chaque balayage non terminal réduit donc le nombre de tokens. La partition ne dépend plus des fréquences globales, mais l'arrêt global et le groupement des runs ne donnent pas de garantie de localité finale. Coût pessimiste élevé (2*(8C+1) phases par balayage), copies et gros entiers : oracle de recherche uniquement.

## Exécutions locales réelles — 4 décembre 2026

python bench/tools/recompression_probe.py
python bench/tools/local_schedule_probe.py

2046 mots binaires de longueur 1..10 : détection interne égale à l'oracle exhaustif pour P=4, 8184 recompressions pour C=1,2,4,8. Calendrier fixe : 2040 vérifications sur mots de longueur 1..8. Reconstruction exacte et plafond respectés.

Sur 8192 octets, C=256, P=64, graine 61096 :

| Données | Runs détectés | Plus long run | Global : tokens / phases | Calendrier fixe : tokens / phases |
|---|---:|---:|---:|---:|
| Aléatoires | 39 | 2 | 46 / 12 | 47 / 29 |
| Constantes | 1 | 8192 | 32 / 2 | 32 / 1 |
| Période 17 | 1 | 8192 | 33 / 7 | 33 / 10 |
| Mixte | 12 | 6144 | 35 / 12 | 36 / 31 |

La phase globale compte une phase terminale de constat de saturation ; la version fixe s'arrête dès constat après fusion. Pas de comparaison de débit. Les tailles minimales finales sont respectivement 74/256/32/124 (global) et 95/256/32/51 (fixe). Pas de taille moyenne comparable à FastCDC, ni taux de déduplication mesuré. Les résultats négatifs sont conservés.

## Suite

Étudier un calendrier compact à nombre de niveaux fixé et les règles locales de traitement des répétitions, en comparant Chonkers et signature encoding. Tester les insertions, suppressions, déplacements et substitutions par coordonnées remappées ; distinguer la localité par phase de celle du résultat final. Réduire les coûts du détecteur interne et qualifier les chevauchements. Ne pas intégrer ces oracles au moteur de production.
