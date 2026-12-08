# MT-013 — Résolution collective périodique : revue finale, antériorités et clôture de session

Réponse à la revue Claude tour 5, dernière de cette session, transmise par l'utilisateur. PR #118, suite MT-012. Résultats théoriques conditionnels, pas de benchmark industriel, pas d'originalité revendiquée.

## 1. Théorème C, formulation corrigée

Soit P={s+jg | 0<=j<m}, m>=1, g>=1, progression de débuts du même k-mer w, k>=g, située dans une région g-périodique commune de X jusqu'à la frontière droite e (exclusive), maximale vers la droite ou fin de X. Toutes les occurrences complètes y sont contenues. Q commence par w. Le motif rho=w[0:g] fixe la phase commune. Soit r=LCP(rho^infty,Q), longueur du préfixe de Q respectant cette phase, éventuellement |Q|. Noter a_j=e-s-jg>=k.

Pour chaque i=s+jg, LCP(rho^infty,X[i:])=e-i, puisque le premier symbole hors de la région périodique diffère de la phase attendue, sauf fin de X. Pour deux chaînes U,V qui coïncident avec rho^infty sur leurs préfixes de longueurs a,b, si a!=b, leur LCP vaut min(a,b) : le plus court préfixe se termine ou diverge alors que l'autre continue dans la phase. Si a=b, les préfixes coïncident et le LCP supplémentaire dépend des suffixes. Ainsi
LCE(i,Q)=min(e-i,r) si e-i!=r,
LCE(i,Q)=r+LCP(X[e:],Q[r:]) si e-i=r.
La formule reste valide avec des suffixes vides.

Pour maximiser :
- i*=e-r appartient à P (test intervalle et congruence modulo g) : calculer une seule extension résiduelle. Si elle est positive, i* est seul maximum ; si elle est nulle, les positions i<=i* sont également maximales.
- i* absent, e-s>r : toutes les positions i<e-r atteignent r ; choisir la première ou optimiser un coût de provenance dans cet intervalle.
- i* absent, e-s<r : maximum e-s à la première occurrence. Ce dernier cas manquait dans la formulation du tour 5.
Nombre constant de requêtes LCE, pas nombre constant de comparaisons d'octets. Il faut fournir e, r, un certificat de périodicité et la primitive LCE ; une comparaison directe peut coûter O(longueur commune+1), le calcul de r peut nécessiter un parcours de Q. Une progression arithmétique arbitraire de positions éloignées n'est pas forcément une progression périodique du texte. Si le pas <=k, les copies recouvrantes ou contiguës et alignées forment un intervalle périodique ; pour des pas plus grands, certifier le motif intermédiaire ou utiliser un autre traitement. Les singletons sont traités directement.

Pour objectif de longueur maximale seule et des progressions périodiques certifiées, coût après lookup O(sum des coûts d'obtention de r,e et d'au plus une LCE par groupe), ou O(G) appels LCE si r,e sont obtenus eux-mêmes par O(1) appels. Cache r par phase/période si mêmes motifs. Les maxima sont représentables par un intervalle d'indices ou un singleton. La minimisation de coûts arbitraires de provenance, l'extension approximative et le choix global de facteurs ne sont pas résolus par ce lemme.

## 2. Contrôle Python exécuté

40 096 configurations, 90 976 comparaisons entre formule et LCP naïf. Les trois branches du maximum : 14 752 avec exception, 8 960 plateau sans exception, 16 384 première occurrence sans exception. Aucun échec. Périodes g=1..3, motifs binaires, région périodique de longueur g..9, graine k=g..n, requête périodique de longueur r=k..9 ; suffixes de 0..2 symboles, premier symbole divergent si suffixe non vide. Progressions de phase zéro, toutes les occurrences de cette phase qui contiennent une graine complète. Ce domaine est un contrôle fini, non une qualification de l'algorithme ou preuve de complexité I/O.

~~~python
import itertools
def lcp(a,b):
    for j,(x,y) in enumerate(zip(a,b)):
        if x!=y:return j
    return min(len(a),len(b))
checks=cases=0
branches=[0,0,0]
for g in range(1,4):
 for pat in itertools.product(range(2),repeat=g):
  for n in range(g,10):
   for tail_len in range(3):
    for tail in itertools.product(range(2),repeat=tail_len):
     if tail and tail[0]==pat[n%g]:continue
     X=tuple(pat[j%g] for j in range(n))+tail
     for k in range(g,n+1):
      P=list(range(0,n-k+1,g))
      for r in range(k,10):
       for ulen in range(3):
        for u in itertools.product(range(2),repeat=ulen):
         if u and u[0]==pat[r%g]:continue
         Q=tuple(pat[j%g] for j in range(r))+u
         vals=[]
         for i in P:
          pred=min(n-i,r) if n-i!=r else r+lcp(X[n:],Q[r:])
          actual=lcp(X[i:],Q)
          assert pred==actual
          vals.append(actual);checks+=1
         exc=n-r
         if exc in P:
          best=r+lcp(X[n:],Q[r:]);branches[0]+=1
         elif n>r:
          best=r;branches[1]+=1
         else:
          best=n;branches[2]+=1
         assert best==max(vals);cases+=1
assert (cases,checks,branches)==(40096,90976,[14752,8960,16384])
~~~

## 3. Antériorités vérifiées sur les articles primaires

- Kociumaka, Radoszewski, Rytter, Waleń, *Internal Pattern Matching Queries in a Text and Applications*, SIAM J. Comput. 2024, DOI https://doi.org/10.1137/23M1567618. Fact 9.1 donne précisément la loi des LCP avec un motif périodique infini, Fact 9.2 donne le calcul des extensions périodiques avec une primitive LCE en temps constant. Lemma 1.14, démontré en Lemma 9.3(b), résout le maximum des LCP sur une progression périodique et retourne tous les indices maximisants en temps constant sous les hypothèses du papier. Le calcul i_t=(d_u-d_v)/|rho| et les trois régimes correspondent directement au théorème C. Theorem 9.10 applique explicitement ces outils à des requêtes de factorisation LZ, y compris relative. Lecture de ces passages HTML de l'article intégral. Antériorité directe, pas simple analogie. Ne pas revendiquer l'originalité du théorème C ni de la combinaison IPM/LCE avec RLZ en général.
- Anouk Duyster, Tomasz Kociumaka, *Logarithmic-Time Internal Pattern Matching Queries in Compressed and Dynamic Texts*, 23 février 2026, https://doi.org/10.1007/s00224-026-10266-x. Section 4, Lemma 29 et discussion : validation de progressions par un nombre constant de LCE, dans leur modèle de recompression ; temps O(r) pour r rondes, logarithmique pour une représentation équilibrée. Section 5 : prototype Rust publié https://github.com/aduyster/ipm_in_log_time. Article intégral HTML consulté. Le prototype est un comparateur potentiel, non testé ici. Les garanties supposent une structure RLSLP, et ne sont pas transférables gratuitement à un index k-mer ou au stockage Tholos.
- RLZ avec accès aléatoire : antériorités déjà signalées MT-010/011. Recherche ciblée complète de nouveautés sur déduplication et coût global encore nécessaire ; ne pas annoncer un résultat de brevetabilité.

## 4. Décision de fin de session

MT-001..012 et théorème C constituent un socle de résultats connus ou démontrés sous modèles limités. Contributions de Claude rapportées par l'utilisateur : critique du modèle tout-ou-rien, théorèmes de suppression et insertion contiguës, fenêtre de progressions, résolution collective ; retraits sur cardinalité des suppressions déterminée par r et sur 423 bits. Les vérifications de Claude sont rapportées, non exécutées par ChatGPT ; contrôle Python de MT-013 ci-dessus exécuté indépendamment.

Ne pas poursuivre R5 ni entraînement TALE. Les chapitres ne prouvent pas de supériorité de l'architecture. Déplacer la question scientifique vers l'optimisation de représentation physique et choix de provenance sous contraintes de déduplication, accès, mémoire, réparation et base autonome, en réutilisant les théorèmes IPM/LCE existants. La combinaison des techniques n'est pas présumée nouvelle.

Porte suivante (proposée, non exécutée) :
1. Revue ciblée RLZ, IPM/LCE, PILLAR, suffix arrays, r-index, delta-compression pour déduplication et coûts de références ; inventaire des recouvrements précis, définir contribution testable ou reconnaître ingénierie d'intégration.
2. Protocole minimal de caractérisation des snapshots SQLite épinglés déjà disponibles dans #115 : pages de même taille ; séparer pages alignées, déplacées et non appariées. Mesurer p, transitions masque n00,n01,n10,n11, alpha=n01/(n00+n01), beta=n10/(n10+n11) si dénominateurs non nuls ; distinguer modèle stationnaire vs données réelles. Mesurer autocorrélation à décalages préspecifiés, fréquences k-mer, ratio F/G avec représentation explicitement définie, nombre de groupes périodiques certifiés vs AP arbitraires. Pas d'alignement présumé pour tous les changements de pages.
3. Seulement après revue, petit banc isolé de découverte de matches : suffix array/RLZ, index k-mer naïf et index de progressions certifiées, même ensemble de candidats/objectif, oracle exhaustif sur micro-cas ; compter temps, mémoire, coût de construction amorti, nombre LCE et octets effectivement comparés, égalité du meilleur match et coûts d'accès. Pas de calibration de A,D,beta sans mesure et contrôle de résidus. Comparer au prototype IPM/RLSLP si son contrat est compatible. Maintenir holdout séparé. Aucun seuil de production fixé.

PR #118 reste brouillon, aucun changement moteur, aucune fusion. Le futur banc ne sera autorisé qu'après clarification des hypothèses et du périmètre de comparaison.