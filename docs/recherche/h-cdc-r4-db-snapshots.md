# R4 — sauvegardes SQLite sur données publiques

#114 Linux, CI 47716741375 : 449822720 octets TAR, archive calibrée
22797660 contre R4 22655151 octets (-0,6251 %), 625,62 contre
625,52 Mio/s ; écarts train 6,58 %, holdout 6,59 %, non comparables.
Rustfmt corrigé b903896, Windows et CI finale à confirmer.

Corpus OWID CO2 : https://github.com/owid/co2-data, données compilées
par Our World in Data et sources décrites dans leur codebook.
Révisions CSV train c67340b1f482f61b3c342a191ff4c6ecfc065266
(2024-11-22), holdout a499dd34c1372468f2335a370c5dd13cc3a72d90
(2025-12-04), pins vérifiés avant le banc. Télécharger uniquement
le CSV, pas de redistribution. Respect des licences des sources.
Importer chaque ligne réelle sous forme JSON dans une table SQLite
avec index country/year, page 4096. Sauvegarde SQLite backup avant
et après transaction artificielle de revue id modulo 97, insertion
d'un audit pour chaque ligne revue. Valeurs scientifiques inchangées.
Deux snapshots train et deux holdout ; données historiques communes,
pas indépendance absolue. Charge construite, pas sauvegardes de
production authentiques, pas de WAL ni de workload concurrent.
SHA256 CSV et DB, version SQLite, nombre de lignes et modifications
enregistrés. Integrity check, nombre de lignes, review, hashes.
CSV plafonné à 128 Mio ; DB 1..512 Mio (budget expérimental distinct).
Taille de chaque snapshot journalisée avant validation. Échec explicite
si hors bornes ou réseau absent. Le plafond DB est provisoire ;
la CI doit confirmer les tailles effectives.

Même grille FastCDC et R4 figé, même writer et parité, trois
répétitions, 18 constructions par OS prévues. Critère 5 % train et
holdout inchangé ; échec conservé. Vérification BLAKE3 des
snapshots reconstruits, déterminisme et comptabilité. Pas de RSS,
ni résultats natifs avant CI. Les versions SQLite/Python peuvent
produire des DB différentes entre OS ; comparer les SHA256.
Aucun changement moteur production. Empilée sur #114.
