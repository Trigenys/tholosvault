# H-CDC-R4 — optimisation exacte des replis

## Point de départ

#105 fusionnée après CI 47641168400 verte (7 jobs).
#106 CI 47641328862 : les deux benchmarks passent, 32 tests Python
et 70 agrégats. R4 reproduit la réutilisation low4 de 75,624 %,
contre FastCDC 73,670 % et R3 68,681 %, mais à granularité différente.
Débit low4 Linux R4 297,38 vs FastCDC 3157,24 Mio/s ; Windows
406,49 vs 3790,21 Mio/s. La recherche secondaire scalaire constitue
un goulet d'étranglement. Deux écarts rustfmt corrigés dans b58a9d0,
nouvelle CI à confirmer.

## Variante R4 optimisée, sémantique inchangée

Le chemin scalaire et le chemin AVX2 historique restent des témoins.
Le nouveau backend traite huit scores secondaires en parallèle.
Les huit scores primaires de droite sont réutilisés comme partie
gauche du lot suivant ; fin scalaire, première ancre sélectionnée
par bit de poids faible du masque. Les chargements non alignés
restent dans les bornes. Le filtre de période examine 32 premiers
octets possibles par vecteur, puis vérifie les huit octets de
préfixe, et seulement ensuite la période entière. Les candidats
sont vérifiés dans le même ordre, limite huit identique. Rotation
de Booth sans modulo dans la boucle : i+k et j+k <2*p, une
soustraction conditionnelle suffit. Détection runtime AVX2,
fallback scalaire ; ni score ni paramètres ni frontières modifiés.
Aucune nouvelle heuristique, aucune amélioration de réutilisation
attendue. Pas d'optimisation NEON dans cette tranche.

## Pilote C++ exécuté localement le 6 décembre 2026

AMD EPYC 9V74, g++ -O3 -std=c++17, AVX2 runtime.
469440 comparaisons de recherche secondaire (5 types, longueurs
16..1024, limites variées et quatre seuils), 24576 comparaisons
de replis périodiques (p=1..4096, trois motifs, perturbation).
Toutes conformes aux fonctions scalaires du pilote.
Médianes de cinq répétitions : recherche secondaire sur fenêtres
fixes de 256 Kio dans 16 Mio low4, 760,127 -> 6567,76 Mio/s
(octets des fenêtres d'entrée, pas débit CDC complet : arrêts
anticipés, une recherche par fenêtre). Période17 : 0,184190 ->
0,133005 microseconde par appel ; période4096 : 30,0193 ->
11,5652 microsecondes. 10000 appels par lot, cache chaud.
Résultats de microbench C++, pas Rust, ni comparaison FastCDC.
Source reproduite : bench/tools/r4_fallback_avx2_probe.cpp ; g++ 14.2.0 (Debian 14.2.0-19), commande g++ -O3 -std=c++17 bench/tools/r4_fallback_avx2_probe.cpp -o r4_fallback_probe. SHA256 du fichier local exécuté : 7d1c85f1286d84e0194fe866baaeda55ac367dfd7030d6d3cc6673f88890c305 ; vérifier l'identité de la copie versionnée avant réutilisation.

## Qualification

Onze méthodes dans --ranked, égalité obligatoire de R4 scalaire,
R4 accéléré historique et R4 optimisé, y compris les frontières,
réutilisation et localité. Tests différentiels Rust dédiés.
CI doit compiler et mesurer sous Linux/Windows ; aucun débit
Rust optimisé connu. Ne pas fusionner avant #106 et CI verte.
Pas de modification de production. Prochain : streaming, contrôle
des tailles empiriques, comparaison sur corpus longs et réels.
