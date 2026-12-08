# Cahier de calculs MT-001 à MT-007 — dérivations détaillées et contre-exemples

Complément à MT-001 et MT-002 à MT-007, PR #118, issue #117. Statut : preuve sur modèles restreints ; aucune qualification industrielle, aucune revue externe. Les calculs numériques sont évalués avec log1p/expm1 et logarithmes, sans benchmark. Ce cahier n'est pas une preuve de nouveauté. Toutes les longueurs de code sont en bits sauf conversion explicite.

## MT-001 — Comptage, code conditionnel et représentation constructive

### 1. Comptage
Pour n bits, il existe 2^n entrées. Le nombre de sorties de longueurs 0 à n-1 est S=1+2+...+2^(n-1). En multipliant par 2 et soustrayant S, on obtient S=2^n-1. Si toute sortie était strictement plus courte, deux entrées auraient nécessairement la même sortie, ce qui contredirait D(E(x))=x. Cette impossibilité concerne tous les mots d'une longueur fixée, non la dominance face à un encodeur particulier.

### 2. Modèle de substitutions
n=131072, p=0.0001. Pour chaque position, I_i=1 si elle change, 0 sinon. Les I_i sont iid Bernoulli(p), indépendants de X ; si I_i=1 la nouvelle valeur est uniforme parmi les 255 autres, indépendamment conditionnellement au masque. K=sum I_i, E[K]=np=13.1072, Var(K)=np(1-p). P(K=0)=C(n,0)p^0(1-p)^n=(1-p)^n. ln P=n ln(1-p)=-13.107855403693945 ; exp donne 0.00000202922745031, soit 0.000202922745031 %.
Pour chaque octet sachant sa valeur initiale, H=-(1-p)log2(1-p)-255(p/255)log2(p/255)=h2(p)+p log2(255). h2(p)=0.00147303352832816 et p log2(255)=0.000799435343685886. Somme 0.00227246887201405 bit/octet ; par indépendance conditionnelle multiplier par n : 297.857039992625 bits, soit 37.2321299990781 octets. L'entropie est une moyenne, pas une longueur individuelle.

### 3. Borne de codage, preuve intermédiaire
Pour X=x fixé, soit P(y) la distribution conditionnelle et l(y) des longueurs préfixes. Kraft donne Z=sum_y 2^(-l(y)) <=1. Poser Q(y)=2^(-l(y))/Z. Alors l(y)=-log2 Q(y)-log2 Z. En prenant l'espérance : E[l]=H(P)+D_KL(P||Q)-log2 Z >= H(P) car KL>=0 et Z<=1. Réciproquement les longueurs ceil(-log2 P(y)) sur support positif satisfont Kraft : 2^(-l(y))<=P(y), leur somme <=1, donc un code préfixe existe. E[l]<H(P)+1 bit. Le modèle et X sont connus ; index, base, représentation du modèle, arrondis aux octets et accès ne sont pas inclus. Si chaque bloc est arrondi séparément en octets, la surcharge d'alignement est au plus 7 bits (longueurs entières).

### 4. Exactement k modifications : construction
Les positions modifiées forment un sous-ensemble de cardinal k de n positions : C(n,k) possibilités. Pour chaque position modifiée, 255 valeurs distinctes de la valeur initiale : 255^k possibilités. En multipliant, M=C(n,k)255^k. Un code de longueur fixe L bits doit vérifier 2^L>=M, d'où L>=ceil(log2 M). On peut numéroter les sous-ensembles de 0 à C(n,k)-1 puis les k symboles de remplacement en base 255. Pour un rang de positions r et rang de valeurs v, encoder R=r*255^k+v. Division euclidienne par 255^k restitue r et v ; les rangs de sous-ensembles peuvent être définis par ordre lexicographique. Pour chaque octet initial x, bijection z dans [0,254] vers y=z si z<x, y=z+1 sinon. Ce décalage évite x et est inversible. Aucun algorithme rapide de ranking n'est présumé.
n=131072,k=13. log2 C(n,k)=sum_{j=1}^k log2((n-j+1)/j). Ajouter 13 log2(255), donne 292.389841162262 bits ; ceil=293 bits, 37 octets si aligné. k doit être connu ou encodé. Un code naïf (17 bits position +8 bits valeur) utilise 325 bits pour 13 substitutions, avant headers.
Source de codage : https://web.stanford.edu/class/ee376a/files/2017-18/lecture_6.pdf (Kraft-McMillan et borne entropique, référence de cours).

## MT-002 — Optimisation continue, classification des extrema, modèle corrélé

### 1. Dérivation du coût
Hypothèses G1 : N multiple de l, base disponible, blocs alignés, aucun match ailleurs, référence coûte a octets par bloc et réécriture b*l octets pour chaque bloc changé. Il y a N/l blocs. Pour un bloc B, P(B changé)=1-(1-p)^l. Le coût attendu d'un bloc est a+b*l*(1-(1-p)^l). Multiplier par N/l, puis diviser par N : J(l)=a/l+b[1-(1-p)^l]. Ceci compte a sur tous les blocs ; si l'index a un autre coût marginal, le modèle change.

### 2. Résolution exacte
Soit lambda=-ln(1-p)>0. Alors (1-p)^l=exp(-lambda*l).
J'(l)=-a/l²+b*lambda*exp(-lambda*l).
J'(l)=0 iff l² exp(-lambda*l)=a/(b*lambda).
Poser t=lambda*l et A=a*lambda/b. On obtient t² exp(-t)=A.
La dérivée de g(t)=t² exp(-t) est t exp(-t)(2-t). g croît de 0 à 4/e² sur (0,2] puis décroît vers 0. Le signe de J' est le signe de g(t)-A. Ainsi :
- A>4/e² : aucune racine, J décroît ;
- A=4/e² : tangence, J décroît hors le point stationnaire, pas d'extremum strict ;
- 0<A<4/e² : deux racines t1<2<t2 ; J' passe de - à + en t1, puis + à - en t2.
Pour exprimer les racines : t exp(-t/2)=sqrt(A) ; (-t/2)exp(-t/2)=-sqrt(A)/2. Par définition W(z)exp(W(z))=z, t=-2W(z), branches réelles W0 et W-1. l=-2 W(-sqrt(A)/2)/lambda. Référence https://dlmf.nist.gov/4.13.
Sur domaine l>0 non borné : J(l)->+inf quand l->0 et J(l)->b quand l->inf. Au point stationnaire, a/l=b*lambda*l*exp(-lambda*l). Donc J(l)-b=b*exp(-t)*(t-1). Au minimum local t1, J(l1)<b iff t1<1 iff A<1/e (car g est croissante entre 0 et 2). Si A=1/e, le minimum atteint b ; si 1/e<A<4/e², le minimum local reste au-dessus de l'infimum b non atteint. Si A>=4/e², infimum b non atteint. Cette classification complète manquait au résumé. Sur intervalle fermé de tailles admissibles, comparer extrémités et racines admissibles ; pour tailles entières ou diviseurs de N, comparer les candidats admissibles les plus proches de ces points de changement de monotonie. Ne pas prendre automatiquement la petite racine si hors domaine.

### 3. Approximation et calcul numérique traçable
Si lambda*l<<1 : exp(-lambda*l)=1-lambda*l+O((lambda*l)^2). Et lambda=p+O(p²). Donc J≈a/l+b*p*l. Dérivée -a/l²+bp=0 => l²=a/(bp). Seconde dérivée 2a/l³>0. AM-GM confirme le minimum 2sqrt(abp).
a=32,b=1,p=0.0001 : lambda=0.000100005000333358 ; l_approx=sqrt(320000)=565.685425.
Résoudre f(l)=l² exp(-lambda*l)-a/(b*lambda)=0 par Newton, f'=l exp(-lambda*l)(2-lambda*l). l_next=l-f/f'. À l0=566, f=-17257.4120591 ; l1=582.602747714 ; f=231.003300161 ; l2=582.386297175 ; f=0.0391247082 ; l3=582.386260503 ; résidu ~1.1e-9. A~0.00320016<1/e ; minimum global continu. J(582.3862605)=0.111524303719. J(582)=0.111524327202, J(583)=0.111524362900. J(4096)=0.343910334427 ; J(131072)=1.000242111398. Ce sont coûts stylisés sans compression, pas des ratios mesurés. Pour un N réel imposant des diviseurs, recalcul discret.

### 4. Nouvelle hypothèse : mutations corrélées (processus de Markov stationnaire)
La densité moyenne p ne suffit pas. Soit M_i le masque de modification (0 intact, 1 modifié). Modèle à deux états avec P(0->1)=alpha, P(1->0)=beta, 0<alpha,beta<1. À l'équilibre, (1-p)alpha=p beta, donc p=alpha/(alpha+beta). Une séquence de l positions est intacte si M_1=0 et chaque transition reste 0 :
P(intact)=(1-p)(1-alpha)^(l-1).
Cela découle du produit des transitions conditionnelles, pas d'une hypothèse d'indépendance des octets. Le modèle iid est le cas alpha=p,beta=1-p. La longueur moyenne d'une série de 1 est 1/beta : loi géométrique.
Fixer p=1e-4 et beta=0.01 (séries de 100 octets en moyenne). alpha=p beta/(1-p)=0.000001000100010001. Pour l=131072 : P(intact)=0.877056224211, contre 0.00000202922745 iid, malgré le même nombre moyen de substitutions np. Donc J_M(l)=a/l+b[1-(1-p)(1-alpha)^(l-1)].
Poser mu=-ln(1-alpha), B=(1-p)exp(mu). J_M=a/l+b-bB exp(-mu*l), J_M'=-a/l²+bB*mu exp(-mu*l). La même résolution s'applique en remplaçant le coefficient exponentiel b par bB, mais en conservant la constante b. Avec a=32,b=1 : minimum local l=5672.91982966 ; vérifier mu*l<1, donc coût inférieur à limite b et minimum global sur l>=1. J_M=0.0113967002452. L'approximation sqrt(a/(b alpha))=5656.571400. À densité égale, le minimum continu est ~9.74 fois plus grand que le cas iid. Ce n'est pas un modèle calibré de SQLite.
Si le masque indépendant de X est Markov et que les substitutions conditionnellement au masque sont indépendantes uniformes parmi 255 valeurs, Y connaissant X détermine le masque. Par chaîne de l'entropie :
H(Y|X)=H(M|X)+H(Y|M,X)=H(M)+np log2(255).
H(M)=H(M_1)+sum_{i=2}^n H(M_i|M_{i-1})=h2(p)+(n-1)[(1-p)h2(alpha)+p h2(beta)].
Le taux asymptotique en bits/octet est (1-p)h2(alpha)+p h2(beta)+p log2(255), soit 0.000103611097 octet de code/octet original après division par 8, contre 0.000284058609 iid. Ainsi corrélation des modifications peut changer simultanément la conservation exacte et le coût informationnel du delta. Estimer la structure des edits, non uniquement p.

### 5. Géométrie des lectures
Pour phase uniforme modulo l et q octets contigus, le nombre de blocs lus est 1+sum_{j=1}^{q-1} I_j où I_j indique une frontière de bloc entre deux octets. E[I_j]=1/l. Donc E[octets décodés]=l*(1+(q-1)/l)=l+q-1. Une contrainte d'amplification moyenne A impose (l+q-1)/q<=A, soit l<=1+q(A-1). Hypothèses : lecture sans cache, loin des bords, décodage intégral, aucun delta. Une moyenne ne borne pas le p95.

## MT-003 — Stabilité : preuve d'impossibilité et borne de resynchronisation

1. Pour un mot constant, tout voisinage intérieur de rayon r est identique. Un prédicat local invariant par translation sans état prend une unique valeur sur tous ces voisinages. S'il vaut 1, les ancres sont espacées d'un octet ; s'il vaut 0, sur un mot arbitrairement long le trou sans ancre est arbitrairement long. Donc pas de min>1 et max fini simultanés sur tous les mots. Les exceptions périodiques, états et constructions hiérarchiques ne sont pas couverts.
2. Exemple de propagation : flux sans ancres, coupures forcées aux positions M,2M,... . Insérer un octet au début. Les nouvelles positions restent M,2M,... en coordonnées nouvelles ; remappées dans l'ancien suffixe elles deviennent M-1,2M-1,..., jamais égales aux anciennes pour M>1. Le rayon peut croître avec la longueur du flux. Cela ne signifie pas que les chunks constants ne sont pas dédupliqués.
3. Si une frontière acceptée commune b réinitialise entièrement l'état, suffixes et paramètres identiques, la première décision après b est identique par déterminisme. Supposer par induction les k frontières identiques ; à la k-ième frontière l'état est à nouveau identique et suffixes identiques ; la (k+1)-ième est identique. Ainsi toutes les suivantes. Ce lemme ne fournit pas l'existence de b.
4. Si la probabilité conditionnelle de succès dans chaque fenêtre w sachant tous les échecs précédents est >=rho, alors P(T>kw) est le produit de k probabilités conditionnelles d'échec, chacune <=1-rho. Donc P(T>kw)<=(1-rho)^k. Pour un entier non négatif K=ceil(T/w), E[K]=sum_{k>=0}P(K>k)<=sum_{k>=0}(1-rho)^k=1/rho. Ainsi E[T]<=w/rho. Pour P(T>kw)<=delta, prendre k>=ln(delta)/ln(1-rho) (division par un nombre négatif renverse le sens). w=64 Kio,rho=.25,delta=.05 : E[T]<=256 Kio ; k=ceil(10.413...)=11 ; 704 Kio. Aucune valeur rho établie pour FastCDC ou R4.
5. Pour les insertions/suppressions groupées, le remappage doit être défini par le script d'édition ; plusieurs alignements peuvent être valides. Une théorie de synchronisation réelle doit établir une ancre commune admissible, ou une borne sur la probabilité conditionnelle rho. Ne pas assimiler similarité d'empreintes et resynchronisation. Problème ouvert.

## MT-004 — Graphe, état partagé et réduction

### 1. DP additive
Pour positions candidates 0,2,4,6, arcs admissibles et coûts : 0->2=4, 0->4=7, 2->4=1, 2->6=8, 4->6=2. D(0)=0 ; D(2)=4 ; D(4)=min(7,4+1)=5 ; D(6)=min(4+8,5+2)=7. Chemin 0->2->4->6, coût 4+1+2=7. Tout chemin optimal vers j se termine par un arc i->j ; si son préfixe n'était pas optimal vers i, remplacer par un préfixe moins cher améliorerait le chemin, contradiction. Ordre topologique, chaque arc évalué une fois, O(V+E), hors calcul du coût des arcs.

### 2. Coûts partagés
A et B ont chacun une représentation autonome de coût 6 ; référence de coût 1 et base commune de coût 8. Quatre combinaisons : autonome/autonome=12, référence/autonome=15, autonome/référence=15, référence/référence=10. Un choix glouton autonome pour A peut ensuite empêcher l'ouverture rationnelle de la base pour B. État de DP : D(j,S) coût minimal arrivé à j avec exactement S bases ouvertes. Transition par arc e=(i,j) nécessitant H_e : D(j,S union H_e)=min(D(j,S union H_e),D(i,S)+a_e+sum_{h in H_e\S}d_h). Initial D(0,vide)=0 ; autres inf. Les coûts futurs dépendent seulement de S sous ce modèle ; induction comme précédemment. Au plus 2^K ensembles pour K bases. En pratique des coûts réels peuvent dépendre de l'ordre ou des caches, non représentés.

### 3. NP-difficulté du sous-problème abstrait
Entrée Set Cover : univers U, familles S_1,...,S_K, entier k. Créer une base b_j de coût 1 pour chaque S_j. Pour chaque u_i, exiger un objet représenté par une référence de coût 0 à une base b_j autorisée iff u_i appartient S_j. Si une couverture de <=k ensembles existe, ouvrir leurs bases, affecter chaque u_i à une base qui le couvre : coût <=k. Réciproquement, toute représentation de coût <=k ouvre <=k bases, et chaque élément référence une base autorisée ; leurs ensembles couvrent U. Construction de taille polynomiale en la liste d'incidences. Un certificat est la liste des bases et affectations, vérifiable en temps polynomial. Le problème de décision abstrait est NP-complet. Cette réduction ne réalise pas les incidences arbitraires avec de vrais chunks ou codecs : aucune preuve de NP-difficulté de TholosVault concret.

## MT-005 — Hiérarchie, coût total et bornes de lecture

Arbre binaire, feuilles couvrant la source sans chevauchement. À une feuille, seule action directe de coût c_v. À un noeud, soit encoder directement coût c_v, soit signaler la subdivision coût s_v puis encoder les deux enfants. Si les coûts sont additifs et les bases externes fixées, les enfants sont indépendants ; minimiser leur somme revient à minimiser chacun. Induction donne F(v)=min(c_v,s_v+F(g)+F(d)).
Exemple : racine c=90, s=2 ; enfant gauche c=30,s=2, feuilles 15 et 20 ; enfant droit c=70,s=2, feuilles 18 et 20. F(gauche)=min(30,2+15+20)=30 ; F(droit)=min(70,2+18+20)=40 ; F(racine)=min(90,2+30+40)=72. Le niveau racine coûte 90 ; le niveau enfants coûte 2+30+70=102 ; le niveau feuilles coûte 2+2+2+15+20+18+20=79. La coupe optimale coûte 72 dans cet exemple. Tous les coûts de signalement sont inclus ; le résultat peut s'inverser si les bases sont partagées entre sous-arbres.
Lecture q contiguë : les extents intérieurs sont contenus dans q ; seule la première et la dernière unité peuvent dépasser les bords, chacune d'au plus B-1 octets. Donc longueur décodée <=q+2(B-1). Si une seule unité de taille <=B est touchée et si elle dépend d'une base autonome de taille <=B, décoder <=2B octets hors index. Avec q=4096,B=16384 et une seule unité cible : <=32768, amplification <=8 ; sans dépendance, <=4. Un budget 4x peut donc exclure le delta de taille 16 Kio même s'il est très économique en stockage.
Amortissement : m objets autonomes de coût c, nouvelle base coût B0 et chacun delta coût d (inclure signalement). Gain=mc-(B0+md)=m(c-d)-B0. Si c>d, gain strict iff m>B0/(c-d). Pour c=1200,d=100,B0=4000 : seuil >3.636, donc m>=4 ; avec 3, 3600 vs 4300 ; avec 4, 4800 vs 4400. Si la base est préexistante à coût marginal nul, d<c suffit pour le stockage, pas pour les autres contraintes.

## MT-006 — Regret, généralisation, apprentissage de probabilités

### 1. Regret ponctuel
a* minimise c(a), ahat minimise chat(a). Si |chat(a)-c(a)|<=eps pour tout a, décomposer c(ahat)-c(a*) = [c(ahat)-chat(ahat)] + [chat(ahat)-chat(a*)] + [chat(a*)-c(a*)]. Les termes sont <=eps, <=0, <=eps. Donc <=2eps. La borne est serrée pour deux actions, c1=0,c2=2eps-delta, chat1=eps, chat2=eps-delta, 0<delta<2eps : le choix du modèle perd 2eps-delta. Si une borne uniforme n'est pas valide, aucune garantie ponctuelle.
Pour baseline b et candidat a, gain net c(b)-c(a)-r >= chat(b)-chat(a)-2eps-r. Condition suffisante pour gain strict : chat(b)-chat(a)>2eps+r. Le coût r doit être compté même sur les cas où le routeur revient au témoin. Une politique de préfiltrage à coût nul n'est pas présumée.

### 2. Hoeffding et union bound
Pour chaque politique fixée h, pertes indépendantes L_i(h) dans [0,1] de moyenne R(h). Hoeffding : P(|Rhat(h)-R(h)|>eps)<=2exp(-2n eps²). Pour M politiques finies prédéfinies, l'événement qu'au moins une viole la borne est union de M événements, donc probabilité <=2M exp(-2n eps²). Sur l'événement complémentaire, R(hhat)-R(h*)=[R(hhat)-Rhat(hhat)]+[Rhat(hhat)-Rhat(h*)]+[Rhat(h*)-R(h*)]<=2eps. Fixer regret gamma et eps=gamma/2. Exiger 2M exp(-n gamma²/2)<=delta. En prenant ln : ln(2M/delta)<=n gamma²/2. Donc n>=2 ln(2M/delta)/gamma². M=1024,gamma=.03,delta=.05 : 2M/delta=40960 ; quotient=23600.7805771 ; ceil=23601. Une borne suffisante conservatrice, non estimation de la taille nécessaire en pratique. Les unités iid sont des corpus, pas des chunks corrélés. Source originale https://doi.org/10.1080/01621459.1963.10500830.

### 3. Prédiction probabiliste et coût du modèle
Pour source P et prédicteur Q positif sur support P, E_P[-log2 Q]=sum P log2(1/P)+sum P log2(P/Q)=H(P)+D_KL(P||Q). Par concavité du log, sum P log2(Q/P)<=log2(sum_support Q)<=0, donc KL>=0. Le prédicteur améliore le coût en réduisant la divergence du modèle, non en changeant H(P). Un codeur entropique effectif et un Q disponible au décodeur sont nécessaires pour approcher cette longueur. À distinguer d'un routeur qui décide seulement à l'encodage. Si Q est transmis pour m bits, gain brut cumulé doit dépasser m, avant coût CPU/lecture. Aucun modèle profond n'a encore justifié son coût.

## MT-007 — Théorème restreint de composition et bilan critique

### 1. Construction réversible
Un objet logique est décrit par une action (direct, exact, delta, composé), longueur et paramètres. Base delta autonome déjà disponible, sans chaîne ; référence exacte identifie un objet autonome de mêmes octets. Pour direct : le codec inverse restitue x par hypothèse. Pour exact : lire la base connue égale à x. Pour delta : inverse conditionnel sur base et patch restitue x par hypothèse. Pour composé : supposer par induction que chaque enfant restitue son intervalle ; les concaténer dans l'ordre et vérifier couverture et longueurs. La preuve se termine car l'arbre est fini et les bases autonomes. Le décodeur n'a pas besoin du prédicteur. BLAKE3 contrôle l'intégrité avec une hypothèse cryptographique ; ce n'est pas une preuve mathématique d'absence de collisions.

### 2. Composition économique
Pour une partition fixée et des bases déjà payées, soient c_i coût de référence autonome et d_i le coût minimal des actions autorisées, tous coûts locaux compris. Si action autonome admissible, d_i<=c_i. Si enveloppe hybride coûte H supplémentaires, C_hybrid=H+sum d_i, C_ref=sum c_i ; gain=sum(c_i-d_i)-H. Gain strict iff sum(c_i-d_i)>H. En présence de bases non payées, ajouter leurs coûts d'ouverture une seule fois ; l'argument local ne suffit plus (MT-004). Avec prédicteur d'erreur uniforme eps_i et choix minimisant les coûts prédits, coût local <=d_i+2eps_i. Donc borne suffisante pour gain net : sum(c_i-d_i)>H+sum(2eps_i+r_i). Ce résultat n'est valide que dans le modèle indépendant à bases fixées et budgets locaux admissibles. Pas de garantie end-to-end sur latence, RSS, restauration après corruption ou déduplication globale.

### 3. Deux contre-exemples à la stratégie générale
- Même p, structures d'édition différentes : MT-002 (iid contre Markov). Une règle de granularité fonction de p seul ne peut optimiser les deux exemples dans le modèle continu.
- Coût de routeur : si toutes les actions ont même coût qu'une baseline, toute surcharge positive rend le système hybride perdant. Plus d'experts ne garantit pas de gain net ; inclure coût de recherche des candidats.

### 4. Questions ouvertes, sans faux statut de résolution
- Modèle d'insertions/suppressions et déplacement, alignement latent, coût d'alignement et distribution de longueur.
- Ancres obligatoires communes en présence de contraintes min/max ; aucune preuve pour FastCDC/R4 réel.
- Coûts de Zstd, parité, métadonnées et bases partagées sur données réelles : pas encore de modèle validé ; le coût indépendant est une abstraction.
- Comparaison aux méthodes existantes (antériorités à consolider), bornes de regret avec dépendances globales, évaluation de la valeur de l'information pour un routeur.
- Pas de décision de changer la production. Pas de modèle entraîné. Pas de résultat de compression nouveau.

Les résultats de ce cahier sont traçables par calcul, mais une démonstration interne n'est pas une revue indépendante. Le modèle Markov fournit une direction théorique précise : étudier la distribution et l'organisation des éditions, pas uniquement leur densité. Les calculs sont des conséquences de modèles, pas des mesures.


## Annexe — contrôle numérique indépendant (exécuté)

Les évaluations de Newton en JavaScript ont été recoupées dans un second environnement Python/SciPy, par résolution de la dérivée avec brentq (méthode différente). Calcul exact du coefficient binomial avec math.comb et énumération des quatre affectations du cas partagé.

~~~python
import math, itertools
from scipy.optimize import brentq

p, n, a, beta = 1e-4, 131072, 32, .01
alpha = p*beta/(1-p)
h = lambda x: -x*math.log2(x)-(1-x)*math.log2(1-x)
for name, alpha0, B in [
    ('iid', p, 1),
    ('Markov', alpha, (1-p)/(1-alpha))
]:
    mu = -math.log1p(-alpha0)
    f = lambda l: -a/l**2+B*mu*math.exp(-mu*l)
    l = brentq(f, 1, 2/mu)
    j = a/l+1-B*math.exp(-mu*l)
    print(name,l,j,B*math.exp(-mu*n))
print('exact entropy', n*(h(p)+p*math.log2(255))/8,
      'combinatorial', math.log2(math.comb(n,13))+13*math.log2(255))
print('Markov entropy rate',
      ((1-p)*h(alpha)+p*h(beta)+p*math.log2(255))/8)
print('quantile', math.ceil(math.log(.05)/math.log(.75)),
      'sample bound', math.ceil(2*math.log(40960)/.03**2))
print('shared cost enumeration',
      [(i,j,6*(2-i-j)+i+j+8*bool(i+j))
       for i,j in itertools.product((0,1),repeat=2)])
~~~

Sortie observée :

~~~
iid 582.3862605025184 0.11152430371939781 2.0292274503102803e-06
Markov 5672.919829661134 0.011396700245151159 0.877056224211343
exact entropy 37.232129999078126 combinatorial 292.3898411622621
Markov entropy rate 0.00010361109698594906
quantile 11 sample bound 23601
shared cost enumeration [(0, 0, 12), (0, 1, 15), (1, 0, 15), (1, 1, 10)]
~~~

Ce contrôle numérique ne constitue ni une vérification formelle des preuves ni une qualification de l'algorithme.
