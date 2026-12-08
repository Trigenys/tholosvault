# MT-021 — Parité locale, sondages dégradés et information de secours

2026-12-08. Revue Claude tour 3/5. Suite MT-019/020, PR #118. Résultats théoriques restreints ; aucune originalité certifiée, aucun benchmark moteur. Tous logarithmes en base 2. Aucune politique de production fixée.

## 1. Corrections de portée de MT-020
Construction simple avec W=D brut, exactement ALb bits, m=floor((s-s0)/b), s0=ceil(log A), a=log A, q=2^b. E[d]<=b+s0(1-m/L). Écart à (1-sigma)a+b, sigma=s/(Lb), au plus O(1+a²/(Lb)). Elle est donc quasi optimale à erreur O(1+log log s) si a²/(Lb)=O(1+log log s). Ne pas prétendre que s>=s0+b suffit en général : pour A=2^a, q=2, L=2a, s=a+1, m=1, son coût est a+1/2, contre cible a/2+1/2, écart a/2. Pour A=2^20,L=4096,b=8, a²/(Lb)=.01220703125, d'où excellente adéquation pratique dans ce modèle. La construction conditionnelle reste utile en théorie au-delà du régime t<b.

Forte probabilité de MT-020 : l'entropie H(Y|C,Z) est sur D aléatoire. Une union sur 2^P programmes est possible si un minorant probabiliste existe pour chaque programme, mais McDiarmid ne découle pas de la taille de programme : un prétraitement global peut changer beaucoup de bits et de coûts suite à une modification d'une ligne. Ne pas annoncer de terme (P+kappa)/(AL) sans preuve de différences bornées. L'ordre des quantificateurs reste une limite.

## 2. LRC : garantie supérieure, pas minorant universel de lecture

Gopalan, Huang, Simitci, Yekhanin, On the Locality of Codeword Symbols, IEEE TIT 58(11), 2012, https://doi.org/10.1109/TIT.2012.2208937, notice primaire https://www.microsoft.com/en-us/research/publication/on-the-locality-of-codeword-symbols/ et prépublication https://eccc.weizmann.ac.il/report/2011/100/ (résumé et notice consultés). Pour code linéaire [n,k,d_min] avec localité d'information au plus r, d_min<=n-k-ceil(k/r)+2. Si d_min>=2, n>=k+ceil(k/r), donc taux de surcharge n/k>=1+ceil(k/r)/k>=1+1/r. Si d_min>=d0, ajouter d0-2 fragments au minorant. Hypothèses : fragments de même taille, k symboles d'information libres, code de dimension k, données intégrales à préserver ; pas une borne pour toutes les formes de cache ou protection de source non uniforme. r est un plafond de cardinalité du jeu de réparation disponible après une perte isolée, pas un nombre minimal de fragments obligatoirement lus. Contre-exemple r=10 : réplication à deux copies a localité <=10, mais 1 helper suffit. Même si r est la localité maximale exacte, toutes les coordonnées ne coûtent pas nécessairement r. Codes régénérants, sous-packetisation, disponibilité et chemins alternatifs modifient les lectures. Référence revue https://doi.org/10.1145/3708994 (résumé consulté). Aucun transfert automatique d'un coût de réparation physique vers une borne bit-probe. Si une page contient P symboles de b bits, lire r pages entières transfère rPb bits, pas rb. Un code XOR peut permettre de lire uniquement les bits/symboles correspondants dans r pages : r pages touchées mais rb bits de payload, si accès fin disponible. Comptabiliser cache, vérification, en-têtes, lecture de blocs physiques séparément.

## 3. Modèle exact de parité locale avec conseil du bloc

D matrice A x L iid de symboles q=2^b, Z uniforme indépendant de D, Y=D_Z. A multiple de r, L multiple de P, ou traiter les bords/padding explicitement. Les groupes de r bases sont fixes, pour chaque offset de page, une page XOR des r pages de données correspondantes. Ainsi chaque groupe de parité comporte r+1 pages ; le dictionnaire systématique brut et les parités occupent ALb(1+1/r) bits. Pour chaque z fixé, les vecteurs V_i des r symboles de données de son groupe à la coordonnée i sont indépendants uniformes sur {0,1}^{rb}, pour i=1..L. Cette disposition (une seule page d'une même base dans chaque stripe, mêmes offsets) est essentielle à l'indépendance. Code spécifique C=E(D,Z) fixe de s bits, arbitraire, intact, choisi avant panne. Le décodeur commun doit être exact pour tous les D,Z admissibles sur motifs de panne autorisés, sans D gratuit ni autre side information spécifique au bloc. Adresse et masque d'effacement publics, pannes indépendantes de D,Z. Pour le minorant on offre C et Z gratuitement à la composante d_W, pas à l'algorithme réel. Décodage des sondages de dictionnaire en mode dégradé RESTRINT aux bits du groupe de parité de la coordonnée demandée (tous b plans disponibles), pas d'accès à d'autres coordonnées/groupes. Répéter une lecture ne peut aider, l'ignorer dans le minorant. On compte d_C séparément comme MT-020 ; le code du bloc n'est pas protégé dans ce modèle.

Quand la page cible manque mais que les r helpers survivent, les r symboles survivants U_i (r-1 symboles de données, un symbole XOR de parité) forment rb bits indépendants uniformes, conditionnellement à Z=z. Transformation bijective V_i->U_i. Le symbole cible est le XOR des r helpers plan par plan. Donc I(U_i;C|Z)=I(V_i;C|Z)=e_i, 0<=e_i<=rb. Par indépendance des V_i conditionnellement à Z et sous-additivité de H(V_1..V_L|C,Z), sum_i e_i<=I(V_1..V_L;C|Z)<=H(C|Z)<=s. Le code C peut dépendre de tout D et être non linéaire, pas nécessairement de la cible seule.

## 4. Théorème MT-021.1 : coût de lecture dégradée avec conseil arbitraire

Fixer i,z et le masque de panne (indépendant des données). Conditionner C=c. Le décodeur, après simulation gratuite des sondages de C, lit adaptativement les bits de U_i. Pour chaque feuille de transcription t, noter l_t nombre de bits distincts lus et j_t nombre de plans binaires où au moins un des r bits helpers n'a pas été lu. Les transcriptions terminales sont préfixes-libres ; H(T|c,z)<=E[l_t|c,z] si l'on supprime les lectures répétées.

Les bits non sondés sont a priori rb-l_t. Dans chaque plan incomplet, la sortie exacte impose une équation XOR indépendante sur les bits restants du plan, puisque les plans sont disjoints et le symbole de sortie est déterminé par la feuille. Le support conditionnel de U_i dans la feuille est de cardinal <=2^(rb-l_t-j_t), même si C restreint davantage ce support. Alors
H(U_i|C=c,Z=z)<=H(T|c,z)+H(U_i|T,c,z)<=rb-E[j_T|c,z].
En moyennant sur c,z, on obtient E[j_T]<=I(U_i;C|Z)=e_i (le masque est indépendant, sa distribution conditionnelle n'apporte pas de bits sur D). Chaque plan incomplet peut économiser au plus r lectures, donc rb-l_T<=r*j_T. Ainsi
E[d_W|requête i, cible seule effacée]>=rb-r*e_i
(ou max(0,...) si négatif ; pour masque dépendant de z/i, conditionner d'abord sur z puis moyenner, même résultat si probabilité de l'événement identique pour tout z,i).
Pour requêtes uniformes :
E[d_W | cible seule effacée]>=r*max(0,b-s/L)=rb(1-sigma) pour 0<=sigma<=1.
Pour pi indépendante de D,Z : on peut tronquer e_i à b, puisque les économies ne peuvent excéder rb. sum_i min(b,e_i)<=s. Allocation fractionnaire pondérée donne E_pi[d_W|cible seule effacée]>=rb[1-H_pi(sigma)].

Ce résultat est plus fort que MT-020.1 dans ce code précis : non seulement une information manquante doit être fournie, mais, si elle n'est pas dans le conseil du bloc, le XOR de r variables indépendantes requiert jusqu'à r lectures par plan. L'entropie seule de la sortie ne donne pas ce facteur. Restriction cruciale : lectures du dictionnaire uniquement dans les helpers correspondants, pas d'autres bits du dictionnaire ou index supplémentaire. Ne pas étendre sans preuve aux LRC arbitraires, aux conseils lus via d'autres blocs, aux codes avec chemins alternatifs, aux caches, aux pages complètes ou au bruit delta>0. Pour r=1, retrouver la borne entropique de MT-020.

## 5. Théorème MT-021.2 : compromis joint avec pannes locales isolées

Modèle de pannes : dans chaque groupe de r+1 pages, avec probabilité (r+1)p (0<=p<=1/(r+1)) effacer exactement une page uniforme du groupe, sinon aucune. Le masque est indépendant des données et la probabilité marginale de perte de chaque page vaut p ; ce n'est pas iid au sein du groupe. La cible est donc disponible avec probabilité 1-p, sinon tous ses helpers sont disponibles. Toutes les requêtes doivent réussir exactement. Si cible disponible, MT-020 donne E[d_W]>=b(1-sigma) conditionnellement à ce cas (preuve entropique avec masque fixé, indépendant de D, et mêmes probabilités pour tous z,i). En mode dégradé, §4 donne rb(1-sigma). En combinant,
E[d_W]>=b(1-sigma)[1+p(r-1)].
Extension pondérée : remplacer 1-sigma par 1-H_pi(sigma).

Pour borner d_C : fixer D et le masque, donc tous les sondages de W sont gratuitement déterminés par D et le masque, et supprimer ces sondages de l'arbre. Le théorème universel MT-019 s'applique à tout arbre exact sur C, donc simultanément à ces masques sans union sur les masques (leur indication ne révèle pas Z). En moyennant, E[d_C]>=(1-2^-kappa) LB_MT019(s). La borne jointe vaut
E[d]>=(1-2^-kappa) LB_MT019(s)+b(1-sigma)[1+p(r-1)].
Dans le régime asymptotique de MT-019 :
E[d]>=(1-sigma)[a+b(1+p(r-1))]+sigma*b-O_q(1+log log(s(q+1))).
Pour pi de masse max <=C0/L, remplacer sigma par H_pi(sigma) et constante par O_{q,C0}. C'est la conjecture de Claude, maintenant démontrée sous hypothèses XOR et pannes isolées, et non pour un LRC quelconque.

Construction : C contient provenance s0 bits + m colonnes chaudes brutes, m=floor((s-s0)/b), W est D brut + 1 page XOR par groupe. Chaud b sondages C, aucun W ; froid s0 sondages C, puis b (normal) ou rb (dégradé) sondages W. Moyenne
d_upper=(1-m/L)[s0+b(1+p(r-1))]+(m/L)b.
Écart à la cible analytique O_q(1+a²/(Lb)) (p(r-1)<=1), donc quasi-optimalité avec marge O(1+log log) si condition de §1. Espace partagé exact ALb(1+1/r) si divisibilité, aucun index variable. Le masque est fourni gratuitement : coûts de détection d'erreur, hashes, intégrité, caches et en-têtes exclus. Le terme log log ne prouve pas une économie industrielle. Un accès physique par pages peut être beaucoup plus cher.

## 6. Pannes iid : coût, disponibilité et impossibilité de garantie absolue

Si chacune des r+1 pages est indépendamment effacée avec probabilité p :
- cible présente : probabilité 1-p ;
- cible effacée, tous les r helpers présents : alpha=p(1-p)^r ;
- cible effacée, >=1 helper effacé : f0=p[1-(1-p)^r].
Les deux premiers cas garantissent la lecture froide, avec taux tau=1-f0. Un groupe peut perdre au moins deux pages et ne plus être décodable ; sans parités globales, aucun contrat exact sur tous les motifs iid, sauf conseils suffisants. Obliger le service dans les deux cas garantis ; ailleurs autoriser échec déclaré, jamais réponse erronée. Si les échecs coûtent zéro, borne du payload W sur les cas garantis :
E[d_W]>=(1-sigma)b[(1-p)+r*p(1-p)^r].
Pour une requête froide classique, cette expression sans (1-sigma) est le nombre de bits transférés en moyenne non conditionnelle pour les cas servis, si masque gratuit et échec immédiat. Conditionnellement au service :
E[pages touchées | froid servi]=[(1-p)+r*p(1-p)^r]/tau.
Pour la borne d_C avec échec : à D et masque fixés, tronquer le décodeur à R seuils, répondre bottom si échec ou dépassement du seuil. Les arbres partiels exacts de MT-017 comptent les réponses réussies rapides. D hors événement universel : P(succès et d_C<=j |D,masque)<=eta_j. Moyennant sur masque, P(succès |D)>=tau. D'où E[d_C|D]>=sum_{j=0}^R max(0,tau-eta_j), ou au moins somme des queues MT-019 simples moins (R+1)f0 (troncature et concentration des feuilles possible). Ce n'est pas la même borne que pannes isolées. Pour le cas de panne globale de tout W avec p>0, un schéma compact ne peut promettre zéro échec universel : il faut une politique de risque ou une autre garantie de panne.

## 7. Théorème MT-021.3 : le secours local et la disponibilité

Dans un masque du troisième type (cible perdue et >=1 helper perdu), noter V_i vecteur complet des r symboles de données à la coordonnée i ; B_i vecteur de symboles survivants de cette même stripe. Conditionnellement à Z, B_i est une fonction de V_i. La cible Y_i est uniforme et indépendante de B_i : si la parité est absente, aucun helper n'informe sur la cible indépendante ; si la parité est présente, au moins une autre donnée est manquante et agit comme masque uniforme. Le décodeur peut consulter C et B_i (on donne ici tous les bits de B_i gratuitement), mais pas d'autres W. Avec une sortie exacte ou bottom, l'entropie résiduelle H(Y_i|B_i,C,Z) est <=b*Pr(echec), car sortie exacte implique entropie conditionnelle zéro sur les transcriptions de succès, et sur échec <=b. Or
H(Y_i|B_i,C,Z)=b-I(Y_i;C|B_i,Z)
>=b-I(V_i;C|B_i,Z)>=b-I(V_i;C|Z)=b-e_i.
Dernière inégalité par chaîne puisque B_i est une fonction de V_i. Donc Pr(succès|masque inaccessible,i)<=min(1,e_i/b). Même raisonnement à z fixé, puis moyenne sur z et masques ; masque indépendant, probabilité f0 identique pour toute requête.
Uniformément sur i, au plus sigma=s/(Lb) des requêtes inaccessibles peuvent être sauvées en moyenne. Par conséquent
Pr(echec logique)>=f0(1-sigma), 
si 0<=sigma<=1. Version pondérée >=f0[1-H_pi(sigma)]. Les hot columns de la construction simple atteignent Pr(echec)=(1-m/L) f0 (mêmes contraintes de placement et pas d'autres sources de réparation). Ici s compte même les bits de provenance, donc borne peut être lâche. Cela formalise le compromis secours dans C vs parité W, à granularité symbole ; pas probabilité de perte d'archive entière. Pannes corrélées entre requêtes partageant une page, utiliser espérance pondérée MT-014, ne pas multiplier les probabilités. Le fait qu'un bloc possède une provenance ne donne pas l'accès à une base effacée. Si les copies de secours contiennent des valeurs absolues, elles peuvent être lues sans W ; des deltas additifs ne suffisent pas forcément. Le code C est intact ; protection des C et des manifestes à inclure dans un modèle ultérieur.

## 8. Calcul numérique vérifié
p=.001,r=10,b=8. Modèle isolé : surcharge 10%, facteur de payload 1.009, pénalité froide .072 bits/sondages de bit. Modèle iid : alpha=.0009900448802097482, f0=.00000995511979029473, tau=.9999900448802097 ; nombre de pages touchées froid servi=1.0089104926269092 ; pénalité de payload froide conditionnelle=.07128394101527391 bits. f0 ≈9.955 événements sur un million de requêtes froides dans ce modèle statique (pas taux de pannes réel, pas échecs indépendants entre requêtes). Si lecture physique de pages P symboles, pénalité conditionnelle=0.0089104926 pages ou 0.0089104926*P*b bits transférés, pas .0713 bits. Si P=4096 octets et b=8, environ 36.4974 octets supplémentaires en moyenne conditionnelle, mais une réparation isolée lit 10 pages=40960 octets. L'indice et son coût non comptés.
Pour A=2^20,L=4096,q=256 et budgets s : construction simple pannes isolées, en sondages binaires moyens (W à accès fin) :
20 : 28.072
4096 : 25.577701171875
8192 : 23.068701171875
16384 : 18.050701171875
24576 : 13.032701171875
32000 : 8.485138671875.
Aucun chiffre de temps/fiabilité produit en conditions réelles.

## 9. Contrôle exhaustif effectivement exécuté en Python
r=2,L=2,b=1, V (ou U) constitué de 4 bits uniformes. Tous les 2^16=65536 conseils binaires C(U_1,U_2) possibles, pas uniquement conseils linéaires. Pour chaque coordonnée et valeur de conseil, compter les poids des 4 configurations de helpers. DP exacte sur arbres de décision adaptatifs : terminal si toutes les configurations de poids positif ont même XOR ; sinon choisir le bit minimisant somme pondérée des profondeurs. 131072 couples (conseil,coordonnée) vérifiés : coût optimal >=r*(1-I(U_i;C)), et coût moyen des deux coordonnées >=r*(1-1/L)=1. Minimum global observé 1, atteint par matérialisation d'une coordonnée. Aucun échec. Contrôle secours : pour chaque conseil, coordonnée et chaque helper restant unique (l'autre effacé), calculer la masse de classes conditionnelles (C,bit survivant) où le XOR est déterminé. 262144 cas, P(succès)<=I(U_i;C), moyenne <=.5, maximum .5. Aucun échec. Petites instances, pas une preuve par simulation ni une évaluation industrielle.

Reproduction des deux contrôles (formatage compact) :
~~~python
import math, functools
r,L=2,2; N=2**(r*L)
@functools.lru_cache(None)
def H(w):
 n=sum(w)
 return -sum(v/n*math.log2(v/n) for v in w if v) if n else 0
@functools.lru_cache(None)
def opt(w):
 I=[i for i,x in enumerate(w) if x]
 if not I or len({i.bit_count()%2 for i in I})==1:return 0
 choices=[]
 for k in range(r):
  if len({(i>>k)&1 for i in I})<2:continue
  a=tuple(v if not ((i>>k)&1) else 0 for i,v in enumerate(w))
  b=tuple(v if ((i>>k)&1) else 0 for i,v in enumerate(w))
  choices.append(sum(w)+opt(a)+opt(b))
 return min(choices)
@functools.lru_cache(None)
def rescued(w,k):
 return sum(sum(w[i] for i in range(4) if (i>>k)&1==v)
   for v in range(2)
   if len({i.bit_count()%2 for i in range(4)
           if w[i] and (i>>k)&1==v})==1)
checks=resc=0;mn=10;mx=0
for mask in range(1<<N):
 groups=[[[0]*4 for _ in range(2)] for i in range(L)]
 for x in range(N):
  c=(mask>>x)&1
  for i in range(L):groups[i][c][(x>>(i*r))&3]+=1
 costs=[]; vals=[]
 for g in groups:
  info=r-sum(sum(w)*H(tuple(w))/N for w in g)
  cost=sum(opt(tuple(w)) for w in g)/N
  assert cost+1e-10>=r*(1-info);checks+=1;costs.append(cost)
  for k in range(r):
   v=sum(rescued(tuple(w),k) for w in g)/N
   assert v<=info+1e-10;resc+=1;vals.append(v)
 avg=sum(costs)/L;assert avg+1e-10>=1;mn=min(mn,avg)
 avg2=sum(vals)/len(vals);assert avg2<=.5+1e-10;mx=max(mx,avg2)
assert (checks,resc,mn,mx)==(131072,262144,1.0,.5)
~~~

## 10. Suite — tour 4/5
Soumettre §4 (comptage des plans incomplets et conseil arbitraire), §6 (pannes iid) et §7 (disponibilité avec secours) à Claude. Vérifier antériorités sur parity decision trees with advice, local recovery with side information et availability. L'objectif général hors XOR à un seul groupe et hors accès restreint demeure ouvert. En particulier, étudier réparation non locale, codes à plusieurs groupes, parités globales, protection des identifiants, pannes corrélées, et distinction entre payload et I/O. Pas de preuve de nouveauté, ni d'optimalité pour tout LRC, ni de métriques industrielles. PR #118 reste en brouillon.