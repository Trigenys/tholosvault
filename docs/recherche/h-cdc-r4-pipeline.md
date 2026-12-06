# H-CDC-R4 — streaming et pipeline parallèle

## Validation précédente

#107 CI 47656632110, cinq jobs concernés réussis, fusionnée.
#109 CI 47656813337, sept jobs verts, fusionnée. Chaque OS :
504 comparaisons de flux, 528482304 octets, pic de données
vivantes 524290 octets, 70301178 octets copiés par compactage
sur l'ensemble des essais. Frontières et BLAKE3 identiques.
Aucun test multi-Tio ; le pic de tampon n'est pas le RSS.

## Banc natif distinct

Deux sources de segmentation : split_reader FastCDC de production,
et ranked_stream R4 optimisé. Lecture File, profil 64/128/256 Kio.
Le mode 0 workers mesure uniquement segmentation, ouverture fichier,
comptage et hash des frontières. Les modes 1/2/4 workers réalisent
la même segmentation suivie de BLAKE3 et zstd::bulk::compress niveau
3, sur chaque occurrence. Le packer réel déduplique avant de
compresser les chunks uniques ; ce banc ne fait ni déduplication,
ni index d'archive, ni parité, ni écriture de payload. Digest
ordonné des offsets, longueurs, BLAKE3 et frames ; contrôle exact
du digest entre nombres de workers, reconstruction via Zstd et
BLAKE3 de tout le fichier avant mesures. La validation décompresse
hors chronométrage. Les essais chronométrés incluent ouverture,
allocations, thread spawn/join, transfert et digest des frames.
Ce n'est pas une accélération de la segmentation elle-même.

Workers persistants par exécution, deux tâches par worker,
barrière de lot de 2*w, émission ordonnée. Deux canaux bornés
de capacité deux par worker ; au plus deux tâches et deux
réponses par worker dans un lot, pas de cycle d'attente en
fonctionnement normal. Les canaux sont détruits si une erreur
est propagée. Pas de garantie de reprise après panic. Les chunks
empruntés sont copiés pour les workers ; plafond des données
brutes en vol = 2*w*max (hors tampon du lecteur, frames,
allocations internes Zstd, structures de threads). Pour 4 workers
et max 256 Kio : 2 Mio de données brutes en vol, 512 Kio +2
pour le tampon R4 ; pas RSS ni borne totale de processus.
La mémoire interne de compression et les frames doivent encore
être instrumentées. Barrière de lot volontaire, amélioration
ultérieure possible par fenêtre glissante de réordonnancement.

Sept fixtures 16 Mio, répétition 16 fois du fichier base 1 Mio
seed 11 de chaque catégorie ; fichiers synthétiques, répétition
artificielle et cache chaud, aucun flush. Prévalidation complète
des huit configurations par corpus ; trois mesures, ordre
tournant. 56 configurations, 168 mesures par OS prévues.
Échantillons bruts et digest source dans rapport, vérification
Python indépendante. Mesure des débits par médiane de lot, zéro
conservé et débit non résolu si médiane nulle. Pas de p95/p99
de requêtes ni de RSS. Ne pas généraliser à une machine multi-cœur
dédiée : parallélisme disponible déclaré, CI partagée.
Tests Rust sur vide, 524289 octets constants et périodiques :
égalité des frames, reconstruction et limites de tâches.
Aucun chiffre de débit natif avant CI.

## Suite

Qualifier le coût de copie, la concurrence et les latences sur
corpus longs réels ; comparer une fenêtre glissante bornée au
lot ; mesurer un pipeline dédupliquant avant compression et
intégrant l'écriture ordonnée réelle. Évaluer les tailles
empiriques comparables et le déficit low4. Aucune modification
du format ni du moteur de production.
