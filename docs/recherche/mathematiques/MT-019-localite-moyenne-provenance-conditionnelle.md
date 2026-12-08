# MT-019 — Localité moyenne : sommation des queues, provenance conditionnelle et dictionnaire payant

2026-12-08. Revue Claude tour 1/5, suite MT-017/018, PR #118. Résultats théoriques proposés à la revue, pas de nouveauté certifiée, pas de benchmark industriel ni changement moteur. Modèle principal : D matrice A x L iid uniforme sur alphabet q, Z uniforme, coordonnée I uniforme et indépendante, delta=0, code séparable fixe de budget s bits, D et calcul gratuits, décodage exact. a=log2 A, s0=ceil(a), b=log2 q, sigma=s/(Lb). Pour les constructions, q=2^b avec b entier. Tous logs base 2 sauf ln. On distingue résultats par budget fixé et garanties simultanées.

## 1. Correction de la preuve proposée par Claude

Kraft donne E[d_i|D]>=H(D_{Z,i}|D), mais pas E[d_i|d_i<=r,D]>=log2 q. Exemple q=4 uniforme, code préfixe 0,10,110,111, moyenne 2.25, sous-ensemble rapide d<=1 de profondeur 1. Même si la marginale est parfaitement uniforme, la sélection par profondeur biaise la distribution. En outre, pour un D fixé, la distribution empirique de ses colonnes n'est pas forcément uniforme. Il faut remplacer la combinaison proposée par une borne sur les queues de profondeur, complétée si souhaité par Kraft sur les feuilles rapides.

## 2. Minorant par sommation des queues (preuve)

MT-017.2 : pour un seuil entier r>=0, famille de codes/arbres partiels, avec probabilité >=1-2^-kappa' sur D, simultanément pour tout schéma exact,
P(d<=r|D)<=min(1,eta_r),
eta_r=sigma+2^r*u/(A*b)+kappa'/(A*L*b),
u=log2(s(q+1)).
Cette propriété est uniforme sur les schémas ; pour la rendre simultanée sur r=0..R, prendre kappa'=kappa+ceil(log2(R+1)). Union des échecs <=2^-kappa. R et s déterminés avant D. Si plusieurs budgets sont demandés simultanément, union supplémentaire.

Identité pour entier non négatif d : E[d]=sum_{r>=0}P(d>r) par Tonelli (ou comptage point par point). Tronquer et sommer le minorant, même lorsque 1-eta est négatif :
E[d]>=(R+1)(1-sigma) - u*(2^(R+1)-1)/(A*b) - (R+1)*kappa'/(A*L*b).
Pour 0<=sigma<=1, choisir R=floor(log2(A/u))>=0 ; R+1>=a-log2 u, R+1<=a+1 (u>=1), u*2^(R+1)/A<=2. Alors
E[d]>=(1-sigma)(a-log2 u)-2/b-(a+1)*kappa'/(A*L*b).
Si R<0, la borne asymptotique ci-dessous suit trivialement de d>=0 puisque log2 u>a. Pour q fixé, et (a+1)*kappa'/(ALb)=O(1), cela donne
E[d]>= (1-sigma)*a+sigma*b - O_q(1+log2 log2(s(q+1))).
Le terme sigma*b est absorbé dans la constante q fixée ; pas une preuve uniforme si q croît. Ce minorant ne nécessite aucune hypothèse de profondeur minimale individuelle ni d'uniformité exacte des colonnes conditionnellement à D. Pas besoin d'un seuil choisi par D. Pour q fixé, on peut prendre kappa=ceil(a), échec O(1/A).

## 3. Raffinement numérique fini avec Kraft et concentration

Pour chaque colonne, si la masse maximale d'un symbole est pmax, la masse de chaque feuille exacte est <=pmax. Avec au plus 2^r feuilles à profondeur <=r, P(d<=r)<=min(1,eta_r,2^r*pmax). Si toutes les colonnes satisfont cette propriété, elle s'applique à la moyenne. Pour q=256, A=2^20,L=4096,kappa=40, choisir R=19, kappa'=kappa+1+ceil(log2(R+1))=46, ce qui réserve la moitié du risque aux queues. Pour chaque valeur/colonne, Chernoff multiplicatif sur Bin(A,1/q) : P(N>(1+epsilon)A/q)<=exp(-A epsilon²/(3q)) pour 0<=epsilon<=1. Union sur Lq cases, choisir epsilon=sqrt(3q*(ln(Lq)+(kappa+1)ln2)/A)=0.17597796912067545. Ainsi pmax=(1+epsilon)/q=0.004593663941877639. Échec total <=2^-40 par budget fixé.

Soit x_i masse rapide d<=r dans colonne i. Sur les feuilles rapides, distribution normalisée de masse <=pmax/x_i ; leur entropie >=log2(x_i/pmax). Kraft sur ces chemins préfixes donne E[d*1_fast|i]>=x_i log2(x_i/pmax) (convention 0log0=0). Jensen de x log x sur i donne E[d*1_fast]>=x log2(x/pmax) avec x moyenne des x_i. Les requêtes lentes contribuent >=(r+1)(1-x)+sum_{j=r+1}^R P(d>j). Pour r>=b+1 et q=2^b, la dérivée de x log2(x/pmax)+(r+1)(1-x) est log2(x/pmax)+1/ln2-(r+1)<0 pour x<=1 et pmax>=1/q. On peut donc substituer x<=xbar=min(1,eta_r,2^r*pmax) pour un minorant valide. Prendre le maximum sur ces r, la somme simple des queues et le minorant entropique -log2 pmax. Tous seuils sont couverts par le même événement de confiance.

Calculs Python effectués, budget : minorant renforcé, majorant simple provenance + m colonnes, avec m=floor((s-s0)/b) :
20 : 18.446850, 20.000000
4096 : 15.968237, 18.508789
8192 : 14.377674, 17.008789
16384 : 11.695677, 14.008789
24576 : 9.411444, 11.008789
32000 : 7.835614, 8.290039
Écart maximal de ces six cas ~2.6312 sondages (arrondi 2.64). Pas de mesure expérimentale sur un dictionnaire de 2^20 lignes.

## 4. Pourquoi la construction simple ne suffit pas en toute généralité

Stocker s0 bits de provenance et m=floor((s-s0)/b) colonnes en clair donne E[d]<=(1-m/L)*s0+(m/L)*b (si s0>=b). Par rapport à (1-sigma)*a+sigma*b, la perte additive peut être O(1+a²/(Lb)). Si Lb est très grand par rapport à a², cela est négligeable ; si Lb=Theta(a), cette différence peut être Theta(a), donc la construction simple ne prouve pas l'énoncé général. Il faut exploiter le fait que les valeurs des colonnes matérialisées apportent déjà de l'information sur Z.

## 5. Construction à provenance conditionnelle, mode de secours exact

Hypothèses q=2^b fixé, A assez grand, s0+2<=s<=Lb, D iid, requêtes uniformes, dictionnaire et tables de groupes gratuites. Poser M=16 ln(a+2), choisir k=floor(log_q(A/M)), avec A>=M et k>=0 ; K=q^k groupes (tous préfixes possibles des k premières colonnes), mu=A/K dans [M,qM). k<=L. Poser h=s0-k*b+1, capacité C=2^h>=2mu et C<4mu. Définir m=floor((s-1-h)/b), 0<=k<=m<=L puisque 1+kb+h=s0+2. Prendre les m premières colonnes comme colonnes chaudes (les k premières d'entre elles servent aussi à la provenance). Ordre des lignes dans chaque groupe canonique, p.ex. indice Z croissant.

Pour une ligne dont le groupe contient <=C lignes : mode 0, m symboles chauds sur mb bits, rang local sur h bits, padding jusqu'à s. Pour une ligne dans un groupe surchargé : mode 1, identifiant global Z sur s0 bits, padding jusqu'à s. Les deux modes tiennent dans s bits. Décodage exact :
- mode 0, i<m : lire drapeau et b bits de la colonne ;
- mode 0, i>=m : lire drapeau, kb bits des k colonnes, h bits du rang, puis retrouver D_Z,i dans le groupe identifié ;
- mode 1 : lire drapeau et s0 bits de provenance, consulter D.
Coûts respectifs <=b+1, s0+2, s0+1. Aucun besoin d'injection si des lignes identiques, mais la construction peut restituer leur indice grâce au rang local. Le code est fixe de longueur s et les exceptions ne sont jamais perdues.

Pour une ligne tirée uniformément et D aléatoire, taille du groupe N=1+Bin(A-1,1/K), pas Bin(A,1/K) (biais de taille). E_bad=P(N>C). Puisque C>=2mu, N>C implique Bin>=C>=2mu. Chernoff, p.ex. mgf au paramètre ln2, donne P_bad<=exp[-(2ln2-1)mu]<=exp(-mu/3)<=(a+2)^(-16/3). Soit beta_D fraction des lignes surchargées. E_D beta_D=P_bad. Markov suffit à obtenir beta_D<=1/a avec proba >=1-a*(a+2)^(-16/3). Pour une confiance plus forte : remplacer une ligne modifie le statut de surcharge dans au plus deux groupes, affectant au plus 2(C+1) lignes. Différences bornées de beta_D <=2(C+1)/A par ligne. McDiarmid donne
P(beta_D>E beta_D+1/a)<=exp[-A/(2 a²(C+1)²)].
Donc avec cette confiance beta_D<=2/a pour A assez grand. Seuil et paramètres déterminés avant D, même en cas de doublons.

Coût moyen conditionnel :
E[d|D]<=(s0+2) - (1-beta_D)*(m/L)*(s0+1-b).
Puisque m/L>=sigma-(1+h+b)/(Lb), a<=Lb et beta_D<=2/a, le majorant est <=(1-sigma)a+sigma*b+O_q(1+h). De plus h=s0-kb+1<=log2 M+b+2=O_q(1+log2 log2(a+2)), qui est O_q(1+log2 log2(s(q+1))) pour s>=s0. On a économisé la double transmission de provenance et des valeurs chaudes en utilisant un rang conditionnel, avec seulement deux bits supplémentaires par rapport à s0 comme condition suffisante d'existence (le h-bit rang remplace, et ne s'ajoute pas à, kb bits de provenance dans le mode normal).

Théorème MT-019 corrigé : pour q puissance de 2 fixée, A->inf, s0+2<=s<=Lb, modèle séparable δ=0, requêtes uniformes, D et calcul gratuits, code fixe et exact, avec forte probabilité (choisir κ=ceil(a) pour la borne inf, et union avec échec McDiarmid de la construction),
d_avg,opt(D;s)=(1-sigma)*a+sigma*b+O_q(1+log2 log2(s(q+1))).
Ne pas revendiquer l'égalité en général pour t=s-s0=0,1 : le minorant reste valable, la construction simple peut suffire si a²/(Lb)=O(1+log log s). Pas de preuve pour δ>0, coût de D non gratuit, pire cas, alphabets croissants, code global non séparable. Au bord s=Lb, le stockage direct donne d<=b, choisir le meilleur concurrent. L'originalité de la construction conditionnelle reste à examiner. Aucun avantage industriel prouvé.

## 6. Requêtes non uniformes

Soit pi_i distribution de colonnes indépendante de Z. Définir H_pi(x) masse des xL colonnes les plus demandées, avec fraction de la suivante (x dans [0,1]). Cette fonction est croissante, concave, H_pi(0)=0,H_pi(1)=1. Un ensemble de couples (Z,i) de fraction uniforme <=eta a une masse pondérée <=H_pi(min(1,eta)) : chaque colonne possède A couples de même poids pi_i/A, prendre d'abord les colonnes de poids maximal (relaxation fractionnaire). Le comptage uniforme donne donc
E_pi[d]>=sum_{r=0}^R [1-H_pi(min(1,eta_r))].
La construction conditionnelle peut matérialiser les m colonnes les plus chaudes, en choisir k parmi elles pour former les groupes, et obtenir E_pi[d]<=(s0+2)-(1-beta_D)*H_pi(m/L)*(s0+1-b). Si pi est fixée indépendamment de D, les préfixes des k colonnes restent iid uniformes pour l'analyse de surcharge. Pour pi arbitraire, ne pas annoncer un optimum général. Si L max_i pi_i<=C0 constant, H_pi est C0-Lipschitz. Dans la somme des queues remplacer H_pi(eta_r) par H_pi(sigma)+C0*(eta_r-sigma), puis sommer géométriquement. Dans la construction, H_pi(sigma)-H_pi(m/L)<=C0*(1+h+b)/(Lb). Même preuve donne d_avg,opt,pi=(1-H_pi(sigma))*a+H_pi(sigma)*b+O_{q,C0}(1+log log(s(q+1))) dans le même régime. Si requêtes concentrées arbitrairement, pi dépend de D/Z, caches dynamiques ou lectures par plages, ce résultat ne s'applique pas automatiquement. Le choix des colonnes chaudes est un théorème dans ce modèle restreint, pas une justification universelle du cache physique.

## 7. Dictionnaire payant et hiérarchie (interface avec prochain tour)

Ne pas assimiler a+b à un minorant général. Dans le schéma identifiant complet puis dictionnaire brut, coût s0+b sondages si lecture complète des deux champs. Un code matérialisant la coordonnée chaude peut ne jamais consulter le dictionnaire, contre-exemple à une addition universelle. Si les tables de groupes sont stockées physiquement, leur lookup, coût de construction et protection sont à compter ; notre modèle les rend gratuites.

Si l'archive doit préserver le dictionnaire complet D (y compris les bases inutilisées) ET B blocs Y_j=D_{Z_j}, δ=0, Z_j iid conditionnellement à D, alors H(D,Y_1..Y_B)=ALb+B H(Y|D). Pour D et Z tirés au hasard, multiplicité N_D(Y) du mot dans D, H(Z|Y,D)=E log2 N_D(Y). Conditionnellement à la ligne tirée, N_D(Y)=1+Bin(A-1,q^-L), donc par Jensen
ALb+B[a-log2(1+(A-1)/q^L)] <= H(D,Y_1..Y_B) <= ALb+B*a.
Borne sur coût moyen d'un code préfixe conjoint exact, ou entropie pour longueur fixe, pas coût de sondages. Si seules les données Y sont à préserver, D peut être une structure interne remplaçable : impossible d'imposer ALb comme coût minimal. Pour δ>0 utiliser l'identité MT-017, ambiguïté conditionnelle. Si D est réellement iid uniforme, son entropie est ALb ; une hiérarchie de dictionnaires structurés relève d'un autre modèle de source.

Pour une représentation en arbre/DAG acyclique, chaque requête traverse des nœuds jusqu'à un littéral ou racine. Soit H longueur du chemin effectivement visité, c_j coût additionnel de sondages au niveau j, sans double comptage/cache. E[d]=sum_j P(H>=j) E[c_j|H>=j] (ajouter lecture finale si elle n'est pas dans c_j). Une somme de log2 A_j est un coût de lecture des identifiants complets sous ce contrat explicite ; pas une borne générale. Si les identifiants successifs sont déterminés par le premier et une table gratuite, H(Z_1,..,Z_h)=H(Z_1) et non sum log A_j. Une substitution stockée comme valeur absolue peut arrêter la remontée ; une différence additive non absolue exige encore la base. Pour h niveaux de patch absolu iid avec probabilité δ que la coordonnée soit matérialisée à chaque niveau, P(visiter niveau j)=(1-δ)^(j-1), E[niveaux visités]=(1-(1-δ)^h)/δ pour δ>0, h pour δ=0. La racine est atteinte avec probabilité (1-δ)^h. Ce calcul ne couvre pas les indels, changements corrélés, requêtes en plage, ni coût de lookup du patch. Pour la réparabilité, les dépendances indispensables sont celles de la requête, non nécessairement toutes celles du bloc. Reprendre W_u de MT-014 à la granularité requête et scénario, y compris racines/index.

Antériorités : Bille, Gørtz, Puglisi, Tarnow, Hierarchical Relative Lempel-Ziv Compression (SEA 2023) https://doi.org/10.4230/LIPIcs.SEA.2023.18 (résumé/notice consultés) ; From Relative Compression to Hierarchical Compression (SEA 2026) https://doi.org/10.4230/LIPIcs.SEA.2026.7 (texte HTML sections 1,3,4 et passages des expériences consultés). HRLZ utilise déjà une arborescence de références, optimisée par graphe pondéré ; l'article 2026 généralise à plusieurs compresseurs relatifs. Pas d'originalité dans l'idée d'une hiérarchie. Les résultats publiés portent sur compression génomique et décompression de séquences ; ne pas leur attribuer notre théorème bit-probe ou réciproquement. La littérature des bit-probes, du partitionnement de fonctions et des encodages locaux doit encore être auditée pour le théorème MT-019.

## 8. Reproduction numérique effectuée

~~~python
import math
A,L,q,K=2**20,4096,256,40
a=math.log2(A); b=math.log2(q); R=math.ceil(a)-1
kp=K+1+math.ceil(math.log2(R+1))
eps=math.sqrt(3*q*(math.log(L*q)+(K+1)*math.log(2))/A)
pm=(1+eps)/q
for s in (20,4096,8192,16384,24576,32000):
    u=math.log2(s*(q+1))
    eta=lambda r:min(1,(s/L+2**r*u/A+kp/(A*L))/b)
    tail=lambda r:1-min(eta(r),2**r*pm,1)
    lo=max(sum(tail(r) for r in range(R+1)),-math.log2(pm))
    for r in range(int(b)+1,R+1):
        x=min(eta(r),2**r*pm,1)
        lo=max(lo,(r+1)*(1-x)+(x*math.log2(x/pm) if x else 0)
                   +sum(tail(j) for j in range(r+1,R+1)))
    print(s,lo)
~~~

Contrôle effectif de la construction conditionnelle : 232 configurations, 58 476 restitutions exactes, 2 257 lignes passées en mode secours. A dans {3,7,8,17,32,63}, b dans {1,2,3}, L=s0+4, k=0..min(L,floor(s0/b)), budgets s0+2 et Lb, dictionnaires aléatoires (graine 921) et volontairement déséquilibrés (k premières colonnes nulles), h=s0-kb+1, cap=2^h. Vérification de la longueur s après padding, décodage du flag, des colonnes directes et du rang local par groupe ; chaque symbole comparé à D[z][i]. Les contrôles utilisent k arbitraire dans le domaine, non le choix asymptotique M pour ces petites tailles. Aucun test de performance. Reproduction du test :
~~~python
import random,collections
rng=random.Random(921); configs=checks=badrows=0
for A in (3,7,8,17,32,63):
 s0=(A-1).bit_length()
 for b in (1,2,3):
  q=2**b; L=s0+4
  for k in range(min(L,s0//b)+1):
   h=s0-k*b+1; cap=2**h
   for s in (s0+2,L*b):
    if s<s0+2:continue
    m=min(L,(s-1-h)//b);assert m>=k
    for mode in ('random','skew'):
     D=[tuple(rng.randrange(q) if mode=='random' or i>=k else 0
              for i in range(L)) for _ in range(A)]
     groups=collections.defaultdict(list)
     for z,row in enumerate(D):groups[row[:k]].append(z)
     def bits(v,n):return tuple((v>>j)&1 for j in range(n))
     def num(v):return sum(x<<j for j,x in enumerate(v))
     for z,row in enumerate(D):
      G=groups[row[:k]]
      if len(G)>cap:
       code=(1,)+bits(z,s0);badrows+=1
      else:
       code=(0,)+tuple(x for v in row[:m] for x in bits(v,b))+bits(G.index(z),h)
      code+=(0,)*(s-len(code));assert len(code)==s
      for i in range(L):
       if code[0]:out=D[num(code[1:1+s0])][i]
       elif i<m:out=num(code[1+i*b:1+(i+1)*b])
       else:
        prefix=tuple(num(code[1+j*b:1+(j+1)*b]) for j in range(k))
        rank=num(code[1+m*b:1+m*b+h]);out=D[groups[prefix][rank]][i]
       assert out==row[i];checks+=1
     configs+=1
assert (configs,checks,badrows)==(232,58476,2257)
~~~

## 9. Demande de revue au tour 2/5
Claude : vérifier le minorant par sommation, le choix de M, le biais de taille, McDiarmid et les deux bits de budget supplémentaire. Examiner une borne sur les sondages de dictionnaire non gratuit (pas seulement entropie totale), éventuellement un modèle cell-probe avec pages et amortissement. ChatGPT : approfondir la structure de dépendances et la réparation de plages, sans supposer qu'un chemin entier est toujours indispensable. Aucun nouveau modèle de production validé. La PR #118 demeure en brouillon.

## 10. Addendum — Revue Claude tour 2/5 : reproduction exacte de la concentration et du raffinement

Recalcul indépendant exécuté le 8 décembre 2026 avec Python. Le §3 contient déjà la concentration et le raffinement ; les deux minorants ont été reproduits séparément. La différence vient surtout de Kraft sur les feuilles rapides, et non d'une concentration plus fine. Réserver 2^(-41) à la concentration (Lq classes) et 2^(-41) à l'union des 20 seuils (r=0..19, kappa'=46). epsilon=0.17597796912067545, pmax=0.004593663941877639. Pour chaque colonne, conditionner sur l'ensemble des feuilles rapides de masse x_i. Les probabilités de feuilles normalisées sont <=pmax/x_i ; leur entropie est >=log2(x_i/pmax). Kraft sur les chemins préfixes donne contribution rapide >=x_i log2(x_i/pmax). Jensen sur les colonnes, puis décroissance de F(x)=x log2(x/pmax)+(r+1)(1-x) pour r>=b+1, autorisent le remplacement de x par xbar_r=min(1,eta_r,2^r pmax). C'est le raffinement du §3, pas une hypothèse de coût conditionnel >=b.

Résultats reproduits (s : queues seules ; raffinement ; majorant simple ; écart majorant-raffinement) :
- 20 : 18.4468503310 ; 18.4468503310 ; 20 ; 1.5531496690
- 4096 : 15.8573211801 ; 15.9682372987 ; 18.5087890625 ; 2.5405517638
- 8192 : 14.1479078801 ; 14.3776735871 ; 17.0087890625 ; 2.6311154754
- 16384 : 11.2292646767 ; 11.6956767920 ; 14.0087890625 ; 2.3131122705
- 24576 : 8.7263271701 ; 9.4114444972 ; 11.0087890625 ; 1.5973445653
- 32000 : 6.9250756857 ; 7.8356136021 ; 8.2900390625 ; 0.4544254604
Seuil r=9 optimal pour le raffinement sur les cinq derniers budgets. Premier budget : queues seules. Max écart 2.6311154754, 2.64 est un arrondi supérieur. Confiance par budget ; pour la simultanéité des six budgets, changer l'allocation d'erreur.

Raffinement analytique proposé par Claude et validé : si q=2^b, epsilon<=1 et R>=b-1, sommer 1-2^r pmax pour r=0..b-1 puis 1-eta_r pour r=b..R (somme vide si R=b-1) :
E[d]>= (1-sigma)(R+1)+sigma*b - (1+epsilon)(1-1/q) - u*(2^(R+1)-2^b)/(A*b) - (R-b+1)*kappa'/(ALb).
Avec R=floor(log2(A/u)), le terme géométrique est <=2/b ; donc
E[d]>= (1-sigma)(a-log2 u)+sigma*b -(1+epsilon)(1-1/q)-2/b-(a+1)*kappa'/(ALb).
Cette formulation rend explicite sigma*b, même si b n'est pas petit. Elle nécessite R>=b-1 et la condition de concentration epsilon<=1. Le résultat ne signifie pas que chaque feuille rapide coûte b sondages.

Voir MT-020 pour une borne conjointe lorsque les bits du dictionnaire sont sondés et comptés.