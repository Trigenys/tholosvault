# Antériorité brevets — candidat C1 (groupes de compression par similarité, parité alignée, ordre de démarrage)

Orientation liberté d'exploitation (FTO), **pas un avis juridique**. Statuts et dates d'expiration repris de Google Patents, qui les présente comme une « hypothèse, pas une conclusion juridique ». Recherche faite le 2026-12-04, limitée (une quinzaine de requêtes) : la liste n'est pas exhaustive.

Rappel C1 : (a) chunks CDC (FastCDC) identifiés par BLAKE3 ; (b) regroupement des chunks par similarité en groupes de compression zstd ; (c) identifiant par chunk conservé et accès aléatoire (lecture par plage HTTP, montage FUSE) ; (d) ordre déterministe (même entrée, même archive) ; (e) parité Reed-Solomon alignée sur les groupes ; (f) disposition ordonnée selon l'accès au démarrage.

## Q1 — Quels brevets et demandes sont les plus proches, et quel est leur statut ?

### Takeaway
La famille EMC/Dell de 2013 (Lu, Shilane, Wallace, Douglis, Lin) revendique le cœur de (b) : trier les chunks par sketch puis compresser ensemble les chunks similaires. Ses membres sont **actifs jusqu'en 2034 environ**. US11144507B2, de la même famille, ajoute le regroupement avec des chunks « accédés ensemble » et recoupe donc partiellement (f). Aucun document trouvé ne combine similarité, groupes de compression et parité alignée.

### Tableau des documents les plus proches

Légende vérification : **P** = page Google Patents ouverte et lue ; **S** = existence vue seulement dans un résultat de recherche (page de brevet listée, non ouverte) ; claims à revérifier.

| N° | Titre | Titulaire | Priorité | Statut (Google, best-effort) | Revendication clé (1 ligne) | Recouvrement C1 | Pourquoi | Vérif. |
|---|---|---|---|---|---|---|---|---|
| US9411815B1 | System and method for improving data compression in a deduplicated storage system | EMC Corp → EMC IP Holding Co LLC (Dell) | 2013-09-26 | Actif, expiration ajustée 2034-05-14 | Lire les IDs de chunks et les sketches dans les métadonnées, trier les entrées par sketch, grouper les chunks similaires, compresser chaque groupe pour que les similaires soient compressés côte à côte | **Élevé** pour (b), (c) partiel | Couvre le regroupement par similarité puis la compression par groupe, avec l'ID de chunk dans la structure triée. Ne revendique ni parité, ni ordre de démarrage, ni déterminisme explicite | P (claims lus) |
| US9367557B1 | System and method for improving data compression | EMC Corp → EMC IP Holding Co LLC | 2013-09-26 | Actif, expiration ajustée 2034-04-09 | (d'après la description, claims non lus) Découper un fichier en chunks, calculer des features ou super-features, réordonner par similarité, compresser, conserver une « recipe » entre ordre d'origine et ordre réordonné | **Élevé** pour (b), moyen pour (c) | « Migratory compression » au niveau fichier, avec une recipe pour reconstruire (proche d'un index chunk → position). Pas de parité ni d'ordre de démarrage | P (description seule) |
| US11144507B2 | System and method for balancing compression and read performance in a storage system | EMC IP Holding Co LLC | 2013-09-26 (continuation de 14/038,632) | Actif, expiration ajustée 2034-02-15 | (d'après le résumé) Identifier les chunks similaires par sketch, placer dans une zone un groupe similaire **avec des chunks non similaires susceptibles d'être lus ensemble**, puis compresser et stocker | **Élevé/moyen** pour (b) + (f) | Combine similarité et co-accès dans la composition du groupe, ce qui est conceptuellement voisin de (f). Le critère de C1 (ordre d'accès au démarrage, prefetch par plage) n'est pas visible dans le texte lu | P (résumé, claims non lus) |
| US9767154B1 | System and method for improving data compression of a storage system in an online manner | EMC (famille 2013) | non vérifié (vraisemblablement 2013) | non vérifié | Variante « en ligne » de la réorganisation par similarité | Moyen | Même famille technique, appliquée à l'ingestion | S |
| US10838990B1 | …improving data compression… using coarse and fine grained similarity | EMC (présumé) | non vérifié | non vérifié | Similarité à deux niveaux pour réorganiser avant compression | Moyen | Raffinement de (b) | S (listé dans « Similar documents » de US9411815) |
| US8751462B2 | Delta compression after identity deduplication | EMC (Shilane et al.) | dépôt 2008-11-14 (priorité non vérifiée) | Délivré 2014-06-10 ; expiration non vérifiée (≈ 2028 + ajustement éventuel) | Après déduplication exacte, encoder en delta les segments similaires (copies et insertions) | Moyen/faible | Similarité post-dédup, mais par delta-encodage et non par regroupement zstd. C1 n'utilise pas de delta explicite | S |
| EP2946295A1 | Grouping chunks of data into a compression region | Hewlett Packard (HPE) — Lillibridge, Tucek | 2013-04-30 | **Retiré (withdrawn)** | Regrouper des chunks dans une région de compression selon des « supplemental order information » (proximité dans un flux de backup, manifestes) | Moyen (art antérieur) ; risque faible côté EP | Regroupement par ordre ou co-occurrence plutôt que par similarité, proche de (f). L'EP est retiré ; une contrepartie US n'a pas été trouvée | P |
| US11403043B2 | Efficient data compression by grouping similar data within a data segment | Pure Storage (actuel : Everpure Inc.) | 2019-10-15 | Actif, expiration ajustée 2039-12-12 | (description) Inférer une propriété des blocs (texte, code x86…) et stocker ensemble les blocs de même propriété dans un segment pour mieux compresser | Moyen | Similarité par type de contenu (pas par sketch). Erasure coding/RAID présent dans la description du système, pas établi dans les claims | P (claims non lus) |
| US12475041B2 / US20220365875A1 | Efficient data storage by grouping similar data within a zone | Pure Storage | 2019-10-15 | non vérifié | Regroupement de données similaires par zone | Moyen | Même famille que US11403043 | S (cité par US9411815) |
| US9503127B2 (et US10484016) | Data deduplication with adaptive erasure code redundancy | Quantum Corp | 2014-07-09 | Actif, expiration ajustée 2035-02-15 | (description) Générer des symboles d'erasure code pour les chunks uniques selon une propriété (nombre de références, importance), avec un mode qui concatène les chunks en groupe avant encodage | Moyen pour (e) | Parité calculée sur des groupes de chunks dédupliqués, mais groupes non fondés sur la similarité ni sur des groupes de compression | P (claims non lus) |
| US12164477B2 (cont. US12487970B2) | Container-based erasure coding | Cohesity Inc | 2022-01-24 | Actif, expiration ajustée 2042-04-07 | Sélectionner des fichiers de chunks répliqués (âge, taille, dédup, localisation), les grouper dans un conteneur et générer des bandes de parité | Faible/moyen pour (e) | Parité par conteneur de chunk-files, sans lien avec la similarité ou la compression | P (claims non lus) |
| US11281389 | Method and system for inline deduplication using erasure coding | non vérifié (présumé Dell/EMC) | non vérifié | non vérifié | Générer la parité puis dédupliquer avant de répartir sur les nœuds | Faible | Parité + dédup, ordre inverse de C1 | S |
| US11451615 | Probabilistic per-file images preloading | non vérifié | non vérifié | non vérifié | Préchargement par fichier, selon la probabilité d'usage, pour les images de conteneur lazy-pull | Moyen/faible pour (f) | Prefetch au démarrage, mais par choix probabiliste au runtime et non par disposition physique de l'archive | S |
| US7555531B2 | Efficient algorithm and protocol for remote differential compression | Microsoft | dépôt 2004-04 (app. 10/825,735) | Délivré 2009-06-30 ; Google affiche « actif » avec date ajustée, **non confirmé**. Par la règle des 20 ans, probablement expiré ou proche de l'expiration | RDC : chunking par contenu et application récursive aux signatures | Faible | Art antérieur du chunking par contenu et des signatures, sans regroupement pour compression ni parité | S |
| US7613787 / US8112496 | Efficient algorithm for finding candidate objects for remote differential compression | Microsoft | ≈ 2004 (non vérifié) | non vérifié (probablement expiré ou proche) | Traits de similarité pour choisir des objets candidats (proche des super-features) | Faible | Similarité pour choisir une référence de transfert, pas pour grouper la compression | S |

### Cited Findings
- US9411815B1 : priorité 2013-09-26, actif, expiration ajustée 2034-05-14. Claim 1 : scanner les métadonnées pour récupérer IDs de chunks et sketches, trier par sketch, grouper les chunks similaires, compresser les groupes. Les claims dépendants ajoutent le stockage en seconde zone, des buffers par sketch vidés à seuil et la récupération d'espace actif → archive — [Google Patents US9411815B1](https://patents.google.com/patent/US9411815B1/en)
- US9367557B1 : inventeurs Lin, Douglis, Shilane, Wallace ; priorité 2013-09-26 ; actif jusqu'en 2034-04-09 (ajusté). Réordonnancement par similarité avec une recipe entre les deux ordres — [Google Patents US9367557B1](https://patents.google.com/patent/US9367557B1/en)
- Le concept « Migratory Compression » (FAST'14) consiste à déplacer les chunks similaires les uns près des autres pour améliorer la compression — [USENIX FAST'14](https://www.usenix.org/conference/fast14/technical-sessions/presentation/lin)
- US11144507B2 : continuation de 14/038,632 ; priorité 2013-09-26 ; actif jusqu'en 2034-02-15 (ajusté). Le groupe similaire inclut des chunks dissemblables « likely to be accessed together ». Le texte rappelle qu'une région de compression doit être lue et décompressée entière — [Google Patents US11144507B2](https://patents.google.com/patent/US11144507B2/en)
- EP2946295A1 (HPE, Lillibridge/Tucek) : priorité 2013-04-30, statut « Withdrawn ». Le regroupement en région de compression utilise des informations d'ordre supplémentaires (voisinage dans le flux, manifestes) — [Google Patents EP2946295A1](https://patents.google.com/patent/EP2946295A1/en)
- US11403043B2 (Pure Storage → Everpure) : priorité 2019-10-15, actif jusqu'en 2039-12-12 (ajusté). Regroupement par propriété inférée des blocs — [Google Patents US11403043B2](https://patents.google.com/patent/US11403043B2/en)
- « Cited by » de US9411815 : Pure Storage (US11403043B2, US12475041B2, US20220365875A1, US20230088163A1), EMC (US10678435B2, US11436209B2, US11615063B2), Intel (US20190196907A1) — [Google Patents US9411815B1](https://patents.google.com/patent/US9411815B1/en)
- US9503127B2 (Quantum) : priorité 2014-07-09, actif jusqu'en 2035-02-15 (ajusté). Un « grouper » concatène les chunks uniques avant l'erasure coding ; la compression n'est pas un élément de l'invention — [Google Patents US9503127B2](https://patents.google.com/patent/US9503127B2/en)
- US12164477B2 (Cohesity) : priorité 2022-01-24, actif jusqu'en 2042-04-07 (ajusté). Les critères de groupement sont l'âge, la taille, la dédup et la localisation, pas la similarité — [Google Patents US12164477B2](https://patents.google.com/patent/US12164477B2/en)
- US8751462B2 : déposé le 2008-11-14, délivré le 2014-06-10, delta-compression des segments similaires après dédup — [Justia (résultat de recherche)](https://patents.justia.com/patent/8751462) ; [Google Patents](https://patents.google.com/patent/US8751462B2/en)
- US7555531B2 (Microsoft RDC) : délivré le 2009-06-30, application 10/825,735 — [uspto.report](https://uspto.report/patent/grant/7555531) ; [Google Patents](https://patents.google.com/patent/US7555531)
- eStargz trie les entrées de l'archive selon l'ordre d'accès profilé et pose un « landmark » ; le prefetch se fait en une seule requête Range (projet open source containerd, aucun brevet associé trouvé) — [containerd/stargz-snapshotter](https://github.com/containerd/stargz-snapshotter) ; [doc eStargz](https://github.com/containerd/stargz-snapshotter/blob/2713db58dc69454d4ed5cffdd277560e5c52aa25/docs/estargz.md)
- AWS SOCI : un index externe et des « Load Order Documents » pour l'ordre de chargement — [AWS](https://aws.amazon.com/about-aws/whats-new/2022/09/introducing-seekable-oci-lazy-loading-container-images) ; [arXiv SOCI](https://arxiv.org/abs/2607.06868)

### Inferences
- Le risque principal porte sur l'élément (b), car la famille EMC 2013 est encore active (≈ 2034). Sa claim 1 est formulée de façon assez générique : sketches, tri, groupage, compression des groupes. Une analyse claim par claim par un conseil en brevets serait l'étape suivante logique.
- US11144507 est le plus proche de la combinaison (b) + (f), parce qu'il compose les groupes avec des données co-accédées.
- L'art antérieur public peut servir de référence datée : FAST'14 Migratory Compression, eStargz (2019+), le chunking RDC Microsoft (2004) et Shilane FAST'12 (super-features). Ces publications ne réduisent pas la portée de brevets déjà délivrés ; seul un examen juridique peut l'évaluer.

### Gaps
- Claims non lus pour US9367557, US11144507, US11403043, US9503127 et US12164477 : pages Google Patents tronquées, Justia en 403.
- Les documents marqués « S » n'ont pas été ouverts : titulaire, priorité et statut restent à confirmer.
- Statut réel (annuités payées, abandon, terminal disclaimer) non vérifié sur USPTO Patent Center ou EPO Register. Le statut Google est indicatif.
- Non couverts faute de temps : NetApp, IBM (ProtecTIER), HPE StoreOnce (sparse indexing), Riverbed (par exemple US6828925, non vérifié), Google, Huawei, Alibaba/Nydus, ainsi que les familles CN, JP et EP au-delà d'EP2946295.
- Aucune recherche Espacenet n'a été faite.

## Q2 — Quels éléments de C1 semblent non couverts par les documents trouvés ?

### Takeaway
Aucun document trouvé ne revendique la combinaison complète : groupes de similarité **et** parité RS alignée sur ces groupes **et** ordre déterministe **et** disposition par ordre d'accès au démarrage dans une archive lisible par plage HTTP. Les éléments isolés, eux, ont chacun de l'art antérieur ou des brevets proches.

### Cited Findings
- Groupage par similarité puis compression : revendiqué chez EMC (US9411815B1) — [Google Patents](https://patents.google.com/patent/US9411815B1/en)
- Groupage par co-accès : EMC US11144507B2 (actif) et HPE EP2946295A1 (retiré) — [US11144507B2](https://patents.google.com/patent/US11144507B2/en) ; [EP2946295A1](https://patents.google.com/patent/EP2946295A1/en)
- Parité sur des groupes de chunks dédupliqués : Quantum US9503127B2 et Cohesity US12164477B2, avec des critères de groupement sans lien avec la similarité ou la compression — [US9503127B2](https://patents.google.com/patent/US9503127B2/en) ; [US12164477B2](https://patents.google.com/patent/US12164477B2/en)
- Ordre d'accès au démarrage et prefetch par Range : eStargz (open source) et SOCI — [stargz-snapshotter](https://github.com/containerd/stargz-snapshotter)

### Inferences (éléments de C1 apparemment non couverts dans ce corpus, avec une incertitude élevée)
1. **Parité Reed-Solomon dont les stripes sont alignées sur les frontières des groupes de compression formés par similarité**, pour qu'un groupe se reconstruise indépendamment. Aucun document trouvé ne relie les groupes d'erasure coding aux groupes de compression.
2. **Ordre déterministe et reproductible** des groupes : même entrée, même archive octet pour octet. Aucune claim lue n'en fait un élément.
3. **Combinaison de l'ordre d'accès au démarrage avec le groupage par similarité** dans une archive immuable lisible par plage HTTP. US11144507 traite le co-accès en stockage primaire ; eStargz traite l'ordre sans similarité.
4. **Index par chunk (hash BLAKE3) → (groupe, offset décompressé)** permettant l'accès aléatoire et la vérification Merkle dans un groupe. EMC conserve l'ID de chunk et la recipe, mais aucune claim lue ne porte sur un arbre Merkle ni sur la lecture par plage.
5. Tous ces points sont « non trouvés » et non « non brevetés » : la recherche reste limitée.

### Gaps
- Pas de recherche ciblée « erasure coding » + « compression region » + « similarity » au-delà d'une requête.
- Pas de recherche sur les brevets de formats d'image ou d'archive reproductibles (déterminisme).
