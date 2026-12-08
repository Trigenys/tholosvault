# MT-012 — Optimisation des graines sous redondance structurée

Réponse à la revue Claude tour 4, dernière de cette session ; PR #118, suite MT-011. Résultats conditionnels, aucune mesure industrielle. Ne pas confondre nombre de descripteurs renvoyés, coût de construction de l'index, coût de résolution et probabilité de retrouver la provenance utile.

## 1. Lemme des progressions : preuve complète et optimalité

Pour un motif w de longueur k>=1, prendre trois occurrences consécutives i<j<l dans une fenêtre de k+2 débuts consécutifs (diamètre k+1). Poser a=j-i, b=l-j. Alors a,b<=k et a+b<=k+1. Les recouvrements imposent les périodes a,b (la période k est triviale). Avec g=gcd(a,b)>=1, k>=a+b-g ; Fine-Wilf implique la période g. Les trois copies de w ont mêmes phases modulo g, leurs intervalles se touchent ou se chevauchent ; leur union est g-périodique. Si a>g, une copie complète commence en i+g, strictement entre i,j, contradiction. De même b>g contredit consécutivité. Donc a=b=g. Appliquer à chaque triplet successif ; 0,1,2 occurrences se traitent trivialement. La progression est locale à la fenêtre. Optimalité pour chaque k : X=0^(k+1) 1 0^k et w=0^k ; les seuls débuts sont 0,1,k+2 (fenêtre de k+3 positions), écarts 1 et k+1 différents. Aucun résultat de nouveauté : liens avec IPM/Fine-Wilf, voir références.

M=n-k+1 (1<=k<=n). F_k(w)=nombre d'occurrences ; G_k(w)=minimum de progressions arithmétiques non vides dont les listes disjointes partitionnent les occurrences. G=0 si absent. Partitionner les M positions possibles en fenêtres disjointes de k+2 débuts : au plus ceil(M/(k+2)) progressions non vides, donc G<=min(F,ceil(M/(k+2))). Une construction explicite, pas garantie que tout glouton trouve le minimum. Pour F>0, Gamma=F/G est un rapport de nombres de descripteurs, pas de bytes. Un triplet coûte des bits pour départ/pas/cardinalité, un singleton peut employer un code dédié ; le dictionnaire, les structures d'accès, métadonnées et le coût de construction sont à inclure. Pour une région strictement périodique les occurrences d'une phase constituent une progression ; plusieurs phases peuvent donner le même mot et les bords/autres régions ajouter des progressions. Cas particulier d'une source de période d avec d symboles distincts : chaque mot présent correspond à une phase, G=1. Source constante G=1. Source à mots uniques G=1 aussi. La complexité structurelle ne découle donc pas de la multiplicité ou de l'entropie seules.

## 2. Coût exact de restitution et limite de l'ambiguïté

Pour une requête intacte issue d'une position uniforme de X, P(w)=F_k(w)/M. Moyenne de descripteurs :
barG(k)=sum_w F_k(w) G_k(w)/M.
barG<=min(M*2^(-H2),ceil(M/(k+2))) par MT-011 et borne ponctuelle.
Pour une cible Y, utiliser sa distribution Q_k des graines interrogées, y compris les mots absents. E_Q G=sum_w Q_k(w)G_k(w), E_Q F de même. Dans le modèle de substitutions uniformes MT-001, Q_k(w)=sum_v F_k(v)/M * product_j T(v_j,w_j), T(a,b)=1-p si a=b, p/255 sinon. Conditionnellement à la survie de la graine alignée, la distribution est celle de X puisque la probabilité de survie est indépendante du mot. Sans cette condition, barG n'est pas nécessairement le coût moyen réel.

Renvoyer G triplets demande O(G) opérations de sortie après lookup, si les triplets existent déjà. Énumérer tous les F candidats demande Omega(F) sorties. Une progression ne prouve pas que toutes ses positions sont équivalentes pour l'extension ou le coût de la base. Exemple X=A^N B, motif A^k, requête A^k B : seul le dernier début de la progression se prolonge exactement jusqu'au B. On peut exploiter des structures de recherche pour trouver ce début, mais une simple sélection arbitraire d'un représentant perd le match. Dans un modèle d'oracle arbitraire de coûts de provenance c(j), trouver le minimum exact parmi F positions requiert F inspections dans le pire cas : si une position n'est pas inspectée, lui assigner un coût plus faible que tous les autres sans changer les réponses observées. Cette borne ne couvre pas des coûts structurés ou un index qui pré-calcule ces informations. Une AP n'est pas une borne O(G) pour l'alignement réel. LCE, suffix arrays/IPM et agrégations de coûts structurés sont des concurrents. Si la tâche exige de retrouver un indice de provenance U uniforme parmi les positions source, H(U|W=w)=log2 F_k(w) (condition uniforme dans la classe) ; coder les triplets ne supprime pas cette ambiguïté informationnelle. Si toute position donnant le même contenu et coût est admissible, identifier U n'est pas nécessaire.

## 3. Probabilité de survie et fonction de coût

Soit k dans un ensemble fini de longueurs admissibles K, et 0<p<1. Une graine contiguë prédésignée de k octets, dans le canal iid substitutions MT-001, survit avec s_k=(1-p)^k=exp(-lambda*k), lambda=-ln(1-p). Ce n'est pas la probabilité qu'un index renvoie au moins un résultat, ni la probabilité de trouver une autre correspondance utile. Le rappel effectif R_k peut être inférieur à s_k si l'index est échantillonné ou si l'extension échoue ; il peut être supérieur si une autre position suffit. Modèle exact ci-dessous avec S=succès de la tentative selon un objectif explicite.

Coût par tentative en unité homogène, par exemple temps :
C(k)=C_lookup(k)+c_g E_Q[G_k]+c_v E_Q[V_k]+C_extend(k),
où V_k compte les inspections individuelles ou opérations résiduelles de résolution après AP ; C_extend contient autres coûts de vérification, sans double comptage. Le coût amorti de construire les index, leur mémoire et coût de stockage doivent être inclus ou contraints séparément. Le coefficient c_g n'est pas supposé universel. Le profil de G n'est pas présumé monotone.

Modèle RENEWAL : tentatives iid avec même k et mêmes distribution conjointe (coût, succès), probabilité R_k>0. Après une tentative ratée, repartir d'une tentative indépendante ; pas de limite de budget ni de réutilisation de résultats. L'espérance W vérifie W=C(k)+(1-R_k)W ; donc W=C(k)/R_k. La corrélation entre coût et succès au sein d'une tentative n'invalide pas la formule, puisque le coût moyen est inconditionnel et les tentatives suivantes indépendantes. Pour une cible fixe, des seeds chevauchantes ou des échecs persistants, cette hypothèse ne s'applique pas. Si l'objectif est de retrouver la graine prédésignée, avec index complet et résolution garantie quand elle survit, et si on compte cette seule condition comme succès, prendre R_k=s_k. Alors
k*=argmin_{k dans K} exp(lambda*k) C(k).
Critère discret exact : W(k+1)<W(k) iff C(k+1)<(1-p) C(k) (C(k)>0). Sans unimodalité, comparer tous les k admissibles, ne pas s'arrêter au premier minimum local. Ce critère isole le bénéfice marginal nécessaire pour compenser la perte de survie.
Modèle SINGLE : une tentative suivie d'un fallback de coût additionnel moyen constant D_f en cas d'échec. Coût = C(k)+(1-R_k)D_f. Si le fallback dépend de k ou de l'état, remplacer D_f par l'espérance conditionnelle. Critère et optimum différents du renewal. Aucun k* universel n'est déduit de p ou de H2 seuls.
Avec rappel minimal s_min pour une graine prédésignée, s_k>=s_min impose k<=floor(ln(s_min)/ln(1-p)), si le domaine contient une solution. Pour des mutations Markov stationnaires (MT-002), s_k=(1-p)(1-alpha)^(k-1) ; ratio s_(k+1)/s_k=1-alpha, donc seuil discret devient C(k+1)<(1-alpha) C(k). Pour r graines disjointes iid dans le canal de substitutions, survie d'au moins une =1-product_i(1-(1-p)^k_i), même longueurs =1-(1-s_k)^r ; pas valable pour fenêtres chevauchantes ou indels. Avec budget déterministe t substitutions, t+1 graines disjointes dans une région alignée garantissent au moins une intacte, par pigeonhole (si assez de place). Ne garantit pas l'extension ni la sélection de provenance. Antériorités en bioinformatique.

## 4. Un optimum analytique sous modèle stylisé

Pour isoler l'effet des progressions, modéliser le coût moyen complet par C(k)=A+D exp(-beta k), A>0,D>=0,beta>0, sans coût marginal de lecture de la graine (hypothèse, pas ajustement de données). A représente le coût incompressible, D la part décroissante liée aux descripteurs et/ou à la résolution. beta est la pente effective de cette part ; elle n'est pas automatiquement H2 ni log(alphabet). Sous renewal et s_k, W(k)=A exp(lambda k)+D exp((lambda-beta)k).
W'=exp(lambda k)[lambda A+(lambda-beta)D exp(-beta k)].
Si beta<=lambda ou D=0, W'>0 (avec lambda>0) : plus petit k admissible.
Si beta>lambda,D>0, W'=0 iff exp(-beta k)=lambda A/[D(beta-lambda)], soit
k0=(1/beta) ln[D(beta-lambda)/(lambda A)].
W''=lambda² A exp(lambda k)+D(lambda-beta)² exp((lambda-beta)k)>0 ; unique minimum global sur R, puis borner à l'intervalle admissible ; pour entiers, comparer voisins admissibles de k0 ou bornes. Pour domaine non contigu, comparer le voisin admissible inférieur/supérieur. Si p=0, le coût stylisé est non croissant et optimum au plus grand k admissible (si D=0 indifférence). Si p=1, aucune graine positive ne survit.
Avec coût de lecture/probe croissant ck (c>=0), C=A+ck+D exp(-beta k). W'=exp(lambda k)[lambda(A+ck)+c+(lambda-beta)D exp(-beta k)]. Pour beta>lambda le crochet est strictement croissant si c>0 ou D>0, donc au plus une racine ; résoudre numériquement et borner au domaine. Ce modèle est seulement une famille de fonctions, pas une loi générale du coût des AP.

Exemples calculés p=0.0001, A=1, k entiers 1..64, lambda=-ln(.9999) :
- D=131064,beta=ln(256) : k0=4.0948449740492885, k*=4, W=1.0004306279448218.
- D=131064,beta=ln(2) : k0=29.758577648719644, k*=30, W=1.0031270845827982.
- D=10,beta=ln(2) : k0=16.080593801411585, k*=16, W=1.001754193055282.
- D=0,beta=ln(2) : k*=1, W=1.000100010001.
Ces D,beta sont paramètres illustratifs non calibrés. Le premier est inspiré du déclin des collisions d'un modèle uniforme avec M gelé, pas une mesure de coût AP. La comparaison D=131064 vs 10 à beta identique isole l'effet de réduire la part de coût évitable. Si G=1 pour une source constante et que le coût de résolution est indépendant de k et de F, le terme des descripteurs seul ne justifie pas de grandes graines. Si V~F, cette conclusion ne suit pas. Une preuve supplémentaire doit montrer comment optimiser directement une progression pour les extensions et les coûts d'accès. Une source uniforme aux graines déjà uniques peut avoir le même G=1. Ainsi le bon critère n'est pas uniquement l'aléa, mais la distribution conjointe des coûts de représentation et de résolution, des éditions et de la valeur des matches.

## 5. Contrôles effectués et reproduction

Python exécuté : tous les mots binaires de longueur 1..12, k<=5 ; pour chaque liste de positions, chaque triplet consécutif de diamètre <=k+1 vérifie des écarts égaux. Total 33422 triplets admissibles. Vérification du contre-exemple généralisé k=1..32. Calculs des quatre optima analytiques et énumération de tous les k=1..64. Aucun benchmark, aucune mesure de temps, ni validation d'un index réel.

~~~python
import itertools, math
from collections import defaultdict
checks=0
for n in range(1,13):
    for x in itertools.product(range(2),repeat=n):
        for k in range(1,min(5,n)+1):
            occ=defaultdict(list)
            for i in range(n-k+1):
                occ[x[i:i+k]].append(i)
            for ps in occ.values():
                for a,b,c in zip(ps,ps[1:],ps[2:]):
                    if c-a<=k+1:
                        assert b-a==c-b
                        checks+=1
assert checks==33422
for k in range(1,33):
    x=b'0'*(k+1)+b'1'+b'0'*k
    assert [i for i in range(len(x)-k+1)
            if x[i:i+k]==b'0'*k]==[0,1,k+2]
lam=-math.log1p(-.0001)
for D,beta in [(131064,math.log(256)),(131064,math.log(2)),
               (10,math.log(2)),(0,math.log(2))]:
    k0=math.log(D*(beta-lam)/lam)/beta if D and beta>lam else None
    print(D,beta,k0,min((math.exp(lam*k)*(1+D*math.exp(-beta*k)),k)
                        for k in range(1,65)))
~~~

## 6. Positionnement et clôture de la session

- Kociumaka, Radoszewski, Rytter, Walen, Internal Pattern Matching Queries in a Text and Applications, SODA 2015 https://doi.org/10.1137/1.9781611973730.36 ; version étendue https://doi.org/10.1137/23M1567618 ; Logarithmic-Time Internal Pattern Matching Queries in Compressed and Dynamic Texts, 2026 https://doi.org/10.1007/s00224-026-10266-x. Antériorités sur l'occurrence en AP et la recherche compacte ; la fenêtre exacte k+2 doit être comparée formellement à leurs lemmes, pas revendiquée inédite.
- Xin et al., Optimal seed solver: optimizing seed selection in read mapping, Bioinformatics 2016 https://doi.org/10.1093/bioinformatics/btv670 ; Analytic Combinatorics for Computing Seeding Probabilities, 2018 https://doi.org/10.3390/a11010003 ; optimisation fréquence/longueur et survie déjà étudiées en bioinformatique. La formule stylisée ci-dessus est une application élémentaire de l'optimisation, pas une contribution originale établie.
- MT-001..012 établissent une base conditionnelle : redondance conditionnelle, géométrie des edits, représentation relative adressable, multiplicité et répétitions, coût de recherche. Les théorèmes de Claude A/B sont documentés dans MT-011, la fenêtre AP dans MT-012. Les comparaisons empiriques réelles, l'originalité, la découverte d'alignements à coût borné et les structures de résolution collective restent ouvertes.
- Décision provisoire : ne pas relancer R5 ni entraîner TALE. FastCDC/R4 restent candidats de découverte, non arbitres de la représentation. Comparer les antériorités RLZ/IPM/suffix arrays et la pertinence des AP sous coût complet, avant d'autoriser un prototype. Aucun k ni B de production fixé. PR #118 demeure brouillon. Une revue indépendante de MT-012 reste requise.