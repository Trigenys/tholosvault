# Références scalaires à extrema — TV-RD-005

## État de l'art

- [DedupBench, sources épinglées](https://github.com/UWASL/dedup-bench/tree/8e2697cbf6332ac5da6dc615bfab82a720e820e4) : harnais académique.
- [VectorCDC, arXiv:2508.05797](https://arxiv.org/abs/2508.05797) : accélération des variantes AE, RAM et MAXP.
- [Benchmarking CDC, arXiv:2610.13704](https://arxiv.org/abs/2610.13704) : prépublication, calibration corrigée des horizons AE/RAM ; comparaison séparée des techniques de normalisation et des algorithmes.

La formule historique AE h = cible/(e-1) ignore l'alphabet discret
de 256 valeurs. Pour les grandes cibles, h ≈ cible - 256 constitue
une approximation fondée sur la distribution du maximum, pas une
garantie sur des données arbitraires. Le commit DedupBench inspecté
utilise déjà cette correction pour AE et RAM. MAXP a une autre règle :
maximum local avec fenêtre à gauche et à droite, égalité autorisée
à gauche, mais pas à droite dans la référence examinée. Les limites
de taille, l'EOF et les comparaisons d'égalité font partie de la
sémantique à qualifier avant SIMD.

## Expérience indépendante

Le pilote extrait sans réécriture les trois méthodes scalaires du
checkout public Apache-2.0 déjà épinglé pour SeqCDC. Les appels
utilisent une classe minimale, sans I/O ni constructeur de la suite
universitaire. Deux compilations g++ avec char signé/non signé
vérifient les 14 vecteurs, dont EOF, constantes et égalités, et
les frontières des 56 fichiers. Aucune copie des sources amont n'est intégrée au dépôt.
Aucune modification de vault-core.

Deux cibles 16/128 Kio et plafond 2*cible. AE-Max, AE-Min et RAM
testent 6 horizons, dont ancienne formule et correction, sur les mêmes
3 flux pseudo-aléatoires de 4 Mio. MAXP utilise une grille de 32
horizons (128 à 4096) puis une recherche locale autour du meilleur,
pas sur la validation. Trois autres graines sont réservées au holdout,
distinctes des graines SeqCDC et du corpus pathologique. La sélection
minimise l'erreur relative sur la moyenne agrégée, puis l'horizon.
La tolérance de 5 % est prédéclarée ; un échec reste publié, pas caché.
Les distributions incluant EOF et excluant le dernier chunk sont
conservées.

La CI Ubuntu produit cdc-extrema.json avec les frontières, tailles,
réutilisation (SHA-256 + longueur pour les sept références) sur les
mêmes 56 fichiers, et les paramètres sélectionnés et preuves de calibration.
Le manifeste et rapport de comparaison sont liés par SHA-256 ; la
vérification BLAKE3 des entrées est effectuée par le harnais Rust avant
ce traitement. Aucune conclusion de débit : les pilotes C++ séparés
n'ont pas le même périmètre de chronométrage. Les quatre références
à extrema ont un plafond commun mais PAS un minimum artificiel commun,
contrairement à FastCDC et SeqCDC ; les chunks sous le minimum de la
production sont explicitement comptés. Comparer les moyennes
empiriques et le statut de calibration, ne pas classer la déduplication
sans tenir compte de cette différence. Les corpus réels et variantes
SIMD restent à qualifier. Le test d'EOF MAXP reflète l'implémentation
scalaire exacte, pas une définition universelle du maximum local.

Exécution après le harnais CDC et le checkout amont :
```sh
python bench/tools/seqcdc/qualify_extrema.py --cpp .rd-upstream/dedup-bench \
  --manifest bench/results/live-ci/cdc-corpus/cdc-v1/ci/manifest.json \
  --comparison bench/results/live-ci/cdc-comparison.json \
  --out bench/results/live-ci/cdc-extrema.json
```

## Résultats CI antérieurs à la résolution de conflit

Run 47333335403, Ubuntu : 14 vecteurs et 56 fichiers validés, accord char signé/non signé. Moyennes holdout (octets), cible 16 Kio : AE-Max 16341,44 ; AE-Min 16362,69 ; RAM 16341,44 ; MAXP 16644,06. Cible 128 Kio : AE-Max, AE-Min et RAM 131072 ; MAXP 129720,74. Huit calibrations dans la tolérance de 5 %. Aucune preuve de débit ou de conformité SIMD. Nouvelle CI après synchronisation de main.
