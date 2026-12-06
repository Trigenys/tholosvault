# H-CDC-R4 — premier corpus réel interversion

## Résultat négatif #113

#112 et #113 fusionnées après 14 jobs verts (CI 47712906303 et
47713026182). #113 : 48 tests Python et 42 configurations par OS.
Seules zero et constant sont comparables à 5 % train et holdout.
Écarts holdout p17 6,06 %, p4096 9,09 %, low4 8,33 %, random 15,38 %,
mixed 12,5 %. À granularité comparable, tailles égales pour zero
et constant ; gains de débit Linux 17,1–17,2 %, Windows 23,7–25,0 %.
Les cinq autres résultats non comparables sont conservés : le
mixed régresse de 0,92 % en taille vs FastCDC calibré. Pas de
preuve d'avantage intrinsèque de déduplication. Ne pas assouplir
le seuil a posteriori.

## Corpus réel, première tranche

Dépôt public https://github.com/sqlite/sqlite ; historique officiel
https://sqlite.org/chronology.html. Commits de versions vérifiés
avant création du banc par l'API GitHub :

- train 3.45.0 f352e0a9cf3697c2bdb790705998121aa517fe36 (2024-01-15)
- train 3.45.1 189e44dfecdc7868bb860dfb5d98eab371318c37 (2024-01-30)
- holdout 3.49.0 659bafd05dee789298074283ce857e27e65ef675 (2025-02-06)
- holdout 3.49.1 3cd92ce875fd4e5601e535c35fef33494a6684e3 (2025-02-18)

Aucune exécution de ces anciennes versions. Matérialisation par
git fetch de commits exacts et git archive TAR non compressé,
préfixe identique sqlite/. Deux périodes distinctes, mais code
partagé entre versions : pas d'indépendance statistique absolue.
Représentation réaliste de snapshots de sources empaquetées,
pas d'un dump ou d'une base SQLite, ni d'une VM ou d'un média.
SHA256 de chaque TAR, BLAKE3 et nombre de chunks R4, taille, commit
Git et version de Git enregistrés. Limites de 8 à 256 Mio par TAR ;
taille exacte à mesurer en CI. Les octets de git archive peuvent
dépendre de Git et attributs d'export ; comparer les hash entre OS
avant de regrouper les résultats. Pas de redistribution des TAR.

## Protocole avant exécution

R4 figé. Même grille FastCDC avg 64..256 Kio par 8 Kio, min/max
64/256 Kio. Calibration sur les deux versions train seulement,
par nombre de chunks lu en flux. Sélection sur seul écart de
moyenne, tie avg minimal, pas d'ajustement après holdout.
Même writer, FastCDC défaut/calibré/R4, parité 0/5 %, niveau 3,
trois répétitions tournantes : 6 configurations et 18 constructions
par OS. Vérification du lecteur, BLAKE3 de chaque TAR, déterminisme
des archives, comptabilité des sections. Le vérificateur indépendant
recalcule le choix, contrôle provenance SHA256 et couverture R4 ;
critère comparabilité 5 % train ET holdout. Si échec, conserver
résultats non conclusifs. L'inventaire et l'inspection du banc
allouent les TAR et archives ; pas RSS ni test de mémoire bornée
du banc complet. Cache OS non contrôlé ; pas de fsync ajouté.
CI étendue de 20 à 30 minutes pour le job bench, pas de nouveau
workflow ou service. Téléchargement externe nécessaire ; échec
réseau explicite, pas de substitution synthétique. Aucun résultat
natif avant CI.

Suite : comparer à granularité contrôlée sur corpus plus longs,
bases réelles, images VM, multimédia et 3D ; mesurer RSS par
processus et perf à froid, puis décider sur preuves. Pas de
changement de production ni de paramètres R4.
