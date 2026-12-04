# bench — banc des thèses H1–H9

Banc public et reproductible des thèses du rapport de recherche (`docs/recherche/`). Il génère un corpus
synthétique déterministe, empaquette avec `vault-core`, mesure, puis confronte chaque métrique au contrat
déclaré dans `config.json`. Un seuil **bloquant** non atteint fait échouer l'exécution (et la CI).

## Lancer

```bash
cargo run -p vault-bench --release -- --profile ci              # ≈ 2–4 min, profil joué en CI
cargo run -p vault-bench --release -- --profile full            # longue durée, hôte de référence
cargo run -p vault-bench --release -- --profile ci --only H1,H3 # sous-ensemble
cargo run -p vault-bench --release -- --profile ci --summary-md rapport.md
```

Options : `--config` (défaut `bench/config.json`), `--out` (défaut `bench/results/`), `--corpus-root`
(défaut `bench/corpus/`, ignoré par git, régénéré à l'identique si le digest diffère).

Codes de sortie : **0** toutes les métriques bloquantes passent · **1** au moins une échoue · **2**
configuration invalide, corpus hors bande de validité ou contrat métrique non respecté (métrique déclarée
non produite, ou produite non déclarée).

## Profils

| Profil | code | binaire | petits fichiers | base doublons | parité | graines | niveau 19 / LDM | versions (H6) |
|---|---|---|---|---|---|---|---|---|
| `ci` | 16 MiB | 16 MiB | 2 000 / 20 000 | 32 MiB × {0,10,20,40} % | 32 MiB | 8 | non | 32 MiB |
| `full` | 256 MiB | 256 MiB | 10 000 / 100 000 | 128 MiB × idem | 256 MiB | 100 | oui | 256 MiB |

Le corpus est tiré d'un PRNG xorshift à graine fixe par catégorie : code (texte source synthétique),
binaire (lignes de 32 octets faiblement corrélées), petits fichiers, doublons (copies exactes et copies
éditées à taux contrôlé), parité (aléatoire), versions (`delta-v1`, puis `delta-v2` : un fichier sur
dix édité, un sur vingt supprimé, fichiers ajoutés). Chaque corpus porte un digest BLAKE3 dans le rapport ; deux
exécutions au même commit produisent le même digest.

## Thèses et métriques

| Thèse | Statut | Métriques à seuil (bloquantes sauf mention) |
|---|---|---|
| H1 découpage vs zstd solide | mesurée | `h1.loss_pct.{code,binary}.block1m` ≤ 20 / 10 % ; `h1.loss_pct.{code,binary}.cdc` ≤ 25 % |
| H2 déduplication CDC | mesurée | `h2.dedup_recall.exact` ≥ 0,99 ; `h2.edit_cost_kib` ≤ 512 KiB ; `h2.penalty_pct.d20`, `.d40` ≤ 0 % |
| H3 montage et accès aléatoire | mesurée | `h3.metadata_plaintext` = 1 ; `h3.open_scaling` ≤ 20× (10× plus de fichiers) ; `h3.find_p99_over_blake3_mib` ≤ 0,05 ; `h3.chunks_per_read4k.max` ≤ 2 |
| H4 le cœur d'un montage lit à la vitesse du décodeur ; à travers le noyau, débit borné par la latence par requête (reformulée, ADR-0004) | mesurée | `h4.core_read_ratio` ≥ 0,9 (cœur `vault-mount` en requêtes de 128 KiB ÷ lecture directe 1 MiB ; 0,99 sous Linux, 0,8966 sur `windows-latest` : non bloquante sous Windows jusqu'à trois exécutions de référence, voir [ADR-0007](../docs/adr/0007-mesure-h4-windows.md)) ; avec pilote (`requires: mount`) : `h4.mount_content_ok` = 1, `h4.mount_read_ratio` ≥ 0,7 (0,18 mesuré en CI, non bloquante : plancher de latence FUSE par requête, voir [ADR-0004](../docs/adr/0004-debit-lecture-montage-fuse.md) ; informatives : `h4.mount_read_ratio_code`, `h4.mount_read_ratio_binary`, `h4.mount_decode_ratio`, `h4.mount_req_kib`), `h4.core_concurrent_decode_ratio` ≤ 1,05 (vol unique), `h4.mount_open_p99_over_blake3_mib` ≤ 1 (0,69 sous FUSE ; 0,90 sur `windows-latest` mais 1,0 à 4,8 sur un poste de développement : non bloquante sous Windows jusqu'à trois exécutions de référence, même ADR) |
| H5 parité Reed-Solomon | mesurée | `h5.repair_rate.*` = 1 (4 scénarios) ; `h5.build_vs_blake3` ≤ 3× (1,8–2,1× à ≥ 4 fils, 3,8× mono-fil ; BLAKE3 du même volume, voir [ADR-0003](../docs/adr/0003-cout-construction-parite.md)) |
| H6 delta entre archives | mesurée | `h6.delta_exact` = 1 (delta lu dans les tables = morceaux nouveaux du contenu) ; `h6.unchanged_new_bytes` = 0 ; `h6.edit_delta_kib` ≤ 512 KiB par édition ; seuils a priori **non bloquants** jusqu'à trois exécutions CI ([ADR-0009](../docs/adr/0009-mesure-h6-delta.md)) ; informatives : `h6.transfer_over_file_level`, `h6.transfer_pct`, `h6.changed_pct` |
| H7 dictionnaire zstd | non mesurée | prérequis : dictionnaire dans le format |
| H8 décodage vs disque | non mesurée | prérequis : hôte et disque de référence |
| H9 téléchargement conscient du format | mesurée | `h9.corrupt_chunk_cost` ≤ 1 morceau, `h9.resume_rebytes` = 0, `h9.root_mismatch_rejected` = 1 ; `h9.aggregate_throughput_ratio` ≥ 0,9 × `curl` parallèle (non bloquant, ADR-0006, requiert `curl`) |
| CDC-A packing en extents (TV-RD-007) | mesurée | `cdca.chunkid_unchanged` = 1 et `cdca.dedup_recall_delta` = 0 (bloquantes) ; `cdca.j_gain_pct.archive.{code,binary,small}` ≥ 10 % (non bloquant jusqu'à trois exécutions de référence, [ADR-0010](../docs/adr/0010-mesure-h-cdc-a-extents.md)) ; informatives : `cdca.j_gain_pct.{montage,fetch}.*`, `cdca.stored_gain_pct.*`, `cdca.extent_mean_kib.*`, `cdca.extent_reuse.versions`, `cdca.transfer_amplification.versions` ; mêmes métriques par mode `cdca.{prefix,anchor,anchor_cost,combined}.*` (décodage arrêté, frontières ancrées, combinés ; seuil ≥ 10 % non bloquant sur `cdca.combined.j_gain_pct.archive.*`) |

Une métrique peut exiger une capacité de l'hôte (`requires` : `mount`, `fuse`, `winfsp`, `curl`). Absente,
la métrique est **sautée** (valeur `—`, raison dans la colonne OK) et la thèse a le verdict
`incomplete`, jamais `supported` : le banc ne conclut pas sur un montage qu'il n'a pas fait. Produire
une telle métrique sans la capacité est une erreur (code 2). En CI, `--require-env mount` transforme
l'absence du pilote en erreur de configuration (code 2) au lieu d'un rapport incomplet : la mesure
exigée ne peut pas être sautée en silence. Sous Linux il faut `fuse3` (`fusermount3`) ; le champ
`host.capabilities` du JSON dit ce qui a été détecté.

Les métriques sans seuil (ratios, ns, s/GB, surcoût d'index, rappel édité, pénalité à 0 et 10 %) sont
**rapportées** pour suivre la tendance. Les métriques de temps sont rapportées à BLAKE3, ce qui rend les
seuils indépendants de l'hôte : latence par MiB mesurée au début de l'exécution (1 MiB en cache) pour les
métriques de latence (H3), et BLAKE3 mono-fil du même volume, mesuré au même instant, pour les métriques de
débit (H5, `h5.blake3_s_per_gb` rapporté à côté de `h5.build_s_per_gb`).

Les seuils sur un p99 (`h3.find_p99_over_blake3_mib`, `h4.mount_open_p99_over_blake3_mib`) utilisent un
**p99 par tranches** : les échantillons, dans l'ordre de mesure, sont découpés en 5 tranches contiguës et
l'on retient la médiane des 5 p99 (`measure::percentile_median_of_rounds`). Une rafale de préemption de
l'hôte ne fait basculer qu'une tranche ; une queue lente répartie sur toute la série (régression réelle)
reste visible dans chaque tranche, donc dans la médiane. Le p99 brut de la série reste rapporté dans le
champ `p99` de la métrique d'échantillons (`h3.find_ns`, `h4.mount_open_ns`). Voir I-008 dans
`docs/engineering/lessons-learned.md`.

## Résultats

`results/<profil>.json` (schéma `tholos-bench/1` : outil, hôte, corpus avec digests et validité, thèses,
métriques avec p50/p95/p99 quand il y a des échantillons, verdict `pass`), `results/<profil>.csv` (une ligne
par métrique) et `results/<profil>.samples.raw` (échantillons bruts, ignorés par git). Le résumé markdown
est imprimé sur la sortie standard et, en CI, ajouté au résumé du job ; les JSON/CSV et échantillons bruts enregistrés sont publiés en
artefact `bench-ci-<os>` depuis `bench/results/live-ci/` (distinct des instantanés historiques suivis dans Git) (ubuntu et windows : H4 mesure FUSE et WinFsp).

Les temps mesurés sur un runner partagé sont bruités : les seuils bloquants portent sur des rapports
(à BLAKE3, à zstd solide, entre deux tailles) ou des invariants, jamais sur une durée absolue.

## Réfuter sans tricher

- Un seuil ne se relâche pas pour faire passer la CI. Une thèse réfutée se consigne : ADR dans
  `docs/adr/`, entrée dans `docs/engineering/lessons-learned.md`, métrique passée en `"blocking": false`
  avec un champ `"adr"` (contrôlé au chargement : un seuil non bloquant sans ADR est refusé). Une
  réfutation propre à un système passe par `"non_blocking_on": ["<os>"]` (valeurs de
  `std::env::consts::OS`, `adr` obligatoire) : le seuil reste évalué et affiché partout, et bloque
  toujours sur les autres systèmes.
- Seuls les générateurs de corpus peuvent être recalibrés, dans leurs bandes de validité (taux de doublons
  réel à ±2 points, etc.) ; un corpus hors bande fait échouer l'exécution (code 2).
- Ajouter une métrique : la déclarer dans `config.json` **et** la produire dans `src/theses/` ; le contrat
  déclaré ↔ produit est vérifié à chaque exécution.

## Provenance R&D (TV-RD-004)

Le champ `tool.git_rev` contient désormais le SHA complet du commit du dépôt du banc.
Un rapport historique peut encore porter un SHA court. Un SHA seul ne prouve pas l'absence de
modifications locales : réserver les conclusions de référence aux builds propres et documenter
la configuration, le compilateur, les versions des outils, le matériel et l'état des caches.
Les percentiles bruts ne constituent pas une estimation robuste de la queue avec peu de mesures ;
conserver le nombre d'échantillons et ne pas assimiler un p99 par tranches au p99 global.
Le fichier `.samples.raw` couvre les latences effectivement enregistrées par les thèses, et non
encore chaque répétition de toutes les métriques scalaires.

## Intégrité du cache des corpus

Avant réutilisation, `materialize` compare tous les chemins et les octets réels au générateur, indépendamment du marqueur `.digest`. Fichiers absents, modifiés et entrées supplémentaires ordinaires entraînent une régénération ; liens rencontrés pendant la vérification et racines non ordinaires sont refusés. Les digests historiques ne changent pas. Le répertoire des corpus doit être privé au processus, sans modification concurrente ; ce contrôle n'est pas une protection contre un écrivain hostile. Les lectures de validation précèdent les chronométrages et peuvent réchauffer le cache disque : ce protocole ne constitue donc pas une mesure cold-cache.
