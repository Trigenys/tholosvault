# H-CDC-R4 — segmentation en flux à mémoire bornée

## État de départ

#106 fusionnée (CI 47647160701, cinq jobs concernés réussis).
#107 CI 47647382341 : 33 tests Python et 77 agrégats sur chaque OS,
frontières R4 optimisé identiques au témoin. Low4 Linux 504,005 ->
1152,277 Mio/s, Windows 326,681 -> 1186,556 Mio/s, soit 2,29x et
3,63x. FastCDC 3198,69 et 3292,32 Mio/s sur ces mêmes runners :
R4 reste plus lent sur low4. Autres catégories : R4 optimisé plus
rapide que FastCDC dans cette exécution. Benchmarks en mémoire et
tailles empiriques différentes ; pas de débit de pack complet.
Écart rustfmt #107 corrigé de68a54, nouvelle CI à confirmer.

## Invariant de flux

R4 distingue le cas reste <= max (EOF absorbé si aucune ancre)
du cas reste > max (repli par période/empreinte secondaire/rang).
Un lecteur ne peut pas décider à exactement max octets sans
connaître l'existence de l'octet suivant. La fenêtre de décision
est donc min(reste, max+1), sauf que reste<=max exige EOF observé.
Tous les scores, recherches et replis lisent au plus max octets
utiles ; l'octet supplémentaire permet uniquement de distinguer
les deux cas. SIMD peut charger des octets supplémentaires pour
un lot, mais ses scores utiles sont identiques au scalaire. Le
chemin streaming accéléré utilise R4 optimisé ; le chemin scalaire
utilise R4 de référence. Si les décisions sont égales pour une
fenêtre, l'induction sur les frontières donne l'égalité de toutes
les frontières, quelle que soit la fragmentation des lectures.

Une allocation réutilisable de 2*(max+1), tampon coulissant,
compactage uniquement lorsque l'espace terminal est épuisé.
Au profil 64/128/256 Kio : 524290 octets de tampon logique
(512 Kio + 2 octets), hors allocator, pile, source et callback.
Capacité effective Vec et pic d'octets vivants rapportés ; pas
RSS. Limite volontaire max<=16 Mio dans ce banc. Les offsets
de sortie sont u64 avec addition vérifiée. Le callback emprunte
une tranche ; aucune allocation par chunk dans le lecteur.
Le banc conserve les frontières pour vérification, mais un
consommateur peut traiter et libérer chaque chunk immédiatement.
Read synchrone, Interrupted relancé, 0 signifie EOF selon le
contrat du lecteur ; autres erreurs et erreurs callback propagées.
Un résultat partiel n'est pas une archive validée : le consommateur
doit annuler son opération en cas d'erreur. Pas d'API production.

## Exécution locale et qualification Rust

python bench/tools/stream_model_probe.py : 132784 comparaisons
réellement exécutées localement, modèle de tampon coulissant
indépendant avec règle EOF-sensitive de R1, mots binaires de
longueur 0..12, tailles de lecture/limites/seuils variés et cas
aux jonctions. Ce n'est pas une exécution de R4 Rust.

Tests Rust ajoutés : 528 comparaisons sur tailles proches de EOF
et lectures 1/7/255/256/257/4096, propagation d'erreur de lecture,
Interrupted et erreur de callback ; source générée de 64 Mio+17,
sans allocation du fichier entier, 257 chunks attendus.
CI --ranked : 56 fichiers, 9 lectures par fichier (4 tailles
de lectures avec chacune des deux implémentations sur tranche,
plus vrai File accéléré à 65536). 504 comparaisons prévues.
Comparaison des octets exacts et frontières au découpage en
mémoire, BLAKE3 incrémental, stats de tampon et copies.
Vérificateur Python indépendant : couverture, présence des
9 configurations, identité des frontières et BLAKE3.
Ne pas annoncer de résultat Rust avant CI. Pas de test multi-Tio,
pas de benchmark débit streaming ni RSS réel. Prochaine étape :
comparaison avec split_reader de production, mesures disque/mémoire
et débit, gros flux, puis pipeline multithread et qualification
à granularité comparable. Empilée sur #107. Aucun changement de
vault-core ni du format de production.
