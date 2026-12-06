# H-CDC-R4 — qualification sur archives complètes

#110 fusionnée après CI 47704237452 (7 jobs). #111, CI 47704365719 :
56 configurations dédupliquantes validées sur chaque OS. Payload
FastCDC/R4 en octets : zero 387/387 ; constant 387/387 ; period17
1464/1299 ; period4096 66718/63273 ; low4 1240041/1201041 ;
random 4623432/3215540 ; mixed 1943933/1890991. Réduction cumulée
19,088 % du payload, pas taille d'archive ; tailles moyennes différentes.
Low4 quatre workers Linux 542,06/408,51 Mio/s. Formatage corrigé
404bb65, nouvelle CI requise.

## Méthode

Réutiliser le writer existant, sans réimplémenter le format ni
changer sa politique de déduplication. Point d'injection explicitement
opt-in (experimental-chunker, feature bench experimental-archive),
absent par défaut ; aucune option CLI de production. Le chemin
pack_dir conserve split_reader FastCDC ; refactorisation commune
du parcours des chunks, à qualifier par les tests existants.
Le hook expérimental vérifie couverture en longueur, min hors EOF,
max, absence de chunk vide. Le scanner est une fonction de confiance :
cette validation ne prouve pas l'égalité des octets lus ; le banc
relit chaque archive et compare chaque fichier à son BLAKE3 original.
Aucune diffusion d'archive expérimentale. Le profil de format v1
ne distingue pas les algorithmes ; pas de décision de format ni
de migration. Les racines sont susceptibles de différer entre
FastCDC et R4 puisque les frontières diffèrent.

Même writer séquentiel, même niveau Zstd 3, mêmes noms et contenus,
parité 0 et 5 %, même profil 64/128/256 Kio. Sept groupes de huit
fichiers du corpus CDC, plus les vrais fichiers sources du cœur
sur le checkout CI (corpus petit et non représentatif du marché).
Trois répétitions par configuration, ordre alterné des algorithmes,
mesure pack uniquement, relecture complète et verify hors chrono.
Contrôle déterminisme exact archive et racine par répétition,
comptabilité payload/métadonnées/parité et vérification indépendante.
32 configurations et 96 constructions par OS prévues. Pas de
comparaison du pipeline parallèle à ce stade : isoler le chunker.
Pas de fsync ajouté, mesure cache OS non contrôlé ; pas RSS,
pas de preuve de résistance à la corruption spécifique à R4.
L'inventaire et la relecture du banc allouent les petits fichiers
et archives : pas de revendication mémoire bornée du banc entier.
Aucun résultat natif avant CI.

Suite : comparer les tailles complètes, contrôler la granularité
(5 %), corpus réels volumineux et versionnés distincts du train,
mesures mémoire et débit dédiées, qualification réparation et
lecture partielle. Avant adoption, ADR TV-RD-030 et décision
explicite sur l'identifiant du profil. Ne pas changer le moteur
de production par défaut.

Tests de la feature explicitement exécutés dans le job de banc :
roundtrip complet et conservation de l'archive précédente en cas
de scanner vide ou couverture incomplète. Les résultats restent
à obtenir en CI ; la feature n'est pas activée par défaut.
