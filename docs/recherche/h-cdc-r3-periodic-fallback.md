# H-CDC-R3 — repli périodique local

## État de R1 au 6 décembre 2026

CI 47630781710 : benchmarks Linux et Windows réussis, 32 tests
Python par OS, 42 agrégats, équivalence scalaire/accéléré sur les
56 fichiers. Deux jobs Rust bloqués uniquement par rustfmt à ce
stade ; correction de la ligne signalée dans a5be02c. Nouvelle CI
47631946764 à vérifier. R1 accéléré dépasse FastCDC sur six catégories
sur les deux runners, mais les tailles moyennes diffèrent. Débits
Windows (FastCDC/R1 accéléré en Mio/s) : constant 3114,54/4011,43 ;
low4 3835,64/3688,17 ; mixed 3261,31/4049,61 ; period17
3113,81/4075,19 ; period4096 3096,81/4142,72 ; random
3919,65/6612,12 ; zero 3115,63/4004,61. Débits de découpage en
mémoire, pas de pack complet. CI partagée, pas d'affinité CPU.
Les tests différentiels Rust complets n'ont pas encore passé le
gate rustfmt/clippy/tests sur cette révision.

## Candidat R3

Conserver le score, le seuil 50535, la première ancre primaire,
la taille min et le plafond de R1. Uniquement lorsqu'il n'existe
aucune ancre sous seuil avant max et qu'il reste plus de max octets,
examiner les 8192 derniers octets de la fenêtre admissible.
Chercher une répétition du premier motif de huit octets aux
décalages 1..4096 ; au maximum huit candidats vérifiés par
comparaison exacte de sample[p..] à sample[..8192-p].
Si une période est trouvée, rotation minimale lexicographique
du motif (Booth), puis couper à la dernière position <=max
où cette phase commence, à condition de respecter min.
Sinon, repli R1 inchangé. Pas de preuve que le reste du chunk
soit périodique. Une rotation minimale ne garantit ni localité
absolue ni taille empirique égale. La limite de huit essais peut
manquer de véritables périodes. Le score de sélection n'est
pas une identité ; BLAKE3 reste inchangé.

Complexité du nouveau test bornée par les constantes du profil :
scan 8192, au plus 8 comparaisons de 8192 octets, rotation O(p),
espace auxiliaire constant hors résultat. Pas d'appel si ancre
primaire trouvée. Dans les chemins scalaire et AVX2, paramètres
const génériques, sémantique R1 préservée.

## Exécution locale Python/NumPy 2.3.5

Le pilote reproduit Xorshift et les éditions de cdc_corpus.rs,
vérifie la valeur dorée, utilise SHA256+longueur pour la
réutilisation exacte. Sept catégories, graines 11/23, fichiers
1 Mio, insertion/suppression/déplacement : 42 transitions
par variante. R1 reproduit les agrégats de réutilisation et de
moyenne de la CI à l'arrondi affiché. Comparaison phase (R3),
cible alignée et max. R3 est sélectionné sur ces données ; second
lot sur graines 61141/61142/61143, 2 Mio, ajout substitution :
84 transitions par variante. Les graines de second lot n'ont pas
servi à choisir le score ou le seuil de R1. Ne pas considérer
ce second lot comme test final indépendant si de futures variantes
sont choisies en fonction de lui.

| Corpus | R1 CI % | R3 CI % | R1 second lot % | R3 second lot % |
|---|---:|---:|---:|---:|
| zero | 79,167 | 83,333 | 84,375 | 90,625 |
| constant | 75,000 | 83,333 | 84,375 | 90,625 |
| period17 | 45,832 | 49,999 | 71,874 | 78,124 |
| period4096 | 66,544 | 66,504 | 84,330 | 84,330 |
| low4 | 68,681 | 68,681 | 85,980 | 85,980 |
| random | 82,229 | 82,229 | 91,410 | 91,410 |
| mixed | 73,121 | 73,121 | 89,280 | 89,280 |

Tailles moyennes de base égales entre R1 et R3 dans les deux lots
pour chaque catégorie (à l'arrondi du rapport). Les variantes de
repli à la taille cible changent fortement les moyennes sur les
régions périodiques ; ne pas sélectionner uniquement sur reuse.
La variante phase régresse légèrement sur p4096 dans CI (0,04 pt),
et augmente les frontières perdues p17 de 17 à 18 malgré le gain
de réutilisation ; ne pas confondre réutilisation et localité.
Sur second lot, p17 frontières perdues 72 -> 54 ; constantes 57 -> 42.
Faible diversité non corrigée. Pas de comparaison FastCDC locale
ni mesure du coût Rust de R3. La rotation minimale du pilote
a aussi été vérifiée contre oracle exhaustif sur 88572 mots
ternaires de longueur 1..10.

## Qualification

Nouveau R3 scalaire et accéléré, 8 algorithmes dans le rapport
--ranked, égalité obligatoire des deux implémentations de chaque
candidat. Tests unitaires de période exacte, plafond, phase,
absence de période, repli et couverture. CI Rust à vérifier.
Branche empilée sur R1 ; ne pas fusionner avant R1 et CI verte.
Aucun changement de production. Prochain : calibrer/contrôler
les tailles empiriques face à FastCDC, corriger low4, qualifier
le traitement en flux à mémoire bornée. Aucun gain universel
revendiqué.

Reproduction : python bench/tools/periodic_r3_probe.py --holdout (NumPy). Cas adversarial p4096 à nombreux préfixes identiques : la limite de huit essais manque le motif ; test explicitant ce résultat négatif. La version Rust est à qualifier, le pilote local ne mesure pas son débit.
