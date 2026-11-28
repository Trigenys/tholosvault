# ADR-0009 — Mesure de H6 (delta entre deux archives) : seuils a priori, non bloquants

- **Statut** : proposé
- **Date** : 2026-11-28
- **Contexte** : H6 (« le delta entre deux archives tient dans les morceaux nouveaux ») était
  `not_measured` faute de commande delta. Or la propriété mesurée ne dépend pas d'une commande : elle
  découle de l'adressage par contenu (identifiant BLAKE3 par morceau, découpage FastCDC) et se lit
  dans les tables des deux archives (`Archive::chunks`). La mesurer maintenant fournit la référence
  que le futur chantier « produire / appliquer un delta » (cadrage §7, V1) devra tenir. Règle du
  projet : un seuil nouveau se dérive a priori, jamais d'une mesure, et ne bloque pas avant trois
  exécutions en CI.
- **Protocole** (`bench/src/theses/h6.rs`) : version 1 = code synthétique (1–64 KiB) et binaires
  (256 KiB – 4 MiB), `delta_bytes` octets au total (profil `ci` : 32 MiB ; `full` : 256 MiB). Version 2
  dérivée de façon déterministe : un fichier sur dix édité (`corpus::edited_copy` : insertions ou
  suppressions de 1–64 octets, une par 0,5–1,5 MiB, au moins une par fichier), un sur vingt supprimé,
  1/32 de la taille ajoutée en fichiers neufs. Les deux versions sont archivées au niveau zstd 3, sans
  parité (la section de parité est une fonction déterministe des octets protégés : elle se recalcule
  à l'arrivée, elle ne voyage pas). Le delta est l'ensemble des morceaux de v2 absents de v1, d'après
  les seules tables ; la vérité de terrain est recalculée depuis le contenu du corpus.
- **Seuils dérivés a priori** :
  - `h6.delta_exact` = 1 : le delta lu dans les tables est exactement l'ensemble des morceaux nouveaux
    du contenu. Invariant de l'adressage par contenu.
  - `h6.unchanged_new_bytes` = 0 : un fichier inchangé n'apporte aucun morceau nouveau. Invariant du
    découpage (les coupes ne dépendent que du contenu du fichier, pas de sa position dans l'archive).
  - `h6.edit_delta_kib` ≤ 512 KiB par édition : une édition locale invalide le morceau qui la contient
    et, au pire, le suivant avant resynchronisation du découpage ; avec des morceaux d'au plus
    256 KiB, la borne est 2 × 256 KiB. Même borne que `h2.edit_cost_kib`, dérivée du même argument.
  - Informatives, sans seuil : `h6.transfer_over_file_level` (delta par morceaux ÷ delta par
    fichiers), `h6.transfer_pct` (part de l'archive v2 à transférer), `h6.changed_pct` (part du
    contenu changée, contexte du corpus).
- **Options** :
  1. Attendre la commande delta (#24, `vault_core::diff`) pour mesurer — refusée : la propriété est
     celle du format, pas de la commande ; attendre laisse H6 sans référence.
  2. Seuils bloquants dès l'introduction — refusée : règle du projet (trois exécutions CI d'abord),
     et le corpus de versions est neuf.
  3. Mesurer maintenant, seuils a priori non bloquants, renvoi à cet ADR — **retenue**.
- **Décision** : H6 passe `measured` ; les trois seuils ci-dessus sont `blocking: false` avec
  `adr` pointant ici, jusqu'à trois exécutions de référence du profil `ci` en CI.
- **Conséquences** :
  - après trois exécutions CI de référence (artefacts `bench-ci-<os>`), `h6.delta_exact` et
    `h6.unchanged_new_bytes` deviennent bloquants s'ils ont tenu ; `h6.edit_delta_kib` aussi si sa
    valeur est restée sous la borne. Un écart se traite comme une réfutation consignée (section B des
    leçons), jamais par un relèvement du seuil ;
  - quand `vault_core::diff` (#24) sera fusionné, H6 devra mesurer à travers lui (même vérité de
    terrain) pour que la commande hérite du contrat ;
  - mesure locale indicative (2026-11-28, Linux x86_64, 4 cœurs, profil `ci`) : `delta_exact` 1,
    `unchanged_new_bytes` 0, `edit_delta_kib` 19,6, `transfer_over_file_level` 0,66,
    `transfer_pct` 9,9 %, `changed_pct` 13,4 %. Elle n'a servi à fixer aucun seuil.
