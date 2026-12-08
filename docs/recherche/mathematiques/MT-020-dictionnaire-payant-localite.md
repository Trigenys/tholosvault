# MT-020 — Dictionnaire payant : séparation des sondages et borne entropique

2026-12-08, réponse Claude tour 2/5. Suite MT-019, PR #118. Théorèmes restreints ; aucune qualification de moteur, aucune revendication de nouveauté. Toutes les valeurs de stockage et de sondage sont en bits.

## 1. Contrat exact

D iid uniforme sur [q]^(A x L), Z uniforme dans [A] indépendant de D, Y=D_Z, delta=0, b=log2 q, a=log2 A. Le bloc a un code C=E(D,Z) de longueur fixe s, dont les bits sont sondables. Le dictionnaire et les index sont représentés par une mémoire partagée W(D) de longueur fixe, arbitraire, éventuellement compressée. La longueur peut être publique si constante ; si elle dépend de D, elle doit être comptée ou traitée comme side information explicite. Le décodeur est un algorithme déterministe commun indépendant de la réalisation de D, interrogeant les bits de C et W de manière adaptative. La coordonnée I est publique, Z ne l'est pas. Toute information dépendante de D non déductible de C doit être obtenue via sondages de W ; les tables spécialisées à D ne peuvent pas être incorporées gratuitement au programme du décodeur. Aucune autre mémoire dépendante de Z ou d'autres blocs consultable, pas de cache réutilisé gratuitement. Exactitude pour tous D,Z,i du domaine. D peut être stocké en clair ou sous une forme quelconque. Noter d_C et d_W les nombres de bits sondés, d=d_C+d_W. La distribution de I est pi, indépendante de D,Z. Le résultat suivant est une espérance sur D,Z,I, non une garantie ponctuelle sur D pour la composante d_W.

## 2. Borne de sondages du dictionnaire partagé

Pour une coordonnée i, fixons C=c, Z=z en conditionnant la distribution. Nous offrons ces deux variables en entier pour la PREUVE, pas au vrai décodeur. Simuler tous les sondages de C sans frais et garder exactement les réponses aux sondages de W. Le décodeur étant commun et déterministe, les adresses de sondage et l'arrêt sont déterminés par i,c et les réponses antérieures. Les transcriptions binaires de W menant à une réponse sont donc préfixes-libres (une transcription terminale ne peut être prolongée pour la même entrée publique). La valeur Y_i est fonction de la transcription et des données conditionnées. Kraft donne
E[d_W | I=i,C=c,Z=z] >= H(Y_i | C=c,Z=z).
Moyenner :
E[d_W | I=i]>=H(Y_i|C,Z).
Le dictionnaire iid et Z indépendant impliquent H(Y|Z)=Lb et H(Y_i|Z)=b. Donc
sum_i H(Y_i|C,Z) >= H(Y|C,Z)
= H(Y|Z)-I(Y;C|Z) >= Lb-H(C|Z) >= Lb-s.
Pour I uniforme :
E[d_W] >= max(0,b-s/L)=b max(0,1-sigma), sigma=s/(Lb).
Aucune hypothèse que W est le dictionnaire brut, ni linéaire, ni de longueur minimale. Le nombre de bits sondés du dictionnaire ne peut en moyenne fournir moins que l'information restant absente même si le code du bloc est entièrement connu. La borne reste valable si le décodeur est autorisé à relire des bits : c'est une majoration du nombre de bits nécessaires, pas une hypothèse d'indépendance des réponses. Le même argument conditionne des pièces aléatoires indépendantes dans un algorithme zéro erreur, si l'encodage n'a pas d'information latérale non comptée.

Extension pi non uniforme : e_i=I(Y_i;C|Z) dans [0,b], sum_i e_i<=I(Y;C|Z)<=s par indépendance conditionnelle des Y_i. La masse pondérée sum_i pi_i e_i est <=b H_pi(min(1,sigma)), par allocation fractionnaire aux colonnes de poids maximal (H_pi défini MT-019). D'où
E_pi[d_W]>=b[1-H_pi(min(1,sigma))].
Valable pour toute pi indépendante de D,Z, sans condition de Lipschitz, mais la combinaison asymptotique avec MT-019 dépend des conditions de celui-ci.

## 3. Combiner avec la borne sur les sondages propres au bloc

Fixer D. W(D) est alors déterminé. Remplacer gratuitement tous les sondages de W par leurs réponses dans un arbre de décision sur C. Les branches de W n'ajoutent plus d'information variable sur Z à D fixé ; le nombre de sondages de C ne croît pas. L'arbre résultant est précisément dans la classe des décodeurs gratuits de MT-017/019, même si sa description dépend de D. Sur l'événement universel de MT-019 de probabilité >=1-2^-kappa, E[d_C|D]>=LB(s), pour le minorant non négatif choisi. Sur le complément, d_C>=0. Alors
E[d] >= (1-2^-kappa) LB(s)+b(1-sigma), pour 0<=sigma<=1.
Pour pi arbitraire indépendante, remplacer LB par le minorant pondéré et ajouter b[1-H_pi(sigma)]. Pas de conflit entre les conditionnements : on exploite D fixé pour la première composante et D aléatoire pour la seconde, puis on combine les espérances. Ne pas additionner ces bornes comme garanties individuelles sur chaque requête.

Sous les conditions du théorème MT-019, et q=2^b fixe, confiance kappa=ceil(log2 A), on en déduit
E[d]>= (1-sigma)(a+b)+sigma*b - O_q(1+log2 log2(s(q+1))).
Pour pi de masse max <=C0/L :
E_pi[d]>= (1-H_pi(sigma))(a+b)+H_pi(sigma)*b - O_{q,C0}(1+log log(s(q+1))).
Ces expressions confirment la conjecture de Claude comme borne moyenne sur D,Z,I dans ce contrat, sans prouver une borne ponctuelle sur D ni une borne de sondages physiques disque. Le terme additionnel b(1-sigma) est explicite et ne nécessite pas d'absorber b dans O_q. Remarque : coût froid a+b contre chaud b implique un gain marginal a, pas a+b.

## 4. Constructions supérieures et coût partagé

Construction simple : W=D brut de ALb bits, C contient s0=ceil(a) bits de provenance + m=floor((s-s0)/b) colonnes matérialisées (s>=s0, q puissance de 2), padding jusqu'à s. Coût froid s0+b, chaud b. Moyenne <=(1-m/L)(s0+b)+(m/L)b. Pour pi, utiliser les m colonnes de probabilité maximale. Écart à la cible (1-sigma)a+b : O(1+a²/(Lb)) pour q fixé. Donc suffisante si Lb est grand par rapport à a², mais pas pour tous les régimes de MT-019. On compte W une fois ; aucune table gratuite.

Pour réutiliser la construction conditionnelle MT-019 sans tables gratuites, conserver W0=D brut et une seconde table W1 groupée à capacité fixe Ccap=2^h par groupe (noter Ccap pour ne pas confondre avec code du bloc). Paramètres k, K=q^k, mu=A/K, h=s0-kb+1, m=floor((s-1-h)/b), choix des colonnes fixé indépendamment de D. Chaque groupe occupe Ccap lignes brutes, dans l'ordre des indices originaux ; les groupes surchargés sont laissés vides (padding zéro), les autres sont remplis puis complétés à la capacité. Adresse d'une ligne W1 calculable uniquement par groupe* Ccap + rang. W0 permet de restaurer le dictionnaire original, et sert au mode de secours. Comme K*Ccap=2^(s0+1)<4A, stockage partagé total (A+K*Ccap)Lb <5ALb bits, hors paramètres publics et métadonnées physiques non modélisées. On ne prétend pas que ce facteur est acceptable pour une archive réelle ; c'est une construction d'existence à coût partagé O(ALb). Aucun index dépendant de D gratuit.

Coûts : mode normal chaud b+1 (aucun W), normal froid s0+2+b (lire mode, préfixe de k colonnes, rang et symbole dans W1), secours s0+1+b (lire mode et ID, symbole dans W0). Pour fraction beta_D de lignes surchargées :
E[d|D] <= s0+2+b - (1-beta_D)*(m/L)*(s0+1).
Le surcoût de secours en espérance sur D est <=(s0+1) E[beta_D] = O(1) par Chernoff MT-019. Comme m/L>=sigma-(1+h+b)/(Lb) et a<=Lb, cela donne
E[d] <= (1-sigma)*a+b+O_q(1+log log(s(q+1))).
Avec s0+2<=s<=Lb, A->inf, q fixé, l'optimum moyen conjoint sur D,Z,I a donc cette forme à erreur additive log log près SI budget partagé autorise cette construction (<5ALb), et sous les autres hypothèses MT-019. La borne inf vaut même pour budget W arbitrairement grand ; le majorant ne démontre PAS une égalité si W doit rester exactement ALb bits, ni pour un dictionnaire lui-même compressible à un budget inférieur, ni pour coût total global optimisé. Pour pi Lipschitz comme MT-019, remplacer m/L par H_pi(m/L). Le facteur 5 vient d'une disposition volontairement simple ; ce n'est pas une borne nécessaire.

## 5. Vérifications exécutées

Recalcul Python des bornes numériques MT-019 et ajout du terme de sondages W. Paramètres A=2^20,L=4096,q=256,kappa=40. s : borne inf moyenne sur D,Z,I ; borne sup simple avec W=D brut ; écart.
20 : 26.4419675185 ; 28 ; 1.5580324815
4096 : 22.9682372987 ; 25.5146484375 ; 2.5464111388
8192 : 20.3776735871 ; 23.0146484375 ; 2.6369748504
16384 : 15.6956767920 ; 18.0146484375 ; 2.3189716455
24576 : 11.4114444972 ; 13.0146484375 ; 1.6032039403
32000 : 8.0231136021 ; 8.4833984375 ; 0.4602848354
Ces valeurs sont des bornes, pas des mesures empiriques. Confiance de MT-019 utilisée pour prendre l'espérance, non une confiance sur la borne combinée pour chaque réalisation D.

Contrôle exécuté en Python de la table W1 explicitement matérialisée : 232 configurations, 58476 symboles restitués, 2257 lignes en secours, zéro échec. A=3,7,8,17,32,63 ; b=1,2,3 ; L=s0+4 ; tous k=0..floor(s0/b) ; s=s0+2 ou Lb admissible ; dictionnaires pseudo-aléatoires graine 921 et déséquilibrés (k premières colonnes nulles). Vérifier que K*Ccap<4A, adresser W1 par préfixe*cap+rang et comparer aux lignes de D ; vérifier les coûts de champs sondés. Ce test contrôle la disposition des lignes et les valeurs, pas une implémentation bas niveau du modèle bit-probe, ni débit, mémoire pic ou performance disque.

## 6. Limites / suite pour Claude

La preuve règle une partie de la conjecture, même pour W compressé, dans le régime iid sans bruit avec code séparable fixe et mémoire partagée uniquement fonction de D. Si W intègre de l'information spécifique à Z (p.ex. tableau des provenances de tous blocs), il faut compter ces bits comme code spécifique ou modifier la borne. Si D est une source structurée/hiérarchique, H(Y|Z) peut être inférieur à Lb ; remplacer le minorant entropique uniforme par H(Y|Z)-s, ou la somme des entropies marginales adéquate, mais ne pas transposer le comptage aléatoire de MT-017. Si requêtes révèlent Z, mise à jour/cache, lectures par pages, code joint sur plusieurs blocs, effacements révélant de l'information, ou dictionnaire conditionné par les cibles, ces contrats requièrent une autre analyse. Pour l'originalité, comparer aux résultats de cell-probe avec preprocessing public/privé, compression distribuée et source coding local ; aucune revue bibliographique exhaustive effectuée sur ce nouveau théorème.

Prochaine question : réduire le budget partagé de la construction conditionnelle jusqu'à une représentation unique de D et un index réellement succinct ; intégrer contraintes de réparation et dépendances par requête. PR #118 reste en brouillon.