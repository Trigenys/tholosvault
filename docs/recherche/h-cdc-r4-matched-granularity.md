# H-CDC-R4 — contrôle de granularité

#111 fusionnée, CI 47710414238 (7 jobs). #112 CI 47710657907 :
32 configurations d'archives par OS, 45 tests Python et deux tests
de feature réussis. Formatage corrigé c5239dd. Parité 5 % :
random 4877232 / 3390216 octets (FastCDC/R4), low4 1314165 /
1270833, period17 12880/12551, period4096 77666/74065, mixed
2051217/1998551 ; zero et constant 10127 chacun ; sources cœur
64519 chacun. R4 ne gagne rien sur les petits fichiers sources.
Moyennes différentes : pas d'avantage causal établi.

## Protocole préenregistré avant exécution

R4 optimisé figé (64/128/256 Kio, seuils et replis inchangés).
FastCDC de production et FastCDC calibré : mêmes min/max 64/256
Kio ; grille avg 64..256 Kio par 8 Kio, 25 valeurs. Deux graines
de calibration 61301/61302 et deux graines de holdout 61311/61312,
2 Mio par base, quatre versions par graine, sept catégories.
112 fichiers générés ; calibration sur 56 et holdout sur 56.
Aucune graine de cette grille utilisée pour choisir R4. Pour les
constantes et motifs périodiques, les graines peuvent générer
des contenus identiques ou des éditions sans effet : indépendance
de contenu non garantie, intersections de hash rapportées.
Sélection par écart absolu des moyennes (nombre R4 / nombre
FastCDC - 1, mêmes octets), tie avg minimal. Ni débit ni
compression ni réutilisation ne servent à sélectionner. Aucun
ajustement après observation du holdout. Même bornes, mais
distributions, variance et tails peuvent rester différentes.

Sur holdout : même writer, trois profils (FastCDC par défaut,
FastCDC calibré, R4), parité 0/5 %, niveau Zstd3, trois répétitions
avec rotation des méthodes. 42 configurations, 126 archives
construites par OS prévues. Relecture, BLAKE3, déterminisme et
comptabilité complète via le banc existant. Vérificateur indépendant
recalcule le choix et l'écart de taille train/holdout. Une catégorie
n'est comparable que si les deux écarts absolus sont <=5 %
(relatifs à R4). Échec de calibration conservé comme résultat
non concluant, pas de masquage ni de réoptimisation holdout.
Les comparaisons par défaut demeurent visibles sur le même corpus.
Rapport des tailles, débit et nombre de références. Pas de preuve
de supériorité générale : corpus synthétique, CI partagée, cache
non contrôlé, échantillons limités, pas de RSS. Ne pas extrapoler
aux données réelles ni adopter R4 avant qualification indépendante.
Empilée sur #112 ; aucun changement supplémentaire au writer,
aucune activation de production.
