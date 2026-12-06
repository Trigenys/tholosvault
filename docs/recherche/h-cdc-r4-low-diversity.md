# H-CDC-R4 — seconde empreinte pour les alphabets réduits

## Situation

R1 fusionné par #104 (CI 47631946764, sept jobs verts). R3 : CI
47632228161, benchmarks Linux/Windows conformes, 56 agrégats, 32
tests Python. Les deux jobs Rust échouaient sur rustfmt ; correction
558ae4b3, CI 47641168400 à vérifier. Pas de fusion prématurée.

R3 reproduit les résultats Python sur les 56 fichiers. Il restaure
la réutilisation des constantes et des zéros (83,333 %), améliore
p17 (49,999 %), mais p4096 ralentit (Linux 2634,87 vs R1 3381,11
Mio/s), et low4 reste derrière FastCDC (68,681 vs 73,670 %).
La comparaison est en mémoire, à tailles empiriques différentes.

## Hypothèse et implémentation

Une fenêtre de huit octets ne peut représenter que 4^8 = 65536
configurations lorsque l'alphabet comporte quatre symboles.
Sous hypothèse d'un score uniforme, le seuil primaire 50535
sélectionnerait en moyenne environ 0,77 configuration dans cet
univers ; ce n'est pas une garantie de présence d'une ancre.
Étendre la fenêtre à 16 octets donne jusqu'à 4^16 configurations,
sans garantir une distribution uniforme des scores.

R4 conserve R3, y compris priorité des ancres primaires et repli
périodique. Si aucun de ces deux mécanismes n'aboutit avant max,
et si les 8192 derniers octets de la fenêtre contiennent 2..4
valeurs distinctes, rechercher la première ancre secondaire
dans [min,max]. Score16 = mix32(score8(gauche) XOR rotation7
(score8(droite)) XOR 0x243f6a88). Seuil secondaire 38967.
Si aucune ancre secondaire, repli au minimum R1. Le test de
diversité est déterministe, borné, n'est pas une mesure d'entropie
et peut changer avec une édition éloignée de l'ancre sélectionnée.
Ne pas promettre la localité absolue. La seconde recherche est
scalaire dans les deux variantes ; elle pourrait coûter cher.
Profil min >=16, couverture exacte et plafond inchangés.

## Mesures locales réelles — NumPy 2.3.5

Pilote : python bench/tools/low_diversity_r4_probe.py.
Calibration sur 3 suites indépendantes de 4 Mio uniformes sur
0..3, graines NumPy 61201..61203 ; cible fixée à la moyenne FastCDC
low4 déjà mesurée en CI (149796,571 octets), grille 49 seuils
2^b, b=13..19, écart absolu minimal, tie seuil le plus petit.
Seuil 38967 : moyenne train 151601,349, validation indépendante
61211..61213 148034,259. R3 respectivement 202950,194 et
206277,246. Validation de taille à −1,18 % de la cible.

Le pilote reconstruit Xorshift et le corpus CI (valeur dorée),
42 transitions et un lot de 84 transitions sur nouvelles graines
61221..61223, 2 Mio, ajout de substitution. SHA256 + longueur
pour réutilisation logique. Moyennes calculées en incluant EOF.

| Catégorie | R3 CI % | R4 CI % | R3 lot 2 % | R4 lot 2 % |
|---|---:|---:|---:|---:|
| zero | 83,333 | 83,333 | 90,625 | 90,625 |
| constant | 83,333 | 83,333 | 90,625 | 90,625 |
| period17 | 49,999 | 49,999 | 78,124 | 78,124 |
| period4096 | 66,504 | 66,504 | 84,300 | 84,300 |
| low4 | 68,681 | 75,624 | 87,355 | 87,497 |
| random | 82,229 | 82,229 | 90,885 | 90,885 |
| mixed | 73,121 | 73,121 | 88,501 | 88,501 |

Low4 CI : moyenne R3 209715,2, R4 161319,4 octets (7,69 %
au-dessus de FastCDC CI 149796,6, donc hors tolérance 5 %).
30 sauvetages dans les versions éditées et 10 dans les bases.
Lot 2 : moyenne R3 196608, R4 161319,4, 110 sauvetages dans
les versions éditées et 28 dans les bases. Autres catégories :
aucun sauvetage et mêmes métriques. Les gains sont modestes
sur le lot 2 et peuvent en partie résulter de chunks plus petits.
Ne pas revendiquer supériorité à granularité comparable.

## Qualification native

Dix algorithmes dans --ranked ; R1, R3 et R4 ont chacun un chemin
scalaire et accéléré, égalité des frontières et des métriques
obligatoire. Vecteurs de score et frontières low4 seed11
indépendants figés dans un test Rust. CI requise, pas de compilateur
Rust local, aucun débit R4 annoncé. R4 empilé sur #105 : ne pas
fusionner avant R3 et validation. Prochain : coût du rescannage,
optimisation périodique p4096 et secondaire, contrôle de moyenne
par catégorie et qualification streaming. Aucun changement de
production ni nouveauté revendiquée.
