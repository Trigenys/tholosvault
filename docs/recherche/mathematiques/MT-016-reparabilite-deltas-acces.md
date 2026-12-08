# MT-016 — Deltas parcimonieux, effacements et accès local : bornes et contre-exemples

Date 2026-12-08. Suite MT-014, revue Claude nouvelle session. MT-015 réservé au chantier Claude sur source à dictionnaire et décodage local ; aucun document MT-015 créé ici. Modèles restreints, aucune originalité revendiquée, aucune modification moteur.

## 1. Antériorités et portée
Harshan, Datta, Oggier, *Compressed Differential Erasure Codes for Efficient Archival of Versioned Data*, https://arxiv.org/abs/1503.05434. Texte intégral HTML servi via arXiv, introduction, §1.1 Proposition 1, §2.1, §2.2 et extraits §5-7 consultés, pas audit de toutes les preuves. Pour z gamma-parcimonieux, mesure linéaire de 2 gamma symboles avec toute famille de 2 gamma colonnes indépendante, puis code à effacement. Versionnement avant/arrière, niveaux de parcimonie, placement, padding pour changements de longueur. Gains jusqu'à 60% rapportés sur workloads synthétiques, non reproduits. Accès individuel peut être plus cher malgré économie globale. Ce travail anticipe le codage différentiel parcimonieux protégé. Publication journal : https://research.birmingham.ac.uk/en/publications/differential-erasure-codes-for-efficient-archival-of-versioned-da/ (notice). Les garanties LRC (Gopalan et al., https://eccc.weizmann.ac.il/report/2011/100/) et régénérants (Dimakis et al., https://arxiv.org/abs/0803.0632) concernent d'autres contrats, p.ex. réparation de coordonnées physiques ou bande passante distribuée. Ne pas importer leurs bornes sans vérifier le modèle. Résumés consultés, pas revue intégrale.

## 2. Borne de comptage pour un delta protégé (base connue et intacte)

Source X de n symboles, cible X+z, z dans F_q^n avec wt(z)<=s. Le support de l'ensemble D_s est M_s=sum_{j=0}^s C(n,j)(q-1)^j. Les termes sont disjoints par poids. Toute représentation de longueur fixe N symboles du même alphabet q tolérant l'effacement arbitraire de f symboles (positions connues) doit être injective sur D_s après restriction aux N-f survivants. Sinon deux deltas distincts donnent la même observation et la même base, mais deux cibles différentes. Donc q^(N-f)>=M_s et N>=f+ceil(log_q M_s). La borne ne suppose pas de linéarité. Elle est atteignable abstraitement si un code MDS de longueur N et dimension K=ceil(log_q M_s) existe : numéroter D_s de 0 à M_s-1, représenter le rang sur K symboles, appliquer le code MDS. Les paramètres et la base sont connus ; coûts du ranking, identification des effacements, accès local, stockage des en-têtes exclus. Si N dépasse les longueurs de code admissibles sur F_q, ne pas annoncer l'égalité ; utiliser un autre alphabet avec conversion de coûts ou une autre construction.

n=131072 octets, q=256, s=13 : log2 M_s=292.3898417234491 bits ; exactement s : 292.3898411622621 bits. K=ceil(log2 M_s/8)=37 symboles octet. f=2 effacements arbitraires de symboles octets : N>=39 octets et RS(39,37) sur GF(256) réalise ce contrat (rang combinatoire + MDS). Cette borne concerne seulement le résidu, base intacte et fournie gratuitement, paramètres connus, 2 octets effacés connus, pas deux disques ou deux fragments de taille arbitraire. Ne pas confondre avec entropie moyenne du canal Bernoulli ni protection des métadonnées.

## 3. Condition exacte pour un encodeur linéaire

Pour source z dans D_s sur le corps F_q, H matrice N x n, E ensemble des lignes effacées, A=H_survivantes. Injectivité sur D_s iff ker A ne contient aucun vecteur non nul de poids <=min(2s,n). Preuve : collision z,z' implique h=z-z' de poids <=2s. Réciproquement, partitionner le support d'un h de poids <=2s en deux parties de taille <=s ; poser z égal à h sur la première, z' égal à -h sur la seconde, zéro ailleurs. Alors z-z'=h, collision. La condition équivaut à l'indépendance de toute famille de min(2s,n) colonnes. Si 2s<=n, nécessite N-f>=2s, donc N>=2s+f. Ce minorant peut être plus faible que le comptage sur petit alphabet ; prendre les deux. Une matrice Cauchy N x n sur un corps de taille >=N+n (points distincts) rend chaque sous-matrice carrée inversible et réalise la condition pour N=2s+f. Ceci est une construction classique, proche de la Proposition 1 DEC ; pas original. Une grande extension de corps augmente la largeur des symboles et change l'ensemble des sources ; ne pas assimiler 2s symboles de grande taille à 2s octets.

## 4. Théorème de non-localité d'un code dense (lien MT-015)

Hypothèses : alphabet complet F_q, delta quelconque de poids <=s, n>=2s, H une matrice Cauchy de N>=2s lignes ; base disponible. Requête : restituer exactement z_j. Décodage NON ADAPTATIF qui lit un sous-ensemble fixe de r<2s lignes de H, choisi en fonction de j et éventuellement de la position des effacements, mais pas de z. Montrer que ce sous-ensemble ne suffit pour aucune coordonnée j.

r=0 : z=0 et z'=e_j donnent deux résultats distincts. Pour 1<=r<2s, choisir r colonnes distinctes de j (n>=2s>r). La sous-matrice carrée de ces colonnes et des r lignes lues est inversible. Ces colonnes engendrent F_q^r, donc la colonne j est combinaison linéaire de celles-ci. Construire h avec h_j=1, coefficients opposés sur les r autres colonnes, zéro ailleurs. Alors A h=0, wt(h)<=r+1<=2s. Partitionner son support comme au §3 en deux deltas z,z' de poids <=s. Ils ont les mêmes valeurs sondées et z_j != z'_j. Aucun décodeur (même non linéaire) de ces observations ne peut répondre exactement à la coordonnée pour tous les deltas. Donc au moins 2s lectures de symboles de mesure sont nécessaires dans ce modèle non adaptatif. Suffisance : 2s lignes permettent de reconstruire tout delta, par §3. La borne est ainsi exacte pour le nombre de symboles de mesure, sous hypothèses. Ne porte pas sur les décodeurs adaptatifs, index auxiliaires, ensembles de deltas limités à un sous-alphabet, codes non Cauchy ni espérance sous distribution. Si une parité externe est utilisée plutôt qu'une Cauchy directe, vérifier les sous-matrices réellement sondées ; ne pas transférer la preuve automatiquement.

Conséquence : une construction de compression parcimonieuse robuste peut être optimale en nombre de mesures dans sa classe mais nécessiter la récupération de tout le résidu pour un octet. Représentation dispersée consultable MT-009 + protection par régions est un concurrent, avec coûts d'index, en-têtes et parité. Il faut optimiser ensemble le stockage, l'accès local normal et dégradé et les réparations. Aucun minorant universel sur le problème MT-015 n'est établi par ce théorème restreint.

## 5. Criticité : glouton sous objectif réel, même avec coûts égaux

Pour des dépendances indispensables et unités u placées en domaines indépendants entre elles ET entre copies, probabilité de survie de f = prod_{u in U_f}(1-p^{r_u}). Risque exact L=sum_f w_f (1-prod_{u in U_f}(1-p^{r_u})). La réduction obtenue en ajoutant une copie de u vaut (1-p)p^{r_u} sum_{f:u in U_f} w_f prod_{v in U_f,v!=u}(1-p^{r_v}). Contrairement à la réduction du majorant MT-014, le gain de protéger u augmente lorsque les autres dépendances d'un objet sont mieux protégées. Complémentarité, pas séparation.

Contre-exemple numérique : trois unités a,b,c de même coût, initialement une copie chacune, p=1/2, deux copies supplémentaires à allouer. Objet F dépend de a,b, poids 3 ; G dépend de c, poids 1.6. Risque initial 3*(1-.5*.5)+1.6*.5=3.05. Gain marginal initial sur a ou b : 3*.25*.5=.375 ; sur c : 1.6*.25=.4. Le glouton choisit c, puis a ou b (gain .375 contre .2 pour c). Risque final 2.275, gain .775. Choix a+b : risque 3*(1-.75*.75)+1.6*.5=2.1125, gain .9375. Énumération des 6 allocations de deux copies confirme a+b optimal. Le glouton pour le majorant séparable à coûts égaux reste valide dans son propre modèle, ne pas confondre avec objectif réel.

## 6. Interface mathématique avec MT-015

Séparer (i) accès normal à un objet logique, (ii) accès en mode dégradé après effacements, (iii) réparation de l'état physique pour rétablir les garanties. Une formulation générale : source Y tirée d'un modèle à dictionnaire D, encodeur E(Y) distribué en unités, scénario de panne e avec loi spécifiée, requête q avec loi spécifiée. Décodeur exact de q sur observations survivantes ou échec déclaré. Minimiser E[bits stockés] sous budgets de sondes normales et dégradées, risque logique pondéré E[L], coût de réparation et mémoire. D et métadonnées doivent être comptés/protégés s'ils ne sont pas un oracle externe ; préciser horizon, unité de sondage, placement, domaines, distribution et garanties zéro erreur vs erreur asymptotiquement faible. Borne élémentaire : si un ensemble S de survivants doit restituer tout Y (zéro erreur) alors H(Y|side info)<=H(E_S|side info)<=somme des capacités de S ; si f unités égales de b bits peuvent disparaître parmi N, H(Y|side info)<=(N-f)b. Ne pas déduire une borne de localité de ce seul argument. Le compromis entre localité et stockage reste ouvert dans ce modèle ; MT-009 est un budget/construction sous conditions, pas une borne d'index universelle. Comparer les modèles de codes de source à décodage local, LRC, DEC et RepEC+ avant toute revendication de nouveauté.

## 7. Contrôles effectivement exécutés Python

~~~python
import math,itertools
n,s,q=131072,13,256
M=sum(math.comb(n,j)*(q-1)**j for j in range(s+1))
print(math.log2(M),math.ceil(math.log2(M)/8))
p=.5
loss=lambda r:3*(1-(1-p**r[0])*(1-p**r[1]))+1.6*p**r[2]
print([(tuple(1+x for x in a),loss(tuple(1+x for x in a)))
       for a in itertools.product(range(3),repeat=3) if sum(a)==2])
q,n,s=11,5,2
H=[[pow((i-(4+j))%q,-1,q) for j in range(n)] for i in range(4)]
Z=[(0,)*n]
for t in range(1,s+1):
 for I in itertools.combinations(range(n),t):
  for V in itertools.product(range(1,q),repeat=t):
   z=[0]*n
   for j,v in zip(I,V):z[j]=v
   Z.append(tuple(z))
Y=[tuple(sum(a*b for a,b in zip(row,z))%q for row in H) for z in Z]
assert len(set(Y))==len(Z)
checks=0
for r in range(4):
 for I in itertools.combinations(range(4),r):
  for j in range(n):
   seen={};collision=False
   for z,y in zip(Z,Y):
    v=tuple(y[i] for i in I)
    if v in seen and seen[v]!=z[j]:collision=True;break
    seen[v]=z[j]
   assert collision
   checks+=1
print(len(Z),checks)
~~~

Sorties observées : 292.3898417234491, 37 ; minimum risque 2.1125 pour (2,2,1) ; 1051 deltas de poids <=2, tous distincts après 4 mesures ; 75 couples (sous-ensemble de moins de 4 mesures, coordonnée) avec une collision sur la coordonnée demandée. Ce sont vérifications finies, pas tests de performance ni de tolérance aux pannes du moteur.

## 8. Décision
Maintenir PR #118 en brouillon. Attendre la formulation MT-015 de Claude avant de figer un modèle unifié ; ceci signifie pas de travail asynchrone promis, pas de fusion ni benchmark entrepris. Prochaine question : protection des dépendances à accès local sous pannes corrélées, comparaison de codes source + protection séparée et protection conjointe. Vérifier antériorités sur codes à protection inégale, locally decodable source coding et versioned storage. Les résultats MT-016 ne prouvent ni nouveauté ni supériorité industrielle.
