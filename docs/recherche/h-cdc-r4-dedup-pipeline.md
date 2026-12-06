# H-CDC-R4 — pipeline dédupliquant avant compression

## Résultats précédents
#110 CI 47658190678 : benchmarks Linux et Windows réussis,
56 configurations et 37 tests Python par OS. R4 avec quatre
workers dépasse le pipeline FastCDC de même configuration sur
les sept catégories dans cette exécution. Linux R4 1/4 workers
(Mio/s) : low4 178,56/387,51 ; random 1230,20/1743,25 ;
mixed 1396,81/1879,16. Toutes les occurrences compressées,
fixtures répétées, tailles différentes, cache chaud. Ce ne sont
pas des débits de pack. Deux écarts rustfmt corrigés dans 35eb293 ;
nouvelle CI nécessaire.

## Nouveau banc
Sept groupes de huit fichiers originaux du corpus CDC : deux
graines et quatre versions, sans répétition artificielle d'un
fichier. Le découpage est réinitialisé à chaque fichier et
l'index de déduplication est partagé dans le groupe. Identité
vault_core::merkle::chunk_id (comme le writer), déduplication
avant compression. Assignation u32 à première occurrence,
compression Zstd niveau 3 uniquement pour chunks uniques,
restitution dans l'ordre des identifiants. Mode 0 worker :
compression directe, puis 1/2/4 workers avec deux tâches par
worker et barrière de lot. Les doublons d'une tâche encore
en vol réutilisent déjà son identifiant, sans recompression.
Comparaison exacte des digests du payload, des recettes et
de l'index entre nombres de workers, à algorithme constant.

Écriture réelle dans deux fichiers temporaires (payload et
recettes u32), index en mémoire ; flush BufWriter, sans fsync,
sans en-tête, table fichiers, Merkle d'archive ni parité.
Le coût d'ouverture, d'écriture et de suppression des fichiers
temporaires est compris dans les durées ; cache OS non contrôlé.
Validation hors mesure : relecture des recettes et frames,
décompression, vérification des ChunkId et BLAKE3 de chaque
fichier. Pas une archive TholosVault ni une mesure de durabilité.
L'index de déduplication et les records croissent avec les chunks
uniques ; seules les tâches en vol sont bornées. Pas de RSS.
Politique de collision identique au writer (hash), avec contrôle
supplémentaire de longueur ; pas de comparaison bytewise sur
chaque hit. Replay détecte une incohérence sur corpus testé.

56 configurations, trois répétitions, médiane calculée
indépendamment ; ordre fixe des méthodes, biais potentiel,
aucun flush cache. Les deux algorithmes ont des granularités
différentes ; rapporter références, chunks et octets uniques,
payload compressé, débit et part de doublons. Comparer les
coûts à granularité contrôlée avant promotion.
Tests Rust vide et fichiers dupliqués ; vérificateur indépendant
avec tests négatifs. Aucun résultat natif avant CI. Branche
empilée sur #110. Pas de changement du format ou de vault-core.

Suite : comparer le packer réel et le pipeline expérimental,
mesurer RSS/latences, remplacer la barrière par une fenêtre
glissante si justifiée, tester des corpus réels et contrôles
de granularité. Ne pas adopter sur la seule foi du débit.
