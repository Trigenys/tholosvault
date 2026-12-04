# H-CDC-C — répétitions périodiques et fusion pondérée

## Antériorités et périmètre

- Bannai et al., The Runs Theorem, SIAM J. Comput. 2017 : https://doi.org/10.1137/15M1011032 ; énumération des runs maximaux en temps linéaire par mots de Lyndon.
- Restricted recompression, Internal Pattern Matching Queries in a Text and Applications : https://doi.org/10.1137/23M1567618 ; restrictions de longueur par niveau et cohérence locale.
- Jeż, approximation grammaticale par recompression : https://www.sciencedirect.com/science/article/pii/S0304397515004685
- Chonkers : https://arxiv.org/abs/2509.11121

Ce pilote n'implémente aucun de ces algorithmes complets. Il teste deux briques indépendantes. La période minimale d'une région **entière** est calculée par la fonction préfixe KMP (O(n) temps et mémoire). Pas de détecteur de runs internes. Si la région comporte au moins deux périodes et que la période est <=64, le motif est normalisé par sa rotation lexicographiquement minimale (recherche naïve O(p²), p borné), puis sont conservées phase et longueur. La matérialisation émet un préfixe d'alignement, des multiples entiers de la période ne dépassant pas le plafond, puis un suffixe. Les motifs identiques ne sont pas des identités de fichiers : phase et longueur sont indispensables. Le pilote matérialise toute la région en RAM, sans format réseau ni modification de ChunkId.

La seconde brique part d'octets individuels et effectue 16 passes de fusion de paires adjacentes, avec couleur dérivée de SHA-256(contexte de passe, identité du contenu). Seules les paires 0→1 dont la longueur cumulée <=256 fusionnent. Les paires sont disjointes par construction. Pas de preuve de progression, de taille minimale ou de stabilité après édition. SHA-256 sert ici uniquement au modèle expérimental ; la production reste en BLAKE3.

## Résultats locaux reproductibles (4 décembre 2026)

Commande : python bench/tools/periodic_probe.py

Les 2046 mots binaires de longueur 1 à 10 ont été vérifiés contre l'oracle exhaustif de période minimale. Chaque description acceptée est reconstruite exactement, avec des plafonds p, p+1 et 16.

Pour quatre régions périodiques de 65536 octets, suppression du premier octet, plafond 4096 :

| Période | Octets réutilisés sur 65535 | Taille maximale observée |
|---:|---:|---:|
| 1 | 61440 | 4096 |
| 2 | 61440 | 4096 |
| 17 | 65280 | 4080 |
| 63 | 61425 | 4095 |

Réutilisation logique : somme des longueurs des chunks du suffixe dont les octets complets apparaissent parmi les chunks de base ; pas un taux de déduplication globale ni un avantage face à FastCDC. Le motif canonique reste identique après suppression d'un octet.

Pour 8192 octets, fusion pondérée après 16 passes :

| Données | Nœuds restants | Taille maximale |
|---|---:|---:|
| Aléatoires (graine 61095) | 91 | 254 |
| Constantes | 8192 | 1 |
| Période 17 | 480 | 36 |

Contre-exemple formel : sur une suite uniforme d'identités égales, toutes les couleurs sont égales à chaque passe. Aucune paire 0→1 n'existe ; aucun progrès quel que soit le nombre de passes. La limite supérieure de poids n'est donc pas suffisante. Ne pas adopter ce mécanisme seul.

## Suite

Étudier la détection des runs maximaux internes (chevauchements, choix canonique, frontière de région), avec oracle exact et corpus adverses. Pour la hiérarchie : étudier une alternance explicite de compression de répétitions et de paires, et prouver une borne de progression ou un arrêt utile ; comparer à la recompression restreinte et à Chonkers avant toute invention revendiquée. Mesurer ensuite les distributions et la réutilisation à tailles empiriques comparables avec FastCDC, y compris les petits fragments terminaux. L'identité logique et la matérialisation physique demeurent distinctes.
