# MT-001 — Limites du CDC exact et redondance conditionnelle

Statut : cahier théorique, résultats élémentaires démontrés sous hypothèses explicites ; nouveauté non revendiquée. Réf. #117, #94, programme R&D du 4 décembre. Aucun changement de production. R4 et FastCDC restent des témoins figés.

## 1. Problème

Corpus fini ordonné X=(X_1,...,X_m), X_i dans {0,...,255}*. Un encodeur et un décodeur satisfont D(E(X))=X. Minimiser la longueur totale de la représentation, références, métadonnées, base, index et parité inclus, sous budgets distincts d'encodage, mémoire, latence, amplification de lecture et récupération. Ne pas confondre entropie d'une source avec longueur minimale de toute instance.

**P1 (comptage).** Aucun encodeur injectif ne raccourcit strictement tous les mots binaires de longueur n : 2^n entrées contre 2^n-1 sorties de longueur <n. Ne démontre pas qu'un candidat ne peut jamais dominer une référence particulière, ni qu'une source structurée ne peut être comprimée.

## 2. Modèle de substitutions indépendantes

X est un bloc de n octets, Y sa copie modifiée. À chaque position indépendamment, conserver l'octet avec probabilité 1-p, sinon tirer uniformément un des 255 octets différents. Le décodeur dispose de X.

**P2.** P(Y=X)=(1-p)^n. Preuve : intersection des n événements indépendants de conservation. Pour p faible, log P=-np+O(np²). Ceci concerne la réutilisation exacte du même bloc, pas l'intégralité d'un CDC adaptatif ni les matches avec d'autres blocs.

**P3.** H(Y|X)=n[h_2(p)+p log2(255)] bits, avec h_2(p)=-p log2 p-(1-p)log2(1-p) et prolongement aux extrémités. Preuve : pour une valeur initiale, la distribution conditionnelle possède une masse 1-p et 255 masses p/255 ; par indépendance conditionnelle, les entropies s'additionnent. Pour un code conditionnel préfixe, la longueur moyenne en bits est au moins cette entropie (Kraft + Gibbs) ; il existe un code idéal de longueur moyenne <H+1 pour le bloc entier. Référence X, modèle partagé, index et contraintes système non compris.

Calcul analytique (pas mesure d'archive), n=131072:
| p | E[substitutions] | P(même bloc) | H(Y|X) octets |
|---|---:|---:|---:|
| 0.00001 | 1.31072 | 0.26962408884 | 4.26748834 |
| 0.0001 | 13.1072 | 0.00000202922745 | 37.23213000 |
| 0.001 | 131.072 | 1.116022e-57 | 317.88418948 |
Calculs numériques par math.log2 et exp(n*log1p(-p)).

**P4 (modèle exactement k substitutions).** Le nombre de Y à distance de Hamming k de X est N=C(n,k)*255^k : choisir les positions puis les nouvelles valeurs. Une représentation de longueur fixe capable de distinguer tous les Y requiert au moins ceil(log2 N) bits et cette longueur est atteignable abstraitement par numérotation des combinaisons et des valeurs. Avec n=131072 et k=13, log2 N≈292.389841 bits, soit 293 bits arrondis (37 octets). k et X connus du décodeur ; algorithme de ranking, accès et coût de référence non inclus. Pour un sous-bloc fixe de longueur l, probabilité de n'avoir aucune substitution : C(n-l,k)/C(n,k), n-l>=k, sinon 0. Les résultats changent sous edits groupés, insertions et suppressions ; aucune extrapolation à #115.

## 3. Hybridation et coût complet

Pour une famille d'actions contenant une représentation de référence b, si elles sont toutes admissibles, et si les coûts c(a) incluent toute surcharge, le minimum vérifie min_a c(a)<=c(b). Cette évidence ne prouve aucun avantage strict ni faisabilité du choix en ligne. Si le routeur paie un coût additionnel r, son bénéfice net est c(b)-c(a)-r. On ne choisit l'action que si l'écart couvre le coût et les contraintes. Pour une base déjà stockée, un delta direct d est avantageux en taille si |d|+surcoûts supplémentaires < coût de la représentation autonome. Si la base n'est pas déjà présente, intégrer son coût marginal et ses dépendances. Décodeur déterministe, références de profondeur <=1 dans le premier modèle, sans dépendance au routeur.

**Contre-exemple de séparabilité (modèle abstrait de coûts).** Deux objets possèdent chacun une option autonome de 6 unités, ou une option consistant en une référence de 1 unité à une base commune de 8 unités. Choix indépendant en imputant la base entière à chacun : 6+6=12 ; choix conjoint : 8+1+1=10. Les coûts locaux sans état de partage ne suffisent pas. Pas de preuve de NP-difficulté du problème réel à ce stade.

**P5 (ancre locale).** Si une candidature à la frontière i est déterminée exclusivement par une fonction déterministe du voisinage de rayon r (sans offset absolu, état ni contexte externe), deux voisinages identiques dans des versions remappées produisent la même candidature. Preuve : égalité des arguments de la fonction. Ne garantit pas l'égalité des frontières retenues : les contraintes min/max peuvent propager l'effet via la dernière coupure. Contre-exemple : flux constant sans ancres, coupures forcées chaque M octets ; insertion d'un octet au début décale les coupures relativement au contenu suffixe. Pas de borne uniforme de resynchronisation déduite des seules ancres.

## 4. Hypothèses ouvertes concurrentes

- H1 : exploiter la corrélation conditionnelle via des représentations directes + delta borné permet un gain net au-delà du CDC exact, lorsque la base est disponible et que le coût d'accès est borné. Dériver seuils avec bruit groupé et base non amortie.
- H2 : une représentation multi-échelle peut récupérer une part de la redondance perdue sans dépendances de delta, au prix d'un coût d'index. Dériver optimum de granularité et contre-exemples.
- H3 : politique hybride locale stable (FastCDC/R4/fixe), ou optimisation physique à identité stable ; établir une borne de regret et étudier les changements de contexte. Le minimum sur l'ensemble des actions n'implique pas la stabilité interversions.
- H4 : apprentissage du coût plutôt que des frontières. Rejeter si des règles déterministes suffisent. Étudier regret, distribution hors entraînement et coût d'inférence avant tout entraînement.

Prochain travail théorique : modèle de modifications dispersées vs groupées ; fonction taille/index/lecture ; extension aux insertions-suppressions via alignement et modèles d'édition ; comparaison de bornes pour H1/H2/H3. Pas de benchmark ni d'oracle implémenté dans cette session. Les propositions élémentaires ne sont pas des contributions originales certifiées, et ne prouvent aucun gain pratique.

## Sources de départ

- Shannon, A Mathematical Theory of Communication, 1948 : https://people.math.harvard.edu/~ctm/home/text/others/shannon/entropy/entropy.pdf
- Dynamic index and LZ factorization in compressed space, signature encoding : https://doi.org/10.1016/J.DAM.2019.01.014
- From Relative Compression to Hierarchical Compression, SEA 2026 : https://drops.dagstuhl.de/storage/00lipics/lipics-vol371-sea2026/html/LIPIcs.SEA.2026.7/LIPIcs.SEA.2026.7.html

Les deux dernières sources sont des pistes d'antériorité identifiées, pas encore une revue complète de leurs preuves.