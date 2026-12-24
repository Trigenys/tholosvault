# Journal des résultats négatifs

Ticket TV-RD-029 (issue #71) du [programme R&D](programme-rd-tholos.md). Critère d'acceptation : tenu à jour.

Ce journal recense les hypothèses réfutées, les candidats battus par le comparateur, les mesures hors
seuil, les résultats déclarés non comparables et les pistes abandonnées. Il ne contient que des faits
déjà écrits dans le dépôt ou dans une issue : chaque ligne renvoie à sa source, qui reste la référence.
Aucun chiffre n'est recalculé ici.

Règles de tenue :

- un résultat négatif ne se supprime pas ; s'il est contredit plus tard, ajouter une ligne qui le
  requalifie et renvoie aux deux sources ;
- un seuil n'est jamais assoupli après la mesure (ADR-0004, #113) : le résultat hors seuil reste ici ;
- toute nouvelle PR de banc qui produit un résultat négatif ajoute sa ligne dans la même PR ;
- « non comparable » n'est pas « perdant » : la section E les sépare.

Dernière mise à jour : 2026-12-24 (inventaire initial, `main` a43dae1, issue #117).

## A. Thèses du banc (H4, H5, H9)

| Hypothèse ou piste | Comparateur, seuil | Mesure | Verdict écrit | Source |
|---|---|---|---|---|
| H5 : coût de construction de la parité RS, mono-fil | BLAKE3 du même volume ; `h5.build_vs_blake3` ≤ 3 | 1,0–1,3 s/GB, 5 à 10 × BLAKE3 ; après découpage : 3,76 à 1 fil, 1,82–2,06 à 4 fils | réfutée en mono-fil, soutenue à 4 fils ou plus | ADR-0003 ; leçon B-001 |
| Encodeur GF(2⁸) (ISA-L, `reed-solomon-erasure`) | géométrie v1 | k + m ≤ 256, incompatible avec des groupes de 1 024 shards sans changer le format | option écartée | ADR-0003, suivi |
| H4 : le montage FUSE lit à la vitesse du décodeur | lecture directe ; `h4.mount_read_ratio` ≥ 0,7 | 0,18 (PR #9), puis 0,21 (PR #12) | réfutée sur le débit séquentiel à travers le noyau ; thèse reformulée | ADR-0004 ; leçon B-002 |
| Cause présumée de H4 : cache de morceaux sans vol unique | `h4.mount_decode_ratio` | 1,00 (chaque morceau décodé une seule fois) | cause infirmée | ADR-0004 |
| `FOPEN_DIRECT_IO` et `FUSE_ASYNC_DIO` | montage avec cache de pages | gros fichiers 0,46–0,61 (gain nul) ; petits fichiers 0,04–0,05 contre 0,08–0,10 | rejeté, code retiré | ADR-0004 (e) |
| Cache de 64 morceaux ; tampon de lecture agrandi | — | sans effet mesurable ; gain marginal | non retenus | ADR-0004 (c), (d) |
| Démon de montage multi-fil | `--threads 1` | 0,23 contre 0,21 en CI | le parallélisme n'aide pas | ADR-0004 (b) |
| H4 sous WinFsp, débit du montage | lecture directe ; ≥ 0,7 | 0,05 (poste) ; 0,07 (windows-latest) | hors seuil, non bloquant | ADR-0007 |
| H9 : débit agrégé de `tholos fetch` | 4 `curl` parallèles ; `h9.aggregate_throughput_ratio` ≥ 0,9 | 0,31 (57,5 contre 17,6 s/GB) | non atteinte, H9 affichée réfutée | ADR-0008 |
| Méthode : scinder la métrique H4 avec des seuils tirés de la CI | — | — | refusée (seuil a posteriori) | ADR-0004, conséquence |

## B. TholosCDC : candidats de découpage (H-CDC-R)

| Candidat | Comparateur, corpus | Mesure | Verdict écrit | Source |
|---|---|---|---|---|
| R1 (rang, repli au minimum) | fixe et contrôle ; 7 catégories, 84 transitions | réutilisation (%) zéro : fixe 95,312, contrôle 90,625, R1 86,458 ; période 17 : 89,062, 78,125, 76,041 | négatif sur constantes et période 17, non promu | `h-cdc-r-ranked-resynchronization.md`, pilote ; PR #104 |
| R1 en Rust | FastCDC v2020 ; 56 fichiers | low4 68,68 contre 73,67 % ; débit environ 2,7 à 4,75 fois inférieur | pas d'avantage à taille contrôlée | idem, tranche pratique |
| R2 (départage proche de la cible) | contrôle ; tolérance 5 % | holdout +6,67 % | négatif conservé, non sélectionné | idem, R2 |
| R3 (repli périodique) | R1 | p4096 66,544 → 66,504 % ; débit p4096 Linux 2634,87 contre 3381,11 Mio/s | léger recul et ralentissement | `h-cdc-r3-periodic-fallback.md` |
| R3 sur low4 | FastCDC | 68,681 contre 73,670 % | reste derrière FastCDC | `h-cdc-r4-low-diversity.md` |
| R4 sur low4, granularité | FastCDC CI ; moyenne ± 5 % | 161319,4 octets de moyenne, +7,69 % | hors tolérance, aucune supériorité revendiquée | idem ; PR #106 |
| R4 sur low4, débit | FastCDC | scalaire 297,38 contre 3157,24 Mio/s ; optimisé 1152,277 contre 3198,69 Mio/s | R4 reste plus lent sur low4 | `h-cdc-r4-vector-fallbacks.md`, `h-cdc-r4-streaming.md` |
| R4 en archive complète, sources du cœur | FastCDC, parité 5 % | 64519 octets chacun | R4 ne gagne rien sur de petits fichiers sources | `h-cdc-r4-matched-granularity.md` |
| R4 à granularité contrôlée (#113) | FastCDC calibré ; 5 % train et holdout | 2 catégories sur 7 comparables ; mixed −0,92 % en taille | pas de preuve d'avantage intrinsèque de déduplication | `h-cdc-r4-real-sqlite-history.md`, résultat négatif #113 |
| R4 sur sauvegardes SQLite OWID (#115) | FastCDC calibré ; comparable | taille +2,49 %, débit −4,73 % (Linux) ; +2,43 % et −5,14 % (Windows) | perdant | issue #117 (chiffres non encore reportés dans `docs/recherche/`) |
| Variantes R5 et campagnes sans hypothèse discriminante | porte du programme : ≥ 10 % de gain système ou 2 × le débit | — | suspension proposée | issue #117 |

Résultat positif à ne pas perdre de vue, pour l'équilibre : sur #113, aux deux catégories comparables
(zéro, constante), tailles égales et débit R4 supérieur (Linux +17,1–17,2 %, Windows +23,7–25,0 %),
`h-cdc-r4-real-sqlite-history.md`.

## C. H-CDC-C : index, grammaires, localité (pilotes)

| Piste | Mesure | Verdict écrit | Source |
|---|---|---|---|
| Ancres Cole–Vishkin, borne en octets | « long run » : écart de 57346 octets pour 6 runs | contre-exemple à une borne uniforme en octets | `h-cdc-c-ancres-locales.md` ; PR #95 |
| Fusion pondérée de paires | suite uniforme : aucune paire, aucun progrès quel que soit le nombre de passes | ne pas adopter ce mécanisme seul | `h-cdc-c-periodicites-ponderation.md` ; PR #96 |
| Recompression à partition globale | coupures différentes sur le préfixe intact | contre-exemple de localité, conservé | `h-cdc-c-recompression-progression.md` ; PR #97 |
| Niveaux fixes matérialisés physiquement | période 17 : rayon logique 26 contre physique 3865 | ne pas présenter comme localement stable | `h-cdc-c-niveaux-localite.md` ; PR #98 |
| Lecture virtuelle des répétitions (TVR1) | Zstd déjà très efficace sur les mêmes entrées | bénéfice d'index non prouvé | `h-cdc-c-virtual-runs.md` ; PR #99 |
| Index paginé de références | constante 720 contre Zstd 22 octets ; aléatoire 65872 contre 65536 brut (expansion) | ne pas développer de Re-Pair immédiatement | `h-cdc-c-reference-grammar.md` ; PR #100 |
| Elias–Fano pour les débuts de morceaux | 13,309–55,670 µs contre 0,331–0,419 µs (tableau u64) | pas compétitif en vitesse ; ne pas remplacer `ChunkStarts` | `h-cdc-c-ef-checkpoints-zstd.md` ; PR #102 |

## D. Hors découpage

| Piste | Mesure | Verdict écrit | Source |
|---|---|---|---|
| Interopérabilité en flux face à ZIP32 | haute entropie et petits objets : léger surcoût ; GLB texturés : taille légèrement supérieure à ZIP (sans chiffre écrit) | surcoût constaté | `interop-streaming-handoff.md`, résultats |

## E. Non comparables ou non concluants

| Mesure | Raison | Source |
|---|---|---|
| #113, 5 catégories sur 7 (p17, p4096, low4, random, mixed) | écart de granularité holdout > 5 % (6,06 à 15,38 %) | `h-cdc-r4-real-sqlite-history.md` |
| #114, TAR des sources SQLite | écarts de granularité 6,58 % (train) et 6,59 % (holdout) ; taille −0,6251 % non interprétable | `h-cdc-r4-db-snapshots.md` |
| Avantages apparents de R1, R3, R4 (#104 à #112) | tailles moyennes différentes : aucun avantage causal établi | documents `h-cdc-r*.md` |
| H9, instantané de débit (≈ 0,018) | `curl` externe et serveur dans le même processus que le client | ADR-0008 |
| H4 sous WinFsp, cœur (0,8966 contre ≥ 0,9) | une seule exécution CI ; verdict après trois | ADR-0007 ; leçon B-003 |

## Entrées attendues, non encore mesurées

Le programme cite pour TV-RD-029 « chunkers perdants » et « dictionnaires sans gain ». À ce jour :

- dictionnaires zstd : H7 est `not_measured` dans `bench/config.json` ; aucun résultat, ni positif ni
  négatif (TV-RD-018, issue #60) ;
- SeqCDC et AE / RAM / MAXP : qualifiés et calibrés (`qualification-seqcdc.md`,
  `qualification-extrema-cdc.md`), aucune comparaison perdante écrite face à FastCDC ;
- H-CDC-B (PR #91) : aucun résultat consigné.

Ces lignes rejoindront les sections A à E quand une mesure existera.
