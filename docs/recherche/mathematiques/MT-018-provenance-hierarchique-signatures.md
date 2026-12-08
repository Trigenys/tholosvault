# MT-018 — Provenance par groupes et signatures : rapprochement des bornes espace–localité

Réponse à la revue Claude de MT-017. Date 2026-12-08. PR #118, suite MT-015/017. Théorèmes et constructions dans le modèle à dictionnaire gratuit, δ=0 sauf rappel explicite. Aucune modification du moteur, aucune expérience industrielle, aucune revendication de nouveauté certifiée.

## 1. Quantification des bornes de MT-017
L'événement de comptage de MT-017.3 est universel sur toutes les fonctions E_w:[A]->{mots binaires de longueur <=s} union {LONG}, et toutes les familles d'arbres partiels (par coordonnée et longueur). Pour D hors de cet événement exceptionnel, fixer n'importe quel w, définir E_w par l'encodeur réel appliqué à D_z+w ; relabeller les feuilles a en a-w_i dans l'arbre de la coordonnée i, conserver bottom. La famille relabellée appartient à la famille universelle déjà comptée. Ainsi la propriété est vraie simultanément pour tout w et l'on peut moyenner sur W indépendant de Z. Il ne faut pas fournir w au décodeur réel : la soustraction est une transformation mathématique des arbres pour la preuve. Pas de nouvelle union sur les q^L bruits, pas de perte de confiance. La correction Fubini/Markov de Claude serait valide (mais plus faible) pour un événement de comptage seulement ponctuel en w. Il faut distinguer P_D(for all w, for all codes, propriété) et for all w, P_D(...). Le texte MT-017 établit la première par universalité sur E et arbres.

Même raisonnement pour un motif d'effacement fixé pour toutes les entrées, éventuellement choisi avec D : le mot survivant de s-f bits est une fonction arbitraire E' de z, et les décodeurs associés appartiennent aux familles déjà comptées. L'événement est uniforme sur E', pas de facteur C(s,f) supplémentaire. Pour une garantie contre tous les f effacements, il suffit d'exiger la propriété pour un masque fixe. Ne pas appliquer sans précaution à un masque dépendant de l'entrée z et dont l'identité transmet gratuitement de l'information sur z ; cela devient un autre modèle de side information.

Accepter la restriction de régime pour MT-017.3 : le minorant est informatif seulement quand il existe un plafond s et un seuil r tels que Rbits/(s+1)+eta_var<1. Faible taux entropique de bruit peut aider, mais ne suffit pas à lui seul si log A, L ou index empêchent l'inégalité. Ne pas affirmer que δ≈10^-4 est un fait mesuré sur TholosVault : c'est un paramètre illustratif de MT-001/002, à caractériser sur les corpus.

## 2. Antériorités : distinguer les modèles
Viola, Bit-Probe Lower Bounds for Succinct Data Structures, STOC 2009, version 23 août 2010 et SIAM J. Comput. 2012, https://doi.org/10.1137/090766619 ; https://www.ccs.neu.edu/~viola/papers/triz.pdf. Texte PDF page 1, introduction et théorème 1.1 consultés ; tentative de capture de page échouée (URL inaccessible à la fonction screenshot). Théorème : pour représenter l'ensemble des n-trits, u >= n log2 3+n/2^(6d+22). Le texte indique une borne supérieure u <= n log2 3+n/2^Omega(d) par Patrascu, puis Dodis-Patrascu-Thorup. DPT, Changing Base without Losing Space, STOC 2010, https://cs.nyu.edu/~dodis/ps/prefix.pdf (notice/résumé, pas lecture intégrale). Pananjady/Courtade https://arxiv.org/abs/1504.02063 (résumé : séquences binaires parcimonieuses, longueur variable, localité). Ces travaux portent sur familles structurées, par exemple tous les 3^n mots, et non une famille arbitraire de A lignes de longueur L avec dictionnaire public gratuit. Ne pas identifier n à A ni importer A/2^Theta(d) comme loi de redondance. Aucune recherche d'antériorité exhaustive ; la construction ci-dessous peut être apparentée à des techniques de tables de vérité, partitionnement de fonctions ou data structures statiques. Pas d'affirmation d'originalité.

## 3. Construction exacte pour tout dictionnaire
Hypothèses : D matrice A x L à symboles dans [q], q>=2 ; encoder une ligne (δ=0), décodeur connaît D, A,L, paramètres de construction ; seuls bits propres au bloc sont sondés. Toute information dérivée de D est calculable gratuitement dans ce modèle, sans coût temporel ou mémoire compté. Poser b=ceil(log2 q), s0=ceil(log2 A), A>=2. Encoder un symbole par son entier b-bits.

Choisir taille de groupe entière 1<=g<=A. Partition fixe des indices z en groupes consécutifs de taille au plus g, G=ceil(A/g). h=ceil(log2 G). Pour chaque groupe U de taille g'<=g, pour chaque colonne i et chaque plan binaire v, construire le vecteur de vérité p dans {0,1}^g' des bits de cette colonne sur les lignes du groupe. Normaliser p en p XOR p[0] (complement si p[0]=1). Les deux constantes correspondent à la signature normalisée nulle et sont gratuitement récupérables via D. Toute signature non nulle a premier bit 0 ; il existe exactement 2^(g'-1)-1 classes possibles. Regrouper les plans de colonnes ayant la même signature normalisée, choisir un ordre canonique des signatures, par exemple première apparition en parcourant (i,v). Noter K_U leur nombre et K=max_U K_U. Alors K<=min(L b,2^(g-1)-1).

Encoder z : écrire h bits de numéro du groupe, puis K_U bits de valeurs de signatures à sa ligne locale ; compléter à K par des zéros (longueur fixe). Pour interroger i : lire h bits du groupe ; pour chaque v, déterminer la signature de (i,v) et son bit de complément à partir de D, lire un bit de signature si non constante, XOR avec le complément ; si constante, répondre directement avec le bit connu. Recomposer le symbole. Identité par construction, même si deux lignes distinctes ont la même représentation. Les signatures sont des fonctions des lignes locales, pas des hashes probabilistes. Aucun besoin de retrouver l'identité locale. Au pire, lire h+b bits, moins si constantes ou signatures partagées entre plans. Code h+K bits ; pad jusqu'au budget si besoin, padding ignoré. Ainsi
s_constr <= h+min(L b,2^(g-1)-1),
d_constr <= h+b.
Concurrents : provenance brute (s0,s0) ; stockage direct (L b,b). Pour g=1, h=s0 et K=0, coût exact d=s0, non s0+b. Pour A non puissance de 2, les groupes incomplets et indices inutilisés ne posent pas de difficulté. Le décodeur n'a besoin que des sorties exactes sur les codewords réellement encodés.

## 4. Borne supérieure pour un budget s=s0+t et rapprochement
Pour t entier >=0, choisir g=min(A, floor(log2(t+1))+1). Alors 2^(g-1)-1<=t et h<=s0, donc la construction utilise <=s0+t bits. On peut aussi chercher exactement tous les g admissibles à partir de h+min(Lb,2^(g-1)-1)<=s. Pour le minorant, MT-017 donne, pour κ>0 et T=[A(log2 q-s/L)-κ/L]/log2(sq)>0, d_opt>log2 T avec probabilité >=1-2^-κ, interprété à l'arrondi entier et tronqué par d>=0.

Définir d_opt(D;s) comme plus petite profondeur pire cas pour encoder les lignes D dans au plus s bits fixes (padding autorisé), D connu. Théorème asymptotique restreint :
q fixé, 0<ε<1 fixé, γ>0 fixé, A->inf, s>=s0, t>=s0^γ, s<=(1-ε)L log2 q, et κ<=ε A L log2 q/2. Alors, avec probabilité >=1-2^-κ,
d_opt(D;s)=max(0,log2 A-log2 log2 s)+O_{q,ε,γ}(1).
Preuve inf : T>= A ε log2 q/[2 log2(sq)]. Donc d_opt>log2 A-log2 log2(sq)+log2(ε log2 q/2). Pour q fixe, log2 log2(sq)=log2 log2 s+O_q(1), et d_opt>=0.
Preuve sup : si t>=s0, s<=2t donc log2(t+1)>=log2 s-1. Sinon t>=s0^γ et s<=2s0, donc log2(t+1)>=γ log2 s0>=γ(log2 s-1). Dans les deux cas, log2(t+1) est comparable à log2 s à constantes dépendant de γ. Ainsi g est comparable à min(A,log2 s), avec constants. h=ceil(log2 ceil(A/g))=ceil(log2(A/g)), <=log2(A/g)+1. Si g=A, h=0. Par la construction, d_opt<=min(s0,h+b)<=max(0,log2 A-log2 log2 s)+O_{q,γ}(1). Les deux bornes concordent à une constante ADDITIVE sur d, pas à une constante multiplicative sur la redondance. Cette loi ne couvre ni t=0, ni t sous-polynomial en s0, ni s proche du brut, ni δ>0, ni coût du dictionnaire. Si γ>1 le cas t<s0 est impossible, sans conséquence.

Lecture inverse : sous marge de compression ε, la borne de MT-017 implique log2(sq)>[A(log2 q-s/L)-κ/L]/2^d (hors événement rare), donc log2 s >= c A/2^d-O_q(1) pour c fixé positif. Construction pour d>=b : prendre au plus 2^(d-b) groupes, g=ceil(A/2^(d-b)), tronquer g à [1,A] et utiliser h<=d-b. Coût <=h+min(Lb,2^(g-1)-1). Plus l'ID est court, plus le nombre de signatures potentielles croît exponentiellement en nombre de lignes restantes. En régime fortement compressé, la loi pertinente est une dépendance exponentielle de l'espace en A/2^d, et non une redondance additive A/2^Theta(d). Ne pas prétendre avoir caractérisé s_opt à un facteur constant : une constante additive en d peut correspondre à un changement de facteur dans l'exposant de s.

## 5. Résultat exact au bord d=1, alphabet binaire
Soit C(D) nombre de colonnes non constantes distinctes modulo complément dans D. Tout décodeur d<=1 pour une colonne donnée est soit constant (pas de sondage), soit lit un seul bit du code du bloc et applique une fonction booléenne de ce bit. Si non constant, les deux sorties sont l'identité ou le complément. Ainsi chaque bit de représentation induit au plus une classe de colonnes modulo complément. Donc s>=C(D). Réciproquement écrire un bit par classe, choisir une signature canonique et inverser si besoin ; constantes gratuites. D'où s_opt(D;d<=1)=C(D) exactement. Aucun besoin d'injection en cas de lignes égales. Code de longueur zéro autorisé pour dictionnaire toutes colonnes constantes.
Pour D iid binaire uniforme, les Cmax=2^(A-1)-1 classes non constantes ont chacune probabilité 2^(1-A) par colonne, colonnes indépendantes. Par linéarité d'espérance, E C(D)=Cmax[1-(1-2^(1-A))^L]. Borne union : probabilité d'une colonne constante ou d'une paire de colonnes égales modulo complément <= [L+C(L,2)]2^(1-A). Hors événement, s_opt=L pour d<=1. Cela montre pourquoi une loi universelle tirée seulement de log A n'est pas adéquate. Une collision de signatures est une égalité de fonctions sur les lignes, pas un hash.

## 6. Calculs et tests exécutés (Python, 2026-12-08)
A=2^20,L=4096,κ=40. Bornes inférieures de MT-017 et supérieures de la construction, en comparant également la provenance brute ; budget s, groupe g déterminé par t. Pour q=256 :
s=20,g=1,h=20,inf=20,sup=20 ; s=128,g=7,h=18,inf=20,sup=20 ; s=4096,g=12,h=17,inf=19,sup=20 ; s=16384,g=14,h=17,inf=18,sup=20. Aucun gain prouvé par la construction sur cet exemple octet : le coût b=8 domine la réduction du préfixe. Les deux premières profondeurs sont donc optimales avec forte probabilité (sous les hypothèses du modèle).
Pour q=2 : s=20,g=1,h=20,inf=18,sup=20 ; s=128,g=7,h=18,inf=17,sup=19 (code <=81 bits) ; s=1024,g=10,h=17,inf=17,sup=18 (code <=528 bits) ; s=2048,g=11,h=17,inf=16,sup=18 (code <=1040 bits). Ce sont des budgets théoriques, pas des mesures sur de grands dictionnaires générés. Les niveaux de confiance valent pour chaque budget fixé, pas simultanément sans union.

Contrôle de la construction : Python, random.Random(921), A=2..17, L dans {1,3,7}, q dans {2,3,4,8}, g=1..A, un dictionnaire iid par configuration. 1824 configurations, 78496 restitutions de symboles, toutes exactes ; vérification K<=min(Lb,2^(g-1)-1). Contrôle exhaustif de l'optimum d<=1 : 512 matrices binaires 3x3 ; pour chacune s=0..3, énumérer toutes les fonctions E vers 2^s codes, vérifier si chaque colonne est une fonction constante ou un bit du code (éventuellement inversé). 2048 couples (D,s), accord exact avec s>=C(D). Pas un test de l'optimalité asymptotique, qui découle de la preuve.

Code de reproduction exécuté (formatage compact) :
~~~python
import math, random, itertools
A,L,q,K=2**20,4096,256,40
for q, budgets in [(256,(20,128,4096,16384)),(2,(20,128,1024,2048))]:
 b=(q-1).bit_length()
 for s in budgets:
  t=s-20;g=min(A,(t+1).bit_length());h=(math.ceil(A/g)-1).bit_length()
  lo=math.floor(math.log2((A*(math.log2(q)-s/L)-K/L)/math.log2(s*q)))+1
  print(q,s,g,h,lo,min(20,h+b),h+2**(g-1)-1)
rng=random.Random(921);tests=0;configs=0
for A in range(2,18):
 for L in (1,3,7):
  for q in (2,3,4,8):
   b=(q-1).bit_length()
   for g in range(1,A+1):
    D=[[rng.randrange(q) for _ in range(L)] for _ in range(A)]
    h=((A+g-1)//g-1).bit_length();groups=[]
    for i in range(0,A,g):
     rows=D[i:i+g];patterns={};mappings=[]
     for col in range(L):
      mm=[]
      for bit in range(b):
       v=tuple((row[col]>>bit)&1 for row in rows);flip=v[0]
       can=tuple(z^flip for z in v)
       if not any(can):mm.append((None,flip));continue
       if can not in patterns:patterns[can]=len(patterns)
       mm.append((patterns[can],flip))
      mappings.append(mm)
     groups.append((patterns,mappings))
    K=max(len(p) for p,_ in groups);assert K<=min(L*b,2**(g-1)-1)
    for z in range(A):
     u,j=divmod(z,g);p,m=groups[u];f=[0]*K
     for v,idx in p.items():f[idx]=v[j]
     code=tuple((u>>i)&1 for i in range(h))+tuple(f)
     uu=sum(code[i]<<i for i in range(h));assert uu==u
     for c in range(L):
      out=sum(((code[h+idx] if idx is not None else 0)^flip)<<bit
              for bit,(idx,flip) in enumerate(groups[uu][1][c]))
      assert out==D[z][c];tests+=1
    configs+=1
assert (configs,tests)==(1824,78496)
checks=0
for flat in itertools.product((0,1),repeat=9):
 cols=[tuple(flat[3*z+c] for z in range(3)) for c in range(3)]
 patterns={tuple(x^col[0] for x in col) for col in cols if len(set(col))>1}
 for s in range(4):
  found=False
  for e in itertools.product(range(2**s),repeat=3):
   fs={tuple((v>>j)&1 for v in e) for j in range(s)}
   fs|={tuple(1-x for x in v) for v in list(fs)}
   fs|={(0,)*3,(1,)*3}
   if all(col in fs for col in cols):found=True;break
  assert found==(s>=len(patterns));checks+=1
assert checks==2048
~~~

## 7. Limites et suite scientifique
La caractérisation additive porte sur la profondeur pire cas d'un dictionnaire aléatoire à alphabet FIXÉ, code de longueur fixe, δ=0, modèle séparable, dictionnaire et calcul gratuits, marge constante de compression et t>=s0^γ. Ne pas la revendiquer pour les sources à mémoire en général. L'accès au dictionnaire et aux tables de signatures peut coûter O(g) lectures par plan de bits si calcul à la volée (et davantage pour retrouver son rang canonique), ou beaucoup de mémoire s'ils sont pré-calculés. Pré-calcul par groupe potentiellement O(G L b) entrées de mapping, chacune contenant index et complément ; ne pas compter cela comme gratuit dans TholosVault. Le décodeur abstrait peut prendre un temps arbitraire. Ce modèle est un point de départ pour la théorie, pas une architecture de production recommandée.

Ouverts : cas t=0 et t sous-polynomial, borne moyenne serrée, δ>0 (composer avec résidu local adressable, comptabiliser exactement la longueur du code et les index, protéger groupe et signatures), dictionnaire structuré et non gratuit, réparation et provenance. En particulier, le fait que h bits de groupe permettent d'accéder à une famille de signatures ne rend pas automatiquement ces métadonnées moins critiques. Ne pas prétendre avoir atteint des constantes près sur s ou sur le coût I/O. Soumettre à revue Claude, approfondir l'antériorité des constructions par signatures et le modèle avec dictionnaire compté. PR #118 reste en brouillon.