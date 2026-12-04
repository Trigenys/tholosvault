# H-CDC-C — niveaux fixes et localité mesurée

Sources : recompression restreinte https://doi.org/10.1137/23M1567618 ; signature encoding https://doi.org/10.1016/J.DAM.2019.01.014 ; stable local consistency https://doi.org/10.4230/LIPIcs.SEA.2025.14 ; Chonkers https://arxiv.org/abs/2509.11121. Le pilote n'est pas une reproduction de ces méthodes.

Calendrier fixe : limites 1,2,4,...,256 octets, douze phases par niveau, 108 phases indépendantes du contenu global. RLE maximal des tokens dont la longueur est admissible ; le token répétitif logique peut dépasser le plafond, auquel cas il est figé. Les autres paires adjacentes de couleur 0→1 (SHA256 du contenu et numéro de niveau/phase) fusionnent si le poids cumulé est admissible. Aucune garantie de contraction à chaque phase : calendrier fini, non saturation. Les tokens sont des copies d'octets, non un DAG compact. Pas de preuve de localité logique en octets ; une répétition arbitrairement longue peut changer en totalité. Deux matérialisations : coupes de taille cap à partir du début de chaque token, ou alignement de la phase sur le motif canonique de période minimale (KMP) puis multiples entiers du motif <=cap. Les deux gardent les petits fragments terminaux. Aucun changement de format.

Mesure : remappage exact des frontières intérieures hors intervalle remplacé et jonctions, EOF exclu ; rayon = distance maximale d'une frontière perdue ou nouvelle à la jonction d'édition la plus proche selon son côté. Zéro signifie aucune différence hors jonctions, pas une preuve de localité. Réutilisation logique = somme des longueurs des chunks de la version cible dont les octets complets apparaissent dans la base, doublons inclus. Ne mesure ni débit ni économie réseau.

## Exécution locale Python (4 décembre 2026)

2040 cas (510 mots binaires de longueur 1..8, quatre plafonds 1/2/4/8, deux phases par niveau) : reconstruction, plafond physique et déterminisme. Quatre corpus 8192 octets, graine 61097, plafond 256, 12 phases par niveau, insertion/suppression/substitution de 127 octets au milieu. Rayons en octets : logique / physique positionnelle / physique alignée.

| Corpus | Insertion | Suppression | Substitution |
|---|---|---|---|
| Aléatoire | 0/0/0 | 0/0/0 | 134/134/134 |
| Constant | 0/0/0 | 0/3840/3840 | 0/3840/3840 |
| Période 17 | 26/3865/3860 | 26/3857/3852 | 26/3840/3835 |
| Mixte | 0/2819/3060 | 3/2818/2924 | 2/2818/2924 |

Nœuds logiques : 44/1/3/13 ; chunks physiques positionnels : 44/32/34/36. Moyenne : 186,18/256/240,94/227,56 octets. La réutilisation exacte du corpus période 17 après insertion est 92,91 % positionnelle et 92,79 % alignée. L'alignement ne résout pas la phase des multiples de période : par exemple une région uniforme sans ancre distinctive ne peut pas retrouver les mêmes positions de coupe après suppression arbitraire. Sur période 17, rayon logique observé 26 contre physique 3865. Ces chiffres ne sont pas des bornes théoriques.

## Décision de recherche

Ne pas présenter une matérialisation physique comme localement stable du seul fait de la stabilité logique. Étudier une représentation paramétrique de répétition (motif/phase/longueur) conservée comme objet logique, matérialisation virtuelle à la lecture, et vérification exacte du contenu ; ne pas créer un chunk physique hors limite ni modifier ChunkId. Comparer les coûts et identités aux références FastCDC sur corpus #80, à tailles empiriques comparables. Pas de benchmark de performance ni nouveauté établie.
