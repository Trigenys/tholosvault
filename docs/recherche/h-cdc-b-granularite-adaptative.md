# H-CDC-B — granularité de réutilisation à deux niveaux

## Hypothèse réfutable

Conserver le découpage FastCDC de production et son identité BLAKE3
comme niveau logique stable. Dans un transfert de version, pour chaque
chunk logique absent de la base, choisir entre la transmission de la
trame entière et une recette de sous-chunks vérifiables. Les sous-chunks
sont déterministes, obtenus par FastCDC à 8/16/32 Kio à l'intérieur
de chaque parent. Un index de base pointe vers des octets de parents
existants ; il ne stocke pas une seconde copie du contenu. Le choix
est fondé sur la charge, et n'entre jamais dans le calcul de l'identité
logique. Un récepteur éventuel reconstituerait puis vérifierait le
BLAKE3 du parent avant admission. Cette PR est un modèle expérimental,
pas un protocole réseau, un moteur de réparation ou un nouveau format.

Complément de H-CDC-A (#83) : ne pas regrouper les trames physiques,
ne pas modifier les profils/identités en cours de qualification #89.
Les approches de découpage à plusieurs niveaux existent déjà :
[Chonkers (2025)](https://arxiv.org/abs/2509.11121) établit des
garanties de localité et présente une structure hiérarchique ;
[Sparse Indexing (FAST 2009)](https://www.usenix.org/legacy/event/fast09/tech/full_papers/lillibridge/lillibridge.pdf)
traite la déduplication segmentée et l'indexation. La contribution
à explorer ici est la décision de réutilisation d'une granularité
auxiliaire selon le coût d'un transfert TholosVault, non la revendication
d'avoir inventé le découpage hiérarchique.

## Protocole initial, coûts explicitement modélisés

Les 42 transitions du corpus CI (14 cas x 3 modifications)
comparent le transfert des chunks grossiers manquants uniques
au choix entier/recette, sur trois tailles fines. Zstd niveau 3
compresse réellement chaque unité manquante. Les coûts réseau
incluent des hypothèses de 48 octets par trame/recette et 36 par
référence de sous-chunk. Les parents lus sont comptés une fois
par recette ; pas de cache inter-recette ni de réutilisation des
nouveaux sous-chunks. La compression de la trame d'origine est
recalculée, pas lue dans une archive existante. J = octets réseau +
w * octets clairs de parents lus, avec w = 0, 1/8, 1.
Le coût fixe modélisé de l'index (48 octets/entrée unique) est
présenté séparément, ainsi que le score net sur une seule mise à jour.
La sélection n'est jamais pire que le transfert entier sur J seul,
par construction : cette propriété n'est pas une preuve de gain.
Coûts de requêtes, CPU, RSS, persistance, construction et mise à jour
de l'index ne sont pas inclus dans J ; les compteurs d'octets scannés
et parents lus sont conservés pour une qualification future.
Les valeurs 48/36/48 ne sont pas des tailles de structures réelles.

## Critères d'arrêt prédéclarés

1. Identités et ordre des chunks de production inchangés ; comparaison
   des profils auxiliaires et vérification exacte des octets réutilisés.
2. Sur un corpus d'évaluation réaliste distinct, gain net positif
   après coût d'index pour une charge de mises à jour spécifiée,
   face à FastCDC seul ET CDC fin global à taille comparable.
3. Aucun gain déclaré sur le score choisi si le coût complet mesuré
   (CPU, RSS, requêtes, latence, stockage, transfert) le contredit.
4. Si aucun point Pareto utile ne survit aux mesures, documenter la
   réfutation ; aucune intégration production.

La référence CDC fin global est également mesurée avec les mêmes profils :
trames uniques manquantes, index et nombre de références logiques.
Elle ne conserve pas les identités grossières et ne constitue pas un
remplacement compatible. Comparer les coûts auxiliaires séparément,
car les coûts de manifeste sont différents. La première tranche produit
des observations sur corpus synthétique, sans exécution réseau. Il faut
ensuite ajouter des workloads réels, la reconstruction complète
et mesure des ressources, puis choisir un profil sans régler les seuils
sur les mêmes données d'évaluation. Aucun chiffre de gain avant CI.
