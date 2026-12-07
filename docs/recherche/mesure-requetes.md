# Mesure TV-RD-010 : nombre de requêtes d'une lecture distante

Statut : mesure sur poste de travail (Windows, zstd 1.5.7). À confirmer sur l'hôte de référence
avant toute revendication (leçon B-003).

## 1. Pourquoi les requêtes

Sur les corpus réels, la part des requêtes dans le coût J du profil archive vaut 61 % (code) à
88 % (petits fichiers), contre au plus 38 % pour les octets stockés. Un gain de compression ne
réduit J que de `part stockée × gain`, soit au mieux environ 9 % sur le code, même avec un flux
solide. Le levier dominant est donc le nombre de requêtes, pas le taux de compression.

## 2. Bases

Une lecture distante coûte un temps fixe par requête (aller-retour, en-têtes, ordonnancement) plus
un temps par octet. Exprimé en octets, le coût fixe vaut `g = RTT × débit` :

| Profil | RTT × débit | g |
|---|---|---|
| disque ou HTTP/2 proche (γ du profil archive) | — | 4 Kio |
| réseau local | 0,5 ms × 1 Gbit/s | 64 Kio |
| Internet | 50 ms × 100 Mbit/s | 640 Kio |

Coût d'un plan : `requêtes × g + octets demandés`. Fusionner deux plages séparées par un trou de
`t` octets retire une requête et ajoute `t` octets : c'est rentable exactement quand `t < g`. Sans
plafond de taille, le coût se décompose trou par trou ; le seuil `max_gap = g` est donc optimal.
`vault_fetch::coalesce` l'implémente, et un test le vérifie par énumération exhaustive (300 cas).

Deux leviers, tous deux sans changement de format logique :

1. **Fusion côté lecteur** : regrouper les plages d'une même opération selon `g`.
2. **Placement des morceaux** : permuter l'ordre physique des morceaux pour rapprocher ceux qu'une
   charge connue lit ensemble. C'est une permutation : chaque morceau reste stocké une fois
   (déduplication intacte), son `ChunkId` et la racine Merkle logique ne changent pas.

## 3. Protocole

Outil : `bench/examples/requetes.rs`.

```
cargo run --release -p vault-bench --no-default-features --example requetes
```

- Corpus : arbre réel pris par groupes entiers jusqu'à 64 Mio (`THOLOS_REQUETES_ROOT`,
  `THOLOS_REQUETES_DEPTH`, `THOLOS_REQUETES_MIB`, `THOLOS_REQUETES_MANIFEST`), empaqueté au niveau 3
  sans parité.
- Charges :
  - W1 : chaque fichier seul ;
  - W2 : chaque groupe entier (ouvrir un projet, extraire un paquet) ;
  - W3 : le manifeste de chaque groupe (lecture transversale, comme une résolution de dépendances).
- Référence : lecture fichier par fichier (une requête par plage contiguë d'un fichier).
- Plafond : une requête par opération, aucun octet en trop.
- Placements : canonique (format v1, ordre de première occurrence) et « trace W3 » (les morceaux
  lus par W3 d'abord). L'outil vérifie que la permutation conserve les octets stockés.

## 4. Résultats

Gain de coût par rapport à la lecture fichier par fichier ; plafond entre parenthèses.

### Registre cargo (179 crates, 5509 fichiers, 64 Mio, 13,6 Mio stockés)

| Charge, placement | Requêtes (fichier par fichier → fusion exacte) | g = 4 Kio | g = 64 Kio | g = 640 Kio |
|---|---|---|---|---|
| W1, tous placements | 5509 → 5509 | 0 % (0 %) | 0 % (0 %) | 0 % (0 %) |
| W2, canonique | 5509 → 418 | −55,1 % (−57,6 %) | −90,0 % (−92,8 %) | −94,3 % (−96,3 %) |
| W3, canonique | 179 → 179 | −1,3 % (−78,9 %) | −42,8 % (−97,8 %) | −88,0 % (−99,3 %) |
| W2, trace W3 | 5509 → 597 | −53,2 % | −87,0 % | −91,9 % |
| W3, trace W3 | 179 → 1 | −78,9 % (plafond) | −97,8 % (plafond) | −99,3 % (plafond) |

En W3 canonique, la fusion n'atteint ses gains qu'en lisant 1720 % (g = 64 Kio) à 5565 %
(g = 640 Kio) d'octets en trop.

### node_modules d'une application (92 paquets, 6070 fichiers, 64 Mio, 20,9 Mio stockés)

| Charge, placement | Requêtes (fichier par fichier → fusion exacte) | g = 4 Kio | g = 64 Kio | g = 640 Kio |
|---|---|---|---|---|
| W1, tous placements | 6070 → 6070 | 0 % (0 %) | 0 % (0 %) | 0 % (0 %) |
| W2, canonique | 6070 → 115 | −52,7 % (−52,9 %) | −93,1 % (−93,3 %) | −97,7 % (−97,9 %) |
| W3, canonique | 60 → 60 | −11,9 % (−86,1 %) | −72,7 % (−97,5 %) | −93,5 % (−98,2 %) |
| W2, trace W3 | 6070 → 174 | −52,2 % | −92,1 % | −96,7 % |
| W3, trace W3 | 60 → 1 | −86,1 % (plafond) | −97,5 % (plafond) | −98,2 % (plafond) |

## 5. Lecture

- **Fusion (W2)** : la fusion côté lecteur donne l'essentiel du gain dès qu'une opération lit
  plusieurs fichiers : −90 à −93 % à g = 64 Kio, à moins de 3 points du plafond.
- **Placement (W3)** : une lecture transversale ne gagne presque rien par la seule fusion à g
  faible, et paie très cher en octets à g fort. Le placement par trace l'amène au plafond (une
  requête), pour un coût de 1 à 3 points sur W2.
- **W1** : la lecture d'un fichier isolé ne peut rien gagner, par construction (plafond 0 %). La
  valeur suppose de grouper les lectures, ou de les anticiper (lire le groupe quand un de ses
  fichiers est ouvert).
- **Verrou de la déduplication** : sur le registre, W2 canonique demande 418 requêtes en fusion
  exacte au lieu de 179. Un morceau partagé entre crates est stocké à sa première occurrence et
  casse la contiguïté des suivantes. Sur node_modules (peu de partage), l'écart est faible
  (115 contre 92).

## 6. Antériorité et périmètre

- **Adopt** : la règle de fusion par trou maximal est celle d'Apache Arrow (`ReadRangeCache`,
  `hole_size_limit`, `range_size_limit`) pour Parquet sur S3. Aucune revendication sur la fusion.
- **Learn** : eStargz et Nydus placent en tête les fichiers lus au démarrage d'un conteneur ;
  Lillibridge et al. (FAST'13) et HAR (ATC'14) améliorent la localité de restauration en
  **dupliquant** des morceaux, donc en perdant de la déduplication.
- **Ce qui reste propre à tholosvault** : un placement par trace qui est une permutation vérifiable
  (chaque morceau une fois, `ChunkId` et racine inchangés), combiné à une fusion à seuil optimal.
  La nouveauté revendiquable reste à établir par une recherche d'antériorité dédiée avant tout
  dépôt.

## 7. Hypothèse H-Req (à confirmer sur l'hôte de référence)

Seuils fixés après calcul du plafond, pas avant (règle « borner le plafond avant de fixer un
seuil ») :

- W2, fusion à g = 64 Kio : gain de coût ≥ 80 % et à moins de 5 points du plafond, sur les deux
  corpus.
- W3, placement par trace : gain ≥ 95 % du plafond, pour une perte ≤ 5 points sur W2.
- Invariants bloquants : octets stockés et ensemble des `ChunkId` identiques entre placements.

## 8. Suite

- Fait : le fetcher (`vault-fetch`) fusionne les unités manquantes d'une reprise selon
  `FetchOptions::request_gap_bytes` (`tholos fetch --request-gap 64k`). Désactivé par défaut : combler
  un trou relit des unités déjà vérifiées, ce que l'invariant H9a (ADR-0005) exclut. Un test de reprise
  sur serveur HTTP local vérifie une requête évitée et une destination identique. Un téléchargement
  neuf est entièrement contigu : la fusion n'y change rien.
- Reste : le lecteur partiel à la demande (TV-RD-012, pas encore écrit), où W2 et W3 se jouent, et
  l'estimation de `g` à l'exécution (RTT et débit observés). Activer la fusion par défaut demande un
  amendement de l'ADR-0005.
- Placement par trace dans le packer : nécessite une trace d'accès en entrée et une décision de
  format (ADR) sur l'ordre physique des morceaux.
- Mesurer en conditions réseau réelles (banc H9 v2, TV-RD-008).
