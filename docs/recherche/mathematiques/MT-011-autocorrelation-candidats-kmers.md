# MT-011 — Autocorrélation, suppressions contiguës, ancres locales et ambiguïté des k-mers

Réponse à la revue Claude tour 3, PR #118. Résultats théoriques conditionnels, vérifications exhaustives petites tailles. Aucun benchmark, aucune décision de format. Pas de revendication de nouveauté. La compression relative COPY/LITERAL de MT-010 est explicitement une construction de la famille RLZ.

## 1. Revue des théorèmes de Claude

Indices à partir de zéro, X de longueur n. Pour d dans [1,n], E_d(i)=1 si X_i=X_{i+d}, pour 0<=i<n-d. Pour les suppressions contiguës de d symboles aux positions j<j', les deux résultats diffèrent éventuellement sur [j,j') : l'un y lit X[i+d], l'autre X[i]. Ils sont identiques iff toutes ces égalités sont vraies. Les classes de positions de suppression sont donc les composantes de la chaîne de n-d+1 positions dont une arête existe iff E_d(i)=1. Nombre D_d=n-d+1-sum E_d=1+R_d, où R_d est le nombre de désaccords. Pour d=n, un seul résultat vide.

Insertion contiguë de p>=1 symboles, alphabet q>=2. Pour un résultat Y et une insertion en j>0, une insertion en j-1 est possible iff le dernier symbole du littéral de longueur p égale X[j-1] : dans ce cas, déplacer ce symbole à l'autre extrémité suivant la rotation décrite par Claude (le nouveau littéral est X[j-1] suivi des p-1 premiers symboles). Si un représentant existe à j'<j, le suffixe de Y à partir de j'+p correspond à celui de X, donc Y[j+p-1]=X[j-1] ; le déplacement à j-1 est possible. Ainsi absence de voisin à gauche équivaut à représentant le plus à gauche. Compter q^p à j=0 et q^p-q^(p-1) à chacune des n autres positions. I_p=q^(p-1)[q+n(q-1)]. Le nombre de sorties est indépendant de X. Pour une description uniforme à longueur fixe, ceil(log2 D_d) et ceil(log2 I_p) bits sont respectivement suffisants et nécessaires si paramètres connus. Pour une distribution non uniforme, l'entropie moyenne peut être moindre. Une position de provenance n'est pas forcément connue après décodage de la seule classe de sortie.

## 2. Autocorrélation de mots

k>=1. C_k(d)=sum_{i=0}^{n-d-k} prod_{j=0}^{k-1} E_d(i+j), somme vide n-d<k. Une fenêtre contribue 1 iff les k-mers aux positions i et i+d sont égaux. C_1(d)=n-d+1-D_d. Soient ell_{d,j} longueurs des séries maximales de 1 dans E_d. Une série de longueur ell contient max(0,ell-k+1) fenêtres entièrement égales, et aucune fenêtre valide ne traverse un 0. Donc C_k(d)=sum_j max(0,ell_{d,j}-k+1). Première différence C_k-C_{k+1}=nombre de séries de longueur >=k. Deuxième différence C_k-2C_{k+1}+C_{k+2}=nombre de séries de longueur exactement k. C'est une identité de comptage, pas une mesure de coût CPU.

Avec m=n-d, R_d=D_d-1, il y a max(0,m-k+1) fenêtres possibles. Chaque désaccord invalide au plus k fenêtres ; union bound : C_k>=max(0,m-k+1-k R_d). Les A=m-R_d égalités peuvent produire au plus max(0,A-k+1) fenêtres (si plusieurs séries non vides, concentrer leurs longueurs dans une seule ne diminue pas le nombre de fenêtres). Ainsi max(0,n-d+1-k D_d)<=C_k(d)<=max(0,n-d-k+2-D_d). Ces bornes restent valides pour les sommes vides. Si D_d=1 (d-périodicité exacte), les bornes coïncident et C_k=max(0,n-d-k+1).

La seule autocorrélation de symboles, même à tous les décalages, ne détermine pas C_k. Contre-exemple trouvé par énumération : X=001001110, Y=001110110, n=9, profil (A_1,...,A_8) identique (4,2,3,3,2,0,1,1). Donc tous les D_d identiques. Pour k=2, X a 4 k-mers de fréquence 2 ; Y a fréquences (3,2,2,1). Nombre de paires égales : 4 vs 5. Profils C_2 : (1,0,2,0,1,0,0) vs (1,0,2,2,0,0,0). La géométrie des égalités importe. Ne pas annoncer une fonction exacte des seuls D_d pour k>1.

## 3. Multiplicité et coût de découverte

Index exact exhaustif de tous les M=n-k+1 k-mers, n>=k. f(w)=nombre d'occurrences de w. P_k=sum_w C(f(w),2)=sum_{d=1}^{n-k} C_k(d), car toute paire de positions égales a un unique décalage positif. À une position i de X tirée uniformément, requête w=X[i:i+k] : P(w)=f(w)/M, donc E[F]=sum_w f(w)^2/M = 1+2 P_k/M. Si on exclut la position connue i, E[F-1]=2P_k/M. Pour p_w=f(w)/M, E[F]=M sum p_w²=M 2^(-H_2), où H_2=-log2 sum p_w² est l'entropie de Rényi d'ordre 2 de la distribution des k-mers (distincte du h2 binaire). Si Fmax est la multiplicité maximale, C(Fmax,2)<=P_k donc Fmax<=floor((1+sqrt(1+8P_k))/2), aussi <=M. Markov sur F-1 : P(F>=r)<=min(1,2P_k/[M(r-1)]) pour r>1. Le nombre d'occurrences explicitement renvoyées par un index complet donne une borne de sortie Omega(F), pas une borne pour compter ou retourner un intervalle succinct.

Pour une cible Y de M_Y k-mers (éventuellement différente), T=total des paires source-cible candidates =sum_w f_X(w) f_Y(w). Moyenne par position de Y=T/M_Y. Cauchy-Schwarz : T<=sqrt((M_X+2P_k(X))(M_Y+2P_k(Y))). Égalité si vecteurs de fréquences proportionnels. Une autocorrélation de X seule ne détermine pas les requêtes de Y : une cible peut demander un mot rare, absent ou fréquent. Pour un index de plusieurs bases, additionner les fréquences par mot ; des répétitions entre bases échappent à leurs autocorrélations internes isolées. Pour échantillonnage, remplacer les comptes exhaustifs par comptes aux positions sélectionnées ; garanties de rappel dépendent de la stratégie.

Exemples N=131072,k=8,M=131065 : constant E[F]=131065, P_k=8588951580 ; alternance de deux symboles E[F]=65532.5000038149, P_k=4294443024 ; période 16 avec 16 symboles distincts (k>=1) E[F]=8191.562530042345, P_k=536748039. Pour source iid uniforme q=256, chaque paire de k-mers distincts a probabilité q^(-k) d'égalité, même en chevauchement : les k contraintes X[i+j]=X[i+d+j] sont les k arêtes d'une forêt de chaînes par classes modulo d, donc enlèvent k degrés de liberté parmi les positions impliquées. E[P_k]=C(M,2)q^(-k)=4.656079981204403e-10 ; E[F]=1+(M-1)/q^k ~1.000000000000007. Pas de prédiction pour données réelles ; de longues répétitions éloignées, et pas seulement les petites périodes, peuvent accroître la multiplicité. Un hash collisionnant entre mots différents constitue une erreur de filtrage distincte ; égalité d'un k-mer n'est pas une fausse égalité.

## 4. Lien quantitatif avec MT-003

Pour un prédicat d'ancre déterministe dépendant exclusivement d'un voisinage de largeur w=2r+1, comparer les ancres décalées de d seulement pour les centres dont les deux fenêtres sont valides. Une paire de voisinages égaux donne le même résultat. Donc le nombre de désaccords du prédicat est <= (n-d-w+1)-C_w(d) lorsque n-d>=w, et <=w(D_d-1). Preuve : toute différence d'ancres implique une fenêtre avec au moins un 0 de E_d ; chaque 0 atteint au plus w fenêtres. Les trois phénomènes ont ainsi un objet commun, le masque E_d, mais pas une équivalence universelle : suppression contiguë dépend de C_1 ; multiplicité dépend de tous C_k(d) ; candidature locale dépend de la fonction et de l'égalité de voisinages. Sur région d-périodique, prédicat local invariant par translation est d-périodique à l'intérieur. Si espacement minimal exigé >d, une ancre avec partenaire à distance d est incompatible avec cette contrainte. Il ne s'ensuit pas impossibilité de toute segmentation lorsque l'espacement minimal <=d ; les coupures acceptées avec état/min/max restent distinctes des candidatures. L'instabilité interversions et resynchronisation restent à prouver pour FastCDC/R4 réel. Un faible D_d donne un témoin de répétition pour ce décalage, pas une cause unique de toutes les pertes.

## 5. Conséquences de conception et alternatives

Sur région parfaitement d-périodique de longueur L>=k, la liste des occurrences d'un k-mer à la phase de son début inclut au moins floor((L-k)/d)+1 positions (si la fenêtre commence au début de la région). On peut représenter cette progression par (origine,pas,nombre), sans énumération, avec d et frontières connus. Les occurrences à d'autres phases et hors région doivent être prises en compte ; pour k<d, plusieurs phases peuvent donner le même mot. Ne pas jeter des candidats arbitrairement si les coûts de provenance/accès diffèrent.

Pour une requête exacte Q de longueur L>=k, choisir le k-mer interne de fréquence minimale dans X (si accessible) : toute occurrence exacte de Q induit une occurrence de cette graine à son décalage interne. Décaler les positions de la liste et vérifier Q ; pas de perte de rappel des matches exacts, mais coût de recherche des fréquences à comptabiliser. Les indels et substitutions dans Q ne bénéficient pas de cette garantie. Sous substitutions iid p, pour la position alignée, P(graine intacte)=(1-p)^k. Augmenter k réduit P_k(X) monotonement, mais peut réduire rappel. Le choix de k ne découle pas de la seule autocorrélation ; étudier coûts et distribution. Fréquence/rareté des seeds et minimizers sont connues en bioinformatique.

Alternative théorique à l'énumération pour trouver le plus long préfixe exact de Q présent dans X (objectif RLZ sans coûts de provenance) : un tableau de suffixes de X. Les suffixes partageant un préfixe donné forment un intervalle lexicographique ; si un suffixe partage le préfixe de longueur L, alors au moins un voisin immédiat de Q à sa position d'insertion (prédécesseur ou successeur, y compris égalité) partage ce préfixe. Donc le meilleur LCP peut être trouvé sans énumérer tous les k-mers identiques. La recherche lexicographique coûte des comparaisons de chaînes, non automatiquement O(log n) en octets lus ; suffix array mémoire et construction à comptabiliser. Si coûts de base/provenance diffèrent, le plus long match n'est pas nécessairement le meilleur choix. À confronter aux suffix arrays, FM-index, RLZ, minimizers, FastCDC/R4 et non remplacer par un ML sans preuve.

## 6. Vérifications réellement exécutées dans Python

- Tous mots binaires de longueur 1..10 : 75772 triples (X,d,k), vérification de D_d par énumération des résultats de suppression, identité de séries, deux bornes C_k ; pour chaque X,k, vérification de sum_d C_k = sum_w C(f(w),2).
- Même domaine : 75772 contrôles supplémentaires de la seconde différence.
- Insertion contiguë : 3660 cas sur alphabets q=2,3, longueur 0..6, p=1..3, énumération des mots distincts ; formule I_p vérifiée.
- Recherche du contre-exemple à l'autocorrélation simple par énumération des mots binaires jusqu'à n=9 ; profil et fréquences ci-dessus.
- Calculs numériques des exemples de multiplicité avec entiers Python et division flottante. Aucun benchmark moteur.

Reproduction du contrôle principal :
~~~python
from itertools import product
from collections import Counter
def ck(x,d,k):
    return sum(x[i:i+k]==x[i+d:i+d+k] for i in range(len(x)-d-k+1))
def lens(x,d):
    out=[];r=0
    for a,b in zip(x,x[d:]):
        if a==b:r+=1
        elif r:out.append(r);r=0
    if r:out.append(r)
    return out
checks=0
for n in range(1,11):
    for x in product(range(2),repeat=n):
        for d in range(1,n):
            m=n-d
            runs=lens(x,d)
            a=sum(runs);r=m-a
            assert len({x[:i]+x[i+d:] for i in range(m+1)})==r+1
            for k in range(1,m+1):
                c=ck(x,d,k)
                assert c==sum(max(0,l-k+1) for l in runs)
                assert max(0,m-k+1-k*r)<=c<=max(0,m-k+1-r)
                assert c-2*ck(x,d,k+1)+ck(x,d,k+2)==runs.count(k)
                checks+=1
        for k in range(1,n+1):
            f=Counter(x[i:i+k] for i in range(n-k+1))
            assert sum(ck(x,d,k) for d in range(1,n-k+1))==sum(v*(v-1)//2 for v in f.values())
assert checks==75772
~~~

## 7. Positionnement et prochaine question

Kuruppu, Puglisi, Zobel (2010), Relative Lempel-Ziv Compression of Genomes for Large-Scale Storage and Retrieval, https://pmc.ncbi.nlm.nih.gov/articles/PMC7121420/ ; Deorowicz/Grabowski (2011), Robust relative compression of genomes with random access, https://doi.org/10.1093/bioinformatics/btr505. COPY/LITERAL et accès par frontières ne sont pas nouveaux. Statistique D2 et fréquence de k-mers déjà étudiées : https://doi.org/10.1093/bioinformatics/btz262 ; recherche de matches et échantillonnage k-mers/minimizers : https://pmc.ncbi.nlm.nih.gov/articles/PMC5794061/ ; rappel et longueur des graines : https://pmc.ncbi.nlm.nih.gov/articles/PMC10311335/. Théorème des runs : https://doi.org/10.1137/15M1011032. Liens vérifiés par recherche web, revue complète des antériorités encore requise. L'identité de comptage et ses applications ne sont pas revendiquées inédites.

Prochain travail : borne de coût de découverte sous index mémoire borné, distribution des fréquences et coût réel de provenance. Le masque E_d est un outil explicatif, pas une prescription de calcul exhaustif O(n²). Les trois modèles (suppression, ancres, recherche) ont un invariant commun, sans être équivalents. Le signal pour TALE, si un apprentissage devient pertinent, devrait inclure la multiplicité des graines et les corrélations à plusieurs échelles, et être comparé à des règles déterministes et RLZ. Pas de nouveau code de production.
