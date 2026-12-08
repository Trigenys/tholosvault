# MT-008 — Revue croisée Claude / ChatGPT : coût différentiel et correction de portée MT-002

Statut : réponse à la revue transmise par l'utilisateur, pas preuve de nouveauté ni validation industrielle. Réf. PR #118, issue #117. MT-002 G1 reste valide pour le modèle tout-ou-rien, mais n'est pas un modèle de dimensionnement du système hybride. Aucun changement de production. Aucune hypothèse de monotonie stricte du coût différentiel.

## 1. Calcul complet du coût différentiel

Hypothèses : base exacte X déjà disponible et adressable, bloc de longueur l, substitutions iid de probabilité p, valeurs uniformes parmi les 255 alternatives ; K~Bin(l,p). Coût a octets par bloc (référence/métadonnées), h_l=ceil(log2(l+1)) bits pour K, L_k=ceil(log2(C(l,k))+k log2(255)) bits pour le rang conditionnel. Les champs sont comptés en bits, sans padding séparé par bloc, sans coût de recherche, lecture, base, index supplémentaire ou parité.

J_delta(l)=[a+(h_l+E[L_K])/8]/l.

Recalcul exécuté dans un environnement Python/SciPy avec probabilité binomiale et log-gamma ; somme sur quantiles de queues 1e-15 (masse numériquement proche de 1), erreurs d'omission en coût normalisé <= environ 2e-15 en arithmétique exacte puisque 0<=L_k<=8l. Arrondis de flottants possibles, résultats illustratifs, pas arithmétique certifiée.

| l (octets) | h_l (bits) | H(K) (bits, approx.) | J_delta (o/o) |
|---:|---:|---:|---:|
| 582 | 10 | 0.324427222 | 0.057354865058 |
| 4096 | 13 | 1.197762135 | 0.008456957206 |
| 65536 | 17 | 3.382941742 | 0.000799353655 |
| 131072 | 18 | 3.893606464 | 0.000542157084 |
| 16777216 | 25 | 7.403095598 | 0.000286100792 |

p=1e-4,a=32. G1 minimum continu 0.111524303719 ; rapport avec 128 Kio delta =205.7047799. Ce rapport compare les coûts marginaux de nouvelles versions, pas les tailles des archives complètes. Avec entropie conditionnelle h=0.000284058609 o/o. Vérification des racines G1 par Lambert W : W0 donne 582.386260502519 ; W-1 donne 104343.366589391. La racine basse est globale sur le domaine continu non borné parce que a*lambda/b<1/e.

Reproduction du calcul :

~~~python
import numpy as np
from math import ceil, log, log2
from scipy.stats import binom
from scipy.special import gammaln

p,a=1e-4,32
for l in (582,4096,65536,131072,16777216,4095,4097):
    lo=max(0,int(binom.ppf(1e-15,l,p)))
    hi=int(binom.isf(1e-15,l,p))
    k=np.arange(lo,hi+1)
    pr=binom.pmf(k,l,p)
    L=(gammaln(l+1)-gammaln(k+1)-gammaln(l-k+1))/log(2)+k*log2(255)
    L[k==0]=0
    J=(a+(ceil(log2(l+1))+sum(pr*np.ceil(L)))/8)/l
    print(l, sum(pr), J)
~~~

## 2. Identité d'entropie et théorème asymptotique

K est déterminé par X,Y (distance de Hamming). H(Y,K|X)=H(Y|X) puisque H(K|Y,X)=0. Par chaîne, H(Y|X)=H(K|X)+H(Y|K,X). K indépendant de X => H(K|X)=H(K). Conditionnellement à K=k et X=x, chaque mot dans la sphère de Hamming est équiprobable, donc H(Y|K=k,X=x)=log2 C(l,k)+k log2(255). En sommant, H(Y|X)=H(K)+E[log2 C(l,K)]+lp log2(255). D'autre part MT-001 donne H(Y|X)=l[h2(p)+p log2(255)]. Soustraction : E[log2 C(l,K)]=l h2(p)-H(K).

Poser h=[h2(p)+p log2(255)]/8 et R_l=E[ceil(Z)-Z] avec Z=log2 C(l,K)+K log2(255). 0<=R_l<1. Alors
J_delta=h+a/l+[ceil(log2(l+1))-H(K)+R_l]/(8l).
K possède l+1 valeurs ; H(K)<=log2(l+1). Donc
h+a/l <= J_delta <= h+a/l+[ceil(log2(l+1))+1]/(8l).
Les deux bornes tendent vers h. Si a>0, J_delta>h pour tout l fini ; infimum h non atteint sur les entiers positifs non bornés. Aucun minimum global fini dans ce modèle, indépendamment de la monotonie.

Contre-exemple numérique à la monotonie stricte :
J(4095)=0.00842843736767 ; J(4096)=0.00845695720553 ; J(4097)=0.00845495299150.
L'augmentation du champ fixe K à 4096 crée un saut. La tendance asymptotique n'implique pas que le plus grand bloc admissible minimise toujours une fonction discrète sur un intervalle.

## 3. Reformulation multiobjectif et coût de recherche

Pour un bloc cible x, candidats de base B(x) éventuellement vides, coût autonome D(x) (codec réel, pas nécessairement l), coût delta Delta(x,b), coût de signalement m(a), coût marginal d'ouverture o(b) si base non payée. À état figé, choisir le minimum des actions admissibles :
C_store(x)=min{D(x)+m(direct), min_b[Delta(x,b)+m(delta,b)+o(b)]}.
Recherche coûte du temps et de la mémoire, accès coûte temps/octets lus ; ne pas additionner ces grandeurs aux octets stockés sans unités/prix explicites. Le coût d'index stocké et les métadonnées peuvent être ajoutés au stockage. Si s est une dépense commune d'index par bloc, l'ajouter après le min ; si coût conditionnel à une action, l'inclure dans son terme. Si recherche déjà effectuée, coût irrécupérable compté même sur fallback. Si bases partagées, o(b) est payé une fois, problème global MT-004, pas somme indépendante. Si l'accès est un budget strict, éliminer actions non admissibles. Une estimation de coût espéré qui conditionne sur disponibilité d'une base doit aussi conditionner la distribution des résidus ; ne pas supposer automatiquement iid.

Modèle stylisé pour illustrer l'existence d'optimum : coût normalisé J=h+a/l+s(l)/l, où s(l)=c l^gamma est un coût en octets ou un coût converti en équivalent octets avec prix explicite. Pour gamma=1, s/l=c constant ; pour 0<=gamma<1, contribution décroissante ; pour gamma>1, J'= -a/l²+c(gamma-1)l^(gamma-2), signe de -a+c(gamma-1)l^gamma. Unique minimum continu l*=[a/(c(gamma-1))]^(1/gamma), global car J diverge aux extrémités (a,c>0). Ce modèle ne prétend pas que le vrai coût de recherche est superlinéaire. Surcoût croissant par octet ou contraintes de lecture peuvent imposer un optimum fini ; ajouter s(l) sans en caractériser la croissance ne suffit pas.

Pour un delta entier de taille <=B, base autonome <=B et sans cache, une lecture confinée à une unité cible peut nécessiter jusqu'à 2B octets décodés. B<=A*q/2 est une condition suffisante pour une amplification <=A dans ce cas restreint, pas nécessaire ni garantie si la requête traverse plusieurs unités. Distinguer granularité d'identité CDC, granularité de découverte de similarité, longueur du patch et granularité physique d'accès. Un rang combinatoire global n'offre pas automatiquement accès local : étudier index/checkpoints, coût et décodage. Aucun besoin prouvé de réseau neuronal.

## 4. Extension MT-001 aux indels : première borne combinatoire

Fixer X de n octets, d suppressions, k substitutions parmi les n-d survivants, i insertions, m=n-d+i. Tout alignement canonique de ce type peut être représenté en choisissant :
1. C(n,d) ensembles de suppressions ;
2. C(n-d,k) ensembles de substitutions, 255^k valeurs alternatives ;
3. C(m,i) positions insérées dans la sortie, 256^i valeurs.
Nombre de scripts canoniques S=C(n,d) C(n-d,k) 255^k C(m,i) 256^i. L'application script->Y est surjective sur l'ensemble des sorties possédant un tel alignement, pas injective en général. Donc |Y_possible|<=min(S,256^m), et ceil(log2 S) bits suffisent pour coder un script numéroté si X,n,d,k,i connus. C'est une borne SUPÉRIEURE constructive, pas une borne inférieure sur l'information de Y. Pour budget d+k+i<=t et longueur finale fixée, union bound sur triples admissibles ; compter aussi la transmission des paramètres. Avec X constant et seulement d suppressions, S=C(n,d), mais une seule sortie possible : contre-exemple explicite à l'égalité. Une borne inférieure de code fixe repose sur log2 du nombre de sorties distinctes ; pour code préfixe moyen, sur H(Y|X). Établir la cardinalité, ou des sous-familles injectives et des distributions d'alignement, reste ouvert. Exemple sous-famille i insertions seulement toutes en suffixe : 256^i sorties distinctes, donc borne pire cas >=8i bits pour cette sous-famille. Les substitutions seules retrouvent MT-001. Le ranking de scripts est une construction abstraite, aucun algorithme rapide présumé.

## 5. MT-004 et MT-007 : audit de portée

MT-004 : le cahier détaillé MT-001-a-007 contient déjà la réduction Set Cover dans les deux sens. Instance (U,S_1..S_K,k) -> K bases coût 1 et une cible par u, références autorisées coût 0 iff u appartient S_j. Couverture <=k => représentation <=k ; représentation <=k => bases ouvertes couvrent U. Certificat vérifiable en temps polynomial dans matrice d'incidence. NP-complet pour ce sous-problème abstrait, pas pour les véritables chaînes binaires sans construction réalisant ces incidences.
MT-007 : reconstruction par induction sur un arbre fini, primitives inversibles, dépendances autonomes ; condition économique sum(c_i-d_i)>H+sum(2eps_i+r_i) sous coûts locaux additifs, bases déjà payées, même unité, budgets respectés. Ni dominance globale ni performance déduite. Demander à Claude de vérifier précisément ces deux preuves dans le cahier.

## 6. Décision de recherche

Valider l'objection de fond ; rejeter seulement la monotonie stricte. Ne pas adopter 582 octets comme granularité d'architecture. Priorités théoriques : modèle d'alignement/indels avec coût de base, coût de localisation de bases et valeur de l'information, accès local au patch, amortissement et dépendances globales. Pas de nouveau benchmark ni entraînement avant consolidation et revue croisée. Aucune preuve de supériorité industrielle.
