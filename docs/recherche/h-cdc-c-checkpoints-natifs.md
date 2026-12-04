# H-CDC-C — comparaison native de positions et checkpoints

## Sources et décision

- Khuong et Morin, Array Layouts for Comparison-Based Searching : https://arxiv.org/abs/1509.05053 ; organisation mémoire, cache et recherche dichotomique.
- Sux, implémentation Rust existante : https://docs.rs/sux/latest/sux/dict/elias_fano/ ; référence EF à intégrer seulement après vérification licence/MSRV et dépendances.
- WebGraph : https://docs.rs/swh-graph/latest/swh_graph/index.html ; coût des accès EF et dépendance au matériel.

PR #102 fusionnée : CI 47409900084, sept jobs verts. Ubuntu : 29 tests Python, 768 pages Zstd dont 493 sélectionnées face au brut. Sur les recettes exportées réellement, les huit modes et le neuvième donnent exactement les mêmes tailles de payload : CDC 509/509 octets (299 références), sources cœur 75/75 (15 références). Ne pas intégrer Zstd supplémentaire sur cette seule base.

## Banc natif

Le lecteur existant construit ChunkStarts, tableau des débuts u64 et base par fichier. Le step=1 reproduit partition_point sur ces débuts (recherche de position et début, pas mesure de read_range_into). Les autres pas 16/32/64/128/256 effectuent une dichotomie sur les checkpoints puis un scan des références vers ChunkEntry.len, sans tableau de longueurs pré-déplié. Index et données partagés immuables. La référence réelle Archive::chunk_span est utilisée pour la validation des plages (zéro, 1, 4096, usize::MAX, frontières, EOF) après pack_dir et verify. On ne prétend pas mesurer directement la latence du lecteur complet.

Quatre distributions synthétiques (constante, uniforme, mixte, atypique), deux tailles 65536 et 1048576 occurrences, table unique de 16384 ChunkEntry, références pseudo-aléatoires. La fixture est un modèle de métadonnées, pas une archive contenant ces octets : hashes/offsets inutilisés. Graines fixes. Trois traces : uniforme en octets, uniforme en indices avec offset local, positions croissantes. 4096 requêtes, 3 répétitions, ordre des méthodes tournant. Prévalidation sur début/fin de chaque chunk et plages pour 65536 références ; une référence sur 16 à 1048576 (stride déterministe), puis validation complète des traces de mesure. Échauffement avant chaque lot. Comparaison exacte des résultats, collecte brute des latences individuelles (Instant, black_box, coût du timer inclus, échantillons timer séparés) et des temps par lot. p50/p95/p99 nearest-rank recalculés indépendamment. Construction mesurée trois fois, allocation de buffer = capacité Vec x 8, pas RSS ni coûts de table partagée/base de fichiers. Cache chaud, aucune garantie de cache froid, pas de pinning CPU, CI partagée ; résultats à interpréter comme exploratoires. Profil outliers : biais des accès uniformes en octets explicité.

La taille théorique du buffer est 8*ceil(n/step) octets (hors capacité réelle et objet Vec), soit 524288 octets pour 65536 positions et 2048 pour step=256. Les données ne sont pas encore des résultats de performance : la compilation Rust et les mesures sont à effectuer par CI.

## Critères et suite

Aucune adoption automatique. Examiner le front de Pareto mémoire/p95/p99/temps de construction par trace, pas une moyenne globale masquant les cas atypiques. Tester ensuite des charges de lecture réelles, cache froid contrôlé, RSS, effet sur read_range_into et concurrence, ainsi que l'EF natif existant. Ne pas modifier le format, les racines ni le lecteur en production. L'index de checkpoints reste une hypothèse de stockage auxiliaire.
