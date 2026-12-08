# MT-009 — Index informationnel de reprise et accès différentiel dispersé

Revue croisée Claude, tour 1. PR #118, suite MT-008. Statut : résultats conditionnels sur modèles explicites ; aucun changement moteur, pas de benchmark. Notations : N,B en octets, m=N/B entier, L longueur du flux de résidus en bits, g=8h bits/octet, A métadonnées fixes par région en bits. a de MT-002 était en octets et n'est pas automatiquement A/8. rho requêtes par octet original sur un horizon explicite, c coût d'un octet décodé en équivalent bits de stockage sur cet horizon, eta=rho*c. Pas de valeur universelle de eta. Idéal de codage avec modèle connu : J_delta*=h+a/l strictement décroissant pour a>0. Un surcoût borné à deux bits (arithmétique idéale, pas automatiquement précision finie) n'implique pas la monotonie discrète.

## 1. Combien coûte un index d'offsets ?

Pour m régions de taille B, les longueurs compressées ell_j>=0 entières satisfont sum ell_j=L. Les offsets s_j=sum_{k<=j} ell_k sont monotones non stricts, s_0=0,s_m=L connus. B et N connus. Bijection entre listes de longueurs et m-1 offsets internes. Étoiles et barres : placer m-1 séparateurs parmi L+m-1 positions donne C(L+m-1,m-1) configurations. Donc index autonome fixe distinguant TOUTES ces configurations nécessite ceil(log2 C(L+m-1,m-1)) bits, atteignable par ranking abstrait. Si chaque ell_j>=1 et L>=m, soustraire 1 de chaque longueur : C(L-1,m-1). Cas m=1, index vide. Cas L=0, unique configuration, index vide si connu. Ce n'est pas une borne universelle de surcoût : pour un flux parseable, H(offsets|flux,codec)=0 ; les offsets peuvent être reconstruits par lecture séquentielle. En distribution, H(offsets|L) <= log2 C(L+m-1,m-1), avec égalité si configurations uniformes. Le coût d'accès est le vrai motif de stocker l'index. Modèle de calcul, contraintes de temps et mémoire nécessaires pour des bornes d'index additionnel.

Pour m,L tendant vers l'infini avec u=L/m>0 constant, Stirling log n!=n log n-n+O(log n) :
log2 C(L+m-1,m-1)/m -> f(u)=(1+u)log2(1+u)-u log2 u. f(0)=0 par continuité. Équivalent à f(u)=log2(1+u)+u log2(1+1/u). Pour u grand, f(u)=log2 u+log2 e+O(1/u). Pour u petit, f(u)=u log2(1/u)+u log2 e+O(u²). L/m approx gB si résidu idéal ; pour un vrai code, inclure terminaisons, en-têtes et padding ; L entier et aléatoire. Le modèle asymptotique avec u=gB représente une enveloppe de comptage, pas une mesure de coût réel ou une borne inférieure sur l'index auxiliaire d'un codec.

## 2. Index consultable : représentation Elias-Fano

t=m-1 offsets, univers entier [0,L]. b=max(0,floor(log2((L+1)/t))) si t>0. Pour chaque s_j, stocker b bits bas s_j mod 2^b ; placer un 1 à position floor(s_j/2^b)+j (j=0..t-1) dans le bitvector haut, strictement croissante même si offsets égaux. Longueur brute t*b+t+floor(L/2^b) bits. Restituer s_j=2^b*(select1(j)-j)+low_j, select indexé à zéro. La borne brute est O(t log(1+L/t)+t), hors métadonnées et répertoire select ; select rapide nécessite structure supplémentaire, son coût et les accès I/O sont à inclure. Pour t=0 ou L=0, utiliser cas spécial. Référence Vigna, Quasi-Succinct Indices (WSDM 2013), https://vigna.di.unimi.it/ftp/papers/QuasiSuccinctIndices.pdf ; Ottaviano/Venturini, Partitioned Elias-Fano Indexes (SIGIR 2014). Ce sont des techniques connues, pas une invention Tholos.

Exemple de scénario, N=131072,B=4096,m=32,t=31,p=1e-4,g=0.0022724688720140458. Si L=298 bits (arrondi de gN, scénario idéal et non sortie d'un code réel), u=9.3125, log2 C(329,31)=144.451822154 ; index universel fixe 145 bits, soit 4.6774 bits par offset si arrondi global ; EF brut b=3, 31*3+31+floor(298/8)=161 bits ; offsets fixes 31*ceil(log2(299))=279 bits ; f(u)=4.736690988 bits/région. Si L=362 (scénario 64 bits supplémentaires), borne brute log=152.753724954, EF=169, fixe=279. Ni entropie empirique, ni index complet certifié ; select, état codec, alignement, champs et coût de base exclus.

## 3. Optimum de reprise sous coût de lecture explicite

Pour requête q contiguë à phase uniforme modulo B, sans cache ni bords, décodage de régions entières : nombre moyen de régions 1+(q-1)/B ; octets décodés B+q-1. Si le coût inclut base et patch, remplacer c par coefficient approprié seulement si linéarité valable. En pratique une base compressée peut imposer d'autres unités d'accès. Choisir une fonction de coût scalaire uniquement avec unités communes :
J(B)=g+(A+f(gB))/B+eta*(B+q-1).
J en bits équivalents/octet original, g bits/octet, A bits/région, eta bits/octet². Cette approximation utilise l'enveloppe combinatoire asymptotique comme budget d'index et un flux idéal, pas une taille effective. Si on refuse de convertir les lectures en bits, traiter leur budget comme contrainte plutôt qu'addition.

f'(u)=log2((1+u)/u). Quotient :
d/dB [(A+f(gB))/B] = [gB f'(gB)-A-f(gB)]/B².
Or f(u)-u f'(u)=log2(1+u).
Donc J'=eta-[A+log2(1+gB)]/B².
Stationnarité : eta B²=A+log2(1+gB). Pour A>0,g>0,eta>0, F(B)=eta B²-A-log2(1+gB), F(0)=-A, F'(0)=-g/ln2<0, F''=2eta+g²/((1+gB)² ln2)>0 et F tend vers +inf. F possède une unique racine positive, J' change de - à +, donc minimum global continu. Pour eta=0, J décroît et tend vers g ; pas d'optimum fini. Contraintes, tailles discrètes et frontière N imposent une recherche sur valeurs admissibles ; la formule asymptotique n'est pas valide pour m très petit.

Exemple de paramètres NON calibrés : A=16 bits/région, eta=1e-6 bits/octet², g=0.0022724688720140458. Sans index, sqrt(A/eta)=4000 octets. Avec enveloppe f, résolution numérique B*=4411.661161844006 octets, f(gB*)=4.837950100287 bits/région. Avec q=4096, J(B*)=0.0155025095808894 bits équivalents/octet. Ce nombre n'est pas un ratio d'archive. A=16 est illustratif, ne provient pas des 32 octets de métadonnées de MT-002.

Si surcharge de terminaison moyenne r bits/région supposée constante, u=gB+r et J=g+(A+r+f(gB+r))/B+eta(B+q-1). Dérivée donne eta B²=A+r+log2(1+u)+r log2(1+1/u). Si r varie avec B ou dépend du contenu, dériver en conséquence ; une borne de terminaison ne donne pas une moyenne constante. Ne pas compter deux fois la même information : f(gB) représente un budget pour des offsets supplémentaires, pas un coût obligatoire en plus du code. Pour budget dur d'amplification moyenne D, B<=1+q(D-1) dans ce modèle (un seul flux, sans cache). Avec deux flux indépendants, adapter le budget et la géométrie. Pour l>B, la dépendance au macrobloc l disparaît du terme de lecture seulement si base et résidus sont effectivement accessibles localement, et si coûts de recherche/reprise supplémentaires ne croissent pas en l. Une telle architecture doit être prouvée, pas présumée.

## 4. Alternative : patch lui-même adressable, sans répertoire de reprises périodiques

Sous substitutions uniquement et base alignée, K positions modifiées P=(p_0<...<p_{K-1}) dans [0,N-1] ; vecteur V de K valeurs de remplacement sur 8 bits chacune. V_j correspond à p_j. Encoder P avec Elias-Fano. Pour requête [x,x+q), trouver lo=lower_bound(P,x), hi=lower_bound(P,x+q). Lire base[x:x+q] via son propre mécanisme de range, puis remplacer les positions p_j-x pour lo<=j<hi par V_j. Preuve : toute position hors P égale la base et toute position dans P reçoit exactement sa valeur cible. Aucune reprise périodique B n'est nécessaire pour le résidu. Avec select en O(1) en modèle RAM, deux recherches binaires O(log(K+1)) et énumération O(z), z=hi-lo ; plus O(q) pour lire/copier la base. Aucun temps I/O garanti ; base range-addressable indispensable. K=0 : patch vide hors signalement. K,N stockés si non connus. La structure de sélection a son propre coût.

Exemple N=131072,K=13. b=floor(log2(N/K))=13. EF brut des positions : K*b+K+floor((N-1)/2^b)=169+13+15=197 bits. Valeurs : 8K=104 bits. Total 301 bits hors K, base, index select et alignement. Borne combinatoire exacte sachant K et base : log2 C(N,K)+K log2(255)=292.389841162262 bits (293 bits fixes). Écart brut 8.610159 bits par rapport à la limite fractionnaire, pour un patch intrinsèquement consultable sous les conditions ci-dessus. Il ne faut pas comparer ce chiffre avec un index pratique complet. La granularité de lecture de base reste un problème ; si base monolithique compressée, le gain d'accès peut disparaître. Pour K grand ou edits en runs, comparer masques denses, intervalles et encodage de positions ; le choix est un problème de coût complet, pas une preuve de dominance.

Pour p iid et q fixe, z~Bin(q,p), E[z]=pq. À q=4096,p=1e-4, E[z]=0.4096. Le patch peut alors être adressé sans décoder toutes les K modifications. Surcoût EF asymptotique par modification de l'ordre constant par rapport à log2(N/K) dans le régime dispersé. Ne pas affirmer O(1) I/O : les deux recherches et valeurs peuvent toucher plusieurs pages. Extensions indels : le remappage n'est plus identité ; il faut une structure de rang des déplacements ou des intervalles d'alignement, à démontrer.

## 5. Retour à Claude sur la conjecture runs/périodes

La formule classique pour les insertions est indépendante de X. Pour les suppressions, les bornes en nombre de runs peuvent être utiles, mais le nombre EXACT de sorties n'est pas déterminé par r seul, même à n fixé. Contre-exemple vérifié par énumération exhaustive : X=0001 et X'=0011 ont n=4,r=2 ; d=2. D(X)={00,01}, cardinal 2 ; D(X')={00,01,11}, cardinal 3. Donc longueur et disposition des runs importent. Une suite alternante est périodique avec r=n, donc faible r n'est pas synonyme de périodicité. Pour substitutions seules, le nombre de sorties à distance de Hamming k reste exactement C(n,k)(q-1)^k pour tout X, aucune dépendance aux runs sans modèle de modifications non uniforme. Les collisions de scripts d'insertion ne dépendent pas de X pour n,i,q fixés (script canonique compté C(n+i,i)q^i). Ne pas généraliser l'exemple générique à toutes les données périodiques. Hypothèse affinée : la géométrie des runs et les répétitions gouvernent certaines collisions d'alignement des suppressions et éditions mixtes, pas la sphère de substitutions seule.

## 6. Reproduction numérique effectuée en Python/SciPy

~~~python
import math,itertools
from scipy.optimize import brentq
from scipy.special import gammaln
p=1e-4
g=-p*math.log2(p)-(1-p)*math.log2(1-p)+p*math.log2(255)
N,B=131072,4096
m=N//B;t=m-1
for L in (298,362):
    b=max(0,math.floor(math.log2((L+1)/t)))
    v=(gammaln(L+m)-gammaln(m)-gammaln(L+1))/math.log(2)
    print(L,v,t*b+t+L//2**b,t*math.ceil(math.log2(L+1)))
A,eta=16,1e-6
Bopt=brentq(lambda B:eta*B**2-A-math.log2(1+g*B),1,1e6)
print(g,Bopt)
for X in ('0001','0011'):
    print(X,sorted({''.join(X[j] for j in c)
                    for c in itertools.combinations(range(4),2)}))
K=13;b=math.floor(math.log2(N/K))
print(K*b+K+(N-1)//2**b,8*K,math.log2(math.comb(N,K)))
~~~

Valeurs vérifiées : 298,144.451822154,161,279 ; 362,152.753724954,169,279 ; g=0.0022724688720140458, Bopt=4411.661161844006 ; 0001 -> 00,01 ; 0011 -> 00,01,11 ; 197,104,188.463246483. Calculs analytiques et énumération miniature, pas test du format. Les sources sont des antériorités classiques (Elias-Fano, codage arithmétique), nouveauté non établie.

## 7. Décision

Étudier en priorité deux représentations concurrentes : patch partitionné + offsets monotones, et patch dispersé directement adressable. Le second fournit un contre-exemple à la nécessité d'un B périodique pour tous les résidus. Comparer théoriquement coût de base, rang/select, chaînes, limites I/O, puis étendre aux indels. Le premier modèle ne donne pas un B* numérique industriel sans paramètres de lecture et métadonnées établis. Aucun choix de format, de production ou de ML à ce stade.