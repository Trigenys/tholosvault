# H-CDC-C — Tholos Virtual Runs : lecture virtuelle

## Antériorités horizontales et verticales

- Android sparse format : https://android.googlesource.com/platform/system/core/+/dc2153c913591fb8e1604416e9eccd4fd10b8d67/libsparse/sparse_format.h — FILL (motif 32 bits).
- QEMU QCOW2 : https://www.qemu.org/docs/master/system/images.html — clusters de zéros.
- HDF5 format : https://portal.hdfgroup.org/documentation/hdf5/latest/_f_m_t1.html — valeurs de remplissage pour données non initialisées.
- RFC 8878 : https://www.rfc-editor.org/rfc/rfc8878.html — bloc RLE à un octet.
- Bille et al. : https://doi.org/10.1137/130936889 — accès aléatoire sur grammaires compressées.
- ICALP 2026 : https://doi.org/10.4230/LIPIcs.ICALP.2026.86 — compromis accès/mémoire, également grammaires RLE.
- ESA 2026 : https://doi.org/10.4230/LIPIcs.ESA.2026.125 — accès sensible à la répétitivité locale.

Les représentations virtuelles de répétitions sont connues. Aucune revendication de nouveauté. Complément de #98, non changement de format.

## Modèle expérimental TVR1

Descripteur canonique de 14+p octets : magic 4, période 1, phase 1,
longueur LE u64, motif p (1..64). Le motif doit être primitif
et sa rotation lexicographiquement minimale. Longueur >=2p.
Le format de test n'est pas un format de production. Lecture bornée
à 1 Mio par appel, refus des plages hors limites ; valeur à i =
motif[(phase+i) mod p]. O(k+p) temps et mémoire temporaire pour k
octets demandés, indépendamment de la longueur logique. Le lecteur
ne détecte pas les régions périodiques ; il reçoit une description.
Le test de SHA-256 du contenu est en flux, O(longueur), non un
hash du descripteur. Un descripteur valide syntaxiquement peut
représenter un contenu faux : aucune confiance dans le descripteur
sans authentification. Ne pas substituer son identité à ChunkId,
ni affirmer qu'une vérification complète du contenu est sublinéaire.
Pas de BLAKE3 dans ce pilote Python, pas de hash complet du Tio.
Prévoir contrôle de taille/quotas global, preuve de contenu ou
manifestes authentifiés avant intégration. Le plafond de lecture
ne limite pas à lui seul un appel de hash sur une immense longueur.

## Mesures locales — 4 décembre 2026

python -m unittest -v test_verify_virtual_runs (depuis bench/tools).
3 tests réussis, 6922 plages exhaustives, 4000 lectures aléatoires
sur quatre régions virtuelles de 1 Tio, test près de u64::MAX,
oracle indépendant par modulo, rejet des troncatures et invalides.
Le test SHA-256 concerne les petites régions exhaustives.

python bench/tools/measure_virtual_runs.py (libzstd système 1.5.7).
4 régions synthétiques de 64 Mio, découpage fixe 128 Kio, 512
occurrences, déduplication exacte des octets, compression réelle
Zstd niveau 3 de chaque bloc unique. Référence modélisée :
payload Zstd + 36*occurrences + 48*blocs uniques. Les coûts de
références sont des hypothèses, pas les tailles du format v1.
Le descripteur ne comprend ni authentification, ni index global,
ni parité ; ne pas assimiler à une archive complète.

| Période | Descripteur octets | Blocs uniques | Payload Zstd octets | Référence modélisée octets |
|---:|---:|---:|---:|---:|
| 1 | 15 | 1 | 22 | 18502 |
| 4 | 18 | 1 | 24 | 18504 |
| 17 | 31 | 17 | 629 | 19877 |
| 63 | 77 | 63 | 5355 | 26811 |

1000 lectures aléatoires de 4096 octets (p63, 1 Tio, graine
61099) : pic tracemalloc 12585 octets ; allocation Python tracée,
pas RSS, pas mesure de latence. La référence à découpage fixe
peut elle-même compresser ses listes de références ; le bénéfice
d'index n'est pas prouvé par ce modèle. Zstd est déjà très efficace
sur ces données. Aucun gain FastCDC annoncé.

## Suite

Comparer l'encodage des séquences de ChunkId (RLE et périodes)
à la représentation des motifs d'octets, à coût complet et avec
identités BLAKE3 inchangées. Évaluer FastCDC réel + zstd, lectures
aléatoires et mises à jour sur corpus mixtes. Pour un objet virtualisé,
traiter l'intégrité, le coût de vérification et les quotas ; étudier
une alternative sans modification de format (sidecar optionnel,
reconstruction puis validation des ChunkId existants).
Aucune intégration avant preuves et ADR TV-RD-030.
