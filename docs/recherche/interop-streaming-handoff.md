# Retour d'expérience — admission de packs et streaming natif

Date : 2026-12-04. Qualification laboratoire, non contractuelle. Profil du lecteur `vault-core` épinglé à `6c4a09d8e80ec97e1213580bc2ca4af60d2c8682`. Ce retour ne modifie ni le format v1 ni le programme R&D en cours.

## Acquis upstream
PR #39 (tables et allocations bornées), #74 (une frame Zstd bornée), #77 (SnapshotArchive, validation Merkle incrémentale), #82 (descripteur interprocessus Python/Rust testé Ubuntu et Windows), #84 (README). Ces PR sont intégrées. Les applications consommatrices gardent la responsabilité de la signature, de l'identité SHA-256 physique, du manifeste, de la publication et de la reprise.

## Expérience consommateur
Le consommateur interne a qualifié un import signé via un snapshot et trois transports natifs : ouverture par objet, batch avec fichier intermédiaire, flux unidirectionnel sans spool complet. Le protocole expérimental VLB1 (inventaire exact, octets concaténés) n'est pas une ABI publique ; le décodeur ne crée aucun fichier à partir des chemins de l'archive. SHA-256 et taille contrôlés indépendamment par l'appelant, staging privé avant publication. Le streaming réutilise le même lecteur ; le pipe impose une contre-pression, un watchdog et le code de sortie/EOF sont contrôlés. Le transport appartient à l'adaptateur consommateur, pas à un nouveau parseur dans vault-core.

## Résultats descriptifs release
Sept corpus (cinq synthétiques, deux GLB réels CC0 Microsoft), quatre chemins (ZIP32 / Tholos par objet / batch / streaming), douze répétitions par combinaison, Windows et Ubuntu, 672 observations de staging. Parité désactivée, niveaux numériques 6 (coûts codecs non équivalents), cache système non contrôlé ; pré-fusion CI consommateur 9/9. Aucun résultat de production ou de matériel scolaire.

- Taille sur données à régions partagées : 2 361 339 octets ZIP32 vs 1 509 834 Tholos, soit -36,06 %.
- Compressible : 5 967 vs 2 490 octets, -58,27 %. Haute entropie et petits objets : léger surcoût Tholos.
- Streaming : médiane inférieure au transport par objet dans 14/14 conditions. Petits objets : Ubuntu 72,26 → 17,71 ms ; Windows 531,39 → 239,09 ms. GLB texturés réels : taille Tholos légèrement supérieure à ZIP, mais médiane streaming inférieure à ZIP dans les quatre conditions.
- Le streaming supprime la copie intermédiaire intégrale par conception. RSS arbre échantillonné et octets logiques ne sont pas un pic mémoire atomique ni un pic d'allocation physique. Les timings d'import signé du mode streaming restent à qualifier. Les résultats d'un runner ne sont pas généralisables à une machine cible.

## Reprise autonome de la R&D
Poursuivre les chantiers TholosCDC, TholosRepair, TholosStream, TholosCompress et TholosFS dans leurs branches propres. Les acquis ci-dessus restent réutilisables ; pas de dépendance à la livraison du consommateur. Priorités de recherche compatibles avec le backlog : mesurer coût d'ouverture/table, I/O et mémoire sur profils représentatifs ; qualification des ressources réelles ; parité et corruption ; fuzzing instrumenté ; stabilité du contrat. Ne pas imposer VLB1 comme protocole public sans ADR et preuves. Le consommateur continue avec son format de référence ZIP32, port agnostique et activation Tholos suspendue. Aucun changement de roadmap R&D, aucun ticket clôturé. Les résultats détaillés et le code applicatif restent dans le dépôt interne du consommateur.
