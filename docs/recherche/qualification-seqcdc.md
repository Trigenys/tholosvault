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

## Intégration expérimentale au comparateur

La CI du commit be5e9ae a effectivement compilé les méthodes C++ épinglées
et la bibliothèque Rust amont. Les deux vecteurs de divergence ont été
confirmés. Les moyennes holdout publiées dans les logs sont 16152,646983
octets (16 Kio) et 135300,129032 octets (128 Kio), dans la tolérance 5 %.

Un candidat scalaire Rust spécifique au banc reprend la sémantique
croissante de SeqCDC décrite dans la publication et vérifiée contre
le code C++ Apache-2.0 de DedupBench. Il n'est pas le port MIT évalué
plus haut. Le profil de 128 Kio sélectionné est min 65536, max 262144,
seuil 7, déclencheur 100, saut 128. Le comparateur chronomètre trois
candidats avec le même protocole et exporte les frontières et métriques
sur le même corpus. Le vérificateur Ubuntu exige le profil sélectionné
par calibration et l'égalité de toutes les frontières de 56 fichiers
avec le pilote C++ original. Windows exécute le candidat et les tests,
mais ne compile pas le pilote C++ amont dans cette CI. Aucun classement
de débit avant qualification de ces mesures ; pas de SIMD ni modification
du format ou du moteur de production.
