# Qualification SeqCDC — TV-RD-005

La publication [SeqCDC TPDS](https://arxiv.org/abs/2505.21194) décrit
une calibration Monte-Carlo puis une recherche de paramètres. Le README
de [DedupBench](https://github.com/UWASL/dedup-bench/tree/8e2697cbf6332ac5da6dc615bfab82a720e820e4/supporting_tools/seqcdc-parameter-search)
marque le script Monte-Carlo TBA ; le protocole suivant est indépendant,
pas une prétendue reproduction exacte de la méthode des auteurs.
Voir aussi [Common Pitfalls with Data Deduplication Parameters and Metrics](https://ieeexplore.ieee.org/document/10825314).

Le pilote compile les trois méthodes C++ de découpage extraites octet
pour octet au commit épinglé, avec une classe minimale sans l'I/O ni
les constructeurs de DedupBench. Le pilote Rust compile src/lib.rs
original, sans dépendance de développement, puis appelle find_cutpoint.
Les dépôts amont sont récupérés en CI, non vendus ni modifiés. Leurs
licences restent applicables (Apache-2.0 et MIT). Aucun code des candidats
n'est introduit dans le cœur de production.

La qualification publie les frontières exactes sur onze vecteurs,
dont les deux témoins de divergence inc/dec, les limites et l'EOF.
La divergence attendue n'est pas corrigée silencieusement : le port
indépendant n'est pas réputé équivalent au C++ scalaire.

Calibration : deux cibles, 16 et 128 Kio ; min/2 et max*2 ; 48 combinaisons
seuil/trigger/saut ; trois flux de 4 Mio pour la sélection et trois
graines disjointes pour la validation ; aucun corpus d'évaluation
pathologique utilisé pour régler les paramètres. On minimise l'écart
relatif à la taille cible ; tolérance déclarée 5 % sur la moyenne
agrégée du holdout ; les échecs restent visibles. Empreintes des flux,
observations par graine et grille entière sont conservées. Les tailles
et le nombre de flux sont un choix de première qualification, non une
preuve de robustesse statistique. La calibration s'exécute sur le
C++ scalaire et ne mesure pas le débit, ni la version SIMD. L'artefact
CI doit être examiné avant d'intégrer un candidat au comparateur.
