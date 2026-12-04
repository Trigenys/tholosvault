# Corpus CDC pathologique v1 — TV-RD-006

Le générateur indépendant du chunker est disponible dans le banc Rust :

```sh
cargo run -p vault-bench --release --locked -- --cdc-corpus --profile ci
cargo run -p vault-bench --release --locked -- --cdc-corpus --profile full
```

Le profil CI génère 14 cas (2 graines, 7 catégories) de 1 Mio chacun,
le profil full 21 cas de 8 Mio. Chaque cas comporte une base et trois
variantes indépendantes : insertion de 127 octets, suppression de 127
octets, déplacement de 4096 octets. Les offsets sont déclarés dans
le manifeste, avec les empreintes BLAKE3 de tous les fichiers.
Les catégories : zéros, constante non nulle, périodes 17 et 4096,
alphabet de quatre octets, données pseudo-aléatoires, alternance de
régions nulles et pseudo-aléatoires. Le manifeste v1 est écrit à la fin
et ne contient ni date ni chemin absolu. Le cache de corpus réutilise
le contrôle d'intégrité existant. Les corpus peuvent être régénérés
sans téléchargement et sans données privées.

## Protocole avant comparaison

Comparer frontières, taille moyenne/variance/p95/max, temps de chunking
hors lecture disque, réutilisation des chunks par octets uniques et
distance de resynchronisation après édition. Mesurer à paramètres de
taille identiques et publier également la taille moyenne réellement
obtenue, qui peut différer de la cible. Les zéros et motifs périodiques
sont des tests synthétiques diagnostiques, pas des preuves de performance
sur des jeux de données réels. Prévoir des corpus publics versionnés
distincts pour la validation externe et ne pas entraîner un algorithme
sur le jeu de test.

Références : Xia et al., FastCDC, USENIX ATC 2016
(https://www.usenix.org/conference/atc16/technical-sessions/presentation/xia).
La normalisation de taille et les compromis débit/déduplication motivent
les métriques. La prépublication *Benchmarking Content-Defined Chunking
Algorithms for Data Deduplication* (https://arxiv.org/abs/2610.13704)
motive les cas à faible entropie ; son statut de prépublication ne vaut
pas validation indépendante. Aucun résultat comparatif n'est revendiqué
par ce générateur. Le harnais d'algorithmes relève de TV-RD-005.
