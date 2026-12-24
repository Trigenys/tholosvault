# Protocole de l'expérience oracle P0 (issue #117)

Statut : **proposé, non figé**. Ce document met en forme le protocole de l'issue #117 pour qu'il puisse
être relu, puis figé avant tout essai. Il ne lance aucune mesure, ne change ni le format ni la
production, et ne décide pas à la place du responsable. Tant que la ligne « Figé le » ci-dessous est
vide, aucun résultat P0 n'est recevable.

- Figé le : _(à remplir par le responsable : date, commit de `main`, signature de revue)_
- Base de référence : `main` a43dae104df2babc634e7b0ca3311ddd10fecee1
- Sources : issue #117 (revue critique, portes P0 à P3, estimation APL-TV-P0-001), programme R&D
  (`programme-rd-tholos.md`, H-CDC-A et règle « Go »), `protocole-preuves-experimentales.md`
  (TV-RD-004), `journal-resultats-negatifs.md` (TV-RD-029).

## 1. Décision préalable, à prendre par le responsable

L'issue #117 propose de suspendre les variantes R5 et toute campagne sans hypothèse discriminante.
FastCDC reste la production et R4 est figé comme témoin. Ce protocole suppose cette décision prise ; si
elle ne l'est pas, il reste en attente.

## 2. Question

À identité de morceau stable ou bornée, existe-t-il une action admissible (A, B ou C) dont le potentiel
de gain de stockage net atteint **au moins 10 %** face au meilleur témoin admissible, sur au moins deux
familles de données réelles indépendantes, sans régression système cachée ?

P0 mesure un **potentiel** (oracle hors ligne), pas un algorithme exécutable. Un oracle positif autorise
seulement P1 (heuristique déterministe) ; il n'autorise ni code de production ni format.

## 3. Actions comparées

| Action | Définition | Prototype existant à réutiliser |
|---|---|---|
| A | Identité FastCDC stable + regroupement en extents et dictionnaires adaptatifs (H-CDC-A) | packer d'extents, PR #83 (TV-RD-007, ouverte) |
| B | Identité FastCDC stable + delta borné à profondeur 1, référence autonome dans l'archive, recherche locale par empreintes ; coût complet incluant index et lecture | `vault_core::diff`, banc H6 (ADR-0009) |
| C | Multi-granularité ou union de frontières FastCDC / R4 / fixe, horizon borné ; stabilité entre versions et transitions mesurées | harnais CDC (#47), R4 figé, H-CDC-B (#92) |

D (prédicteur léger, apprentissage) est hors P0 : il n'est envisagé qu'en P2, si l'oracle montre un
potentiel et qu'une heuristique simple ne suffit pas. Aucun modèle n'est nécessaire à la restauration.

## 4. Témoins (comparateurs)

Archives complètes produites par le même writer, avec métadonnées, parité et dictionnaires comptés :

1. FastCDC, paramètres par défaut de production ;
2. FastCDC calibré à granularité comparable (règle des 5 % train et holdout de #113) ;
3. R4 figé (témoin, aucune variante nouvelle) ;
4. blocs fixes.

Le « meilleur témoin admissible » est, par famille, le meilleur des quatre sur la métrique de stockage
net, à budgets système respectés.

## 5. Corpus

Tous déjà versionnés, licences et empreintes consignées dans leurs documents :

| Famille | Corpus | Rôle | Source |
|---|---|---|---|
| Code source versionné | historique des sources SQLite (TAR par version) | famille réelle 1 | `h-cdc-r4-real-sqlite-history.md` (#114) |
| Sauvegardes de base de données | snapshots SQLite construits sur OWID CO2, révisions épinglées | famille réelle 2 | `h-cdc-r4-db-snapshots.md` (#115) |
| Pathologiques | 7 catégories, 2 graines (zéros, constante, périodes 17 et 4096, low4, aléatoire, mixte) | invariants et cas limites, hors porte | `tholoscdc-corpus-v1.md` (TV-RD-006) |
| Contrôles négatifs | données incompressibles et déjà compressées | doivent montrer un gain nul | à prendre dans les catégories aléatoires existantes |

Les deux familles réelles diffèrent par nature (texte source, pages de base de données). Les limites
d'indépendance déjà écrites restent valables : les snapshots OWID partagent leurs données historiques.

Séparation train / holdout par famille ou projet, fixée avant les essais. **Aucun réglage sur le
holdout.**

## 6. Mesures

Par archive et par action : octets stockés nets (données, métadonnées, index, dictionnaires, parité),
octets lus et p95 / p99 de lecture de 4 Kio, temps de construction et de restauration, RSS maximal,
stabilité entre versions, exactitude de la restauration (BLAKE3 vérifié avant toute comparaison).

Oracle : sur micro-instances, chaque action admissible est mesurée exhaustivement ; sur grandes
instances, seul le meilleur candidat observé est rapporté, sous ce nom. Le coût des références partagées
est compté : ne jamais sommer des minima locaux comme s'ils formaient un optimum global.

Mesures brutes et provenance au format TV-RD-004 (`config.used.json`, `provenance.json`).

## 7. Portes (reprises de #117, à figer sans modification après la première mesure)

| Porte | Critère | Si non atteinte |
|---|---|---|
| P0 | potentiel de stockage net ≥ 10 % face au meilleur témoin admissible, sur les deux familles réelles, sans régression système cachée | abandon de l'action, ou reformulation motivée ; pas de modèle |
| P1 | une heuristique déterministe capture ≥ 90 % du gain de l'oracle dans les budgets | si oui : pas d'apprentissage |
| P2 | modèle léger seulement si gain additionnel ≥ 3 points nets face à l'heuristique, débit de construction ≥ 95 %, RSS ≤ 110 %, p95 de lecture 4 Kio ≤ 120 % du témoin, restauration exacte | arrêt à P1 |
| P3 | apprentissage profond seulement si P2 montre un écart exploitable et un coût amortissable | arrêt à P2 |

Le seuil canonique du programme (« Go : ≥ 10 % de gain système de bout en bout, ou ≥ 2 × de débit à
économie égale ») reste prioritaire ; un gain de 2 à 4 % est un résultat négatif à publier.

## 8. Budget et critère d'arrêt

- Effort : estimation de jugement APL-TV-P0-001 (issue #117), 24 / 48 / 96 h de réalisation cumulée
  (bas / probable / haut), non calibrée, sans engagement. Revue de poursuite proposée au scénario
  probable ; aucune extension automatique.
- Périmètre borné à fixer avant exécution par le responsable : nombre de configurations par action et
  liste exacte des corpus (sections 3 à 5), et une limite calendaire.
- Arrêt : décision PASS, FAIL ou INCONCLUSIVE dès que les deux familles sont mesurées pour les actions
  retenues, ou au budget atteint. Un FAIL correctement démontré est un livrable recevable ; il est
  ajouté au journal des résultats négatifs.
- Mesures APL : horodatage UTC, commit et version du périmètre avant le premier travail réel ; durées
  de banc séparées des durées de réalisation et des attentes CI.

## 9. Contraintes

Aucun changement de format ni de production avant la porte TV-RD-030 (#72) et l'ADR applicable. Aucun
modèle dans le lecteur. Références bornées, sans cycle, reconstruction et contrôle cryptographique
exigés. Aucune revendication de nouveauté sans entrée au registre TV-RD-028 (#70) ; antériorités
listées dans #117 (Finesse, DeepSketch, LoopDelta, Palantir, Chonkers…).

## 10. Points ouverts avant gel

1. Décision de suspension de R5 (section 1).
2. Actions retenues pour le premier lot : A seule, ou A, B et C.
3. Nombre de configurations par action et limite calendaire.
4. Report des chiffres de #115 dans `docs/recherche/` avec leur numéro d'exécution CI, pour que le
   témoin R4 de la famille 2 ait une source dans le dépôt.
5. Dépendance à la fusion de #83 (action A) et de #89 (identité et profils de découpage).
