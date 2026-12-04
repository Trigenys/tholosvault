# H-CDC-C — Tholos Reference Grammar, comparaison par pages

## Antériorités et correction de référence

- Meister et al., File Recipe Compression in Data Deduplication Systems, FAST 2013 : https://www.usenix.org/conference/fast13/technical-sessions/presentation/meister
- Apache Parquet, dictionnaire et RLE/bit-packing : https://parquet.apache.org/docs/file-format/data-pages/encodings/
- Bille et al., Random Access to Grammar-Compressed Strings and Trees : https://doi.org/10.1137/130936889
- Ganardi, Jeż, Lohrey, Balancing Straight-Line Programs : https://arxiv.org/abs/1902.03568
- ICALP 2026, compromis accès et espace : https://doi.org/10.4230/LIPIcs.ICALP.2026.86

La compression des recettes est une antériorité directe. Le format v1 hérite de v0 : docs/format/spec-v0.md, table fichiers, indices u32 par occurrence (4 octets), index unique 48 octets par chunk, table de hachage distincte. La référence à 36 octets/occurrence de l'expérience Virtual Runs était hypothétique et ne correspond pas au format. Ne pas extrapoler ses gains à TholosVault. L'objet de cette étude est uniquement la séquence ordonnée d'indices, sans modifier les ChunkId, les racines ni le format.

## Pilote

Pages de 256 références ; choix du plus court encodage parmi brut, période entière de page, RLE, dictionnaire trié local et bit-packing. En-tête 12 octets, répertoire u32 de P+1 offsets, un tag par page. Accès par numéro de référence : lecture et décodage d'au plus une page après ouverture du répertoire. Pas accès par offset d'octet de fichier : longueurs de chunks variables non traitées. Le répertoire est chargé en mémoire ; pas de benchmark RSS/latence. Pas de grammaire récursive, pas de sécurité de production, pas de validation d'indices contre un index réel. La sélection garantit payload <= brut+tag ; surcoût total maximal 16+5P octets. Pas de gain garanti sur les séquences incompressibles.

## Mesures locales

python -m unittest -v test_verify_references : 3 tests, 9840 mots ternaires (longueur 1..8), 3000 accès aléatoires sur 6 listes synthétiques de 16384 références, reconstruction intégrale, troncatures et modes invalides. Graines 61100. Python, aucun benchmark Rust. Chaque liste brute = 65536 octets. Les listes random_u32 ne sont pas un index réel ; elles testent l'incompressibilité.

| Corpus | Pilote paginé | Zstd global | Zstd paginé + fallback brut | Oracle hybride |
|---|---:|---:|---:|---:|
| Constant | 720 | 22 | 1680 | 720 |
| Période 17 | 4816 | 66 | 4496 | 4496 |
| Runs de 64 | 1872 | 514 | 2256 | 1872 |
| Alphabet 16 | 12752 | 13656 | 18900 | 12752 |
| Séquentiel | 65872 | 39057 | 41200 | 41200 |
| Aléatoire u32 | 65872 | 65546 | 65872 | 65872 |

libzstd système 1.5.7 niveau 3. Zstd global sans répertoire : référence de taille, pas d'accès aléatoire comparable. Référence paginée : même en-tête, répertoire, tags, taille 256 ; mesures de payload réelles, assemblage du conteneur Zstd calculé, non implémenté. Oracle hybride prend min des tailles observées par page ; il ne possède pas encore de décodeur Zstd et ne constitue pas un résultat de débit. Les 65872 octets incluent les 336 octets de surcoût maximal sur 64 pages. L'ordre des indices et les valeurs restent exactement identiques à la liste originale.

## Décision

Ne pas développer immédiatement un Re-Pair récursif : établir d'abord l'intérêt réel face à un conteneur simple à pages Zstd/brut/dictionnaire/RLE, et à l'encodage delta/intervalle pour les indices séquentiels. Comparer les recettes effectivement générées par FastCDC et le packer de production (corpus réels et synthétiques), coût complet du répertoire, index, contrôle d'intégrité et longueur cumulée. Tester l'accès par offset d'octet, latences froid/chaud, RSS et construction. Le prototype mesure seulement des listes synthétiques au format u32 ; aucune archive réelle lue. Un fallback global brut doit être étudié pour éliminer l'expansion, avec coût de signalisation explicite. Aucun changement de format ni nouveauté revendiquée.
