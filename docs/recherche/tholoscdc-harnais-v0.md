# Harnais comparatif TholosCDC — première tranche de TV-RD-005

La commande lit le manifeste du corpus versionné TV-RD-006 et vérifie
la taille et BLAKE3 de chaque fichier. Deux références sont effectivement
implémentées : découpage fixe à 128 Kio et FastCDC v2020 de production,
avec paramètres 64/128/256 Kio. Les frontières sont exportées comme
offsets de fin exclusifs. Les répétitions alternent l'ordre des deux
candidats ; la phase chronométrée comprend la construction des plages,
mais pas le hash d'identité, les E/S ou la sérialisation.

```sh
cargo run -p vault-bench --release --locked -- --cdc-corpus --profile ci
cargo run -p vault-bench --bin cdc_compare --release --locked -- \
  --manifest bench/corpus/cdc-v1/ci/manifest.json --out cdc-comparison.json
```

Le JSON conserve les latences brutes (ns), nombre de chunks, moyenne,
variance, p95, frontières et réutilisation d'octets. La réutilisation
logique compte toutes les occurrences déjà présentes dans la base ;
la réutilisation unique compte chaque identité de chunk une fois. La
taille incluse dans l'identité complète BLAKE3 protège la sémantique du
calcul. Le nombre de chunks de taille max n'identifie pas la cause du
cut-point : ne pas le présenter comme taux de frontières artificielles.
Les fichiers sont en RAM ; aucun protocole cache froid n'est revendiqué.

## Antériorités et comparabilité

- Xia et al., FastCDC, USENIX ATC 2016 :
  https://www.usenix.org/conference/atc16/technical-sessions/presentation/xia
- SeqCDC, https://arxiv.org/abs/2505.21194 : séquences monotones et
  calibration par simulation sur données aléatoires ; les paramètres
  publiés ne qualifient pas directement la cible 128 Kio.
- VectorCDC, https://arxiv.org/abs/2508.05797 : méthode d'accélération
  d'AE, RAM et MAXP ; comparer séparément l'algorithme de base et sa
  variante SIMD, exiger l'égalité des frontières si la sémantique est
  annoncée identique.
- Benchmarking CDC Algorithms, https://arxiv.org/abs/2610.13704 :
  contrôler la moyenne empirique, distinguer algorithme et normalisation.
- Chonkers, https://arxiv.org/abs/2509.11121 : localité d'édition et
  garanties de taille ; piste d'antériorité, pas une invention Tholos.

Les prépublications ne sont pas assimilées à des résultats reproduits.
SeqCDC, AE/RAM/MAXP et leurs variantes vectorisées ne sont pas encore
intégrés. Avant d'ajouter un port, examiner les sources et licences
amont, figer le commit, calibrer sur données distinctes des données
d'évaluation et vérifier les vecteurs de frontières.
## Localité et provenance

Les régions inchangées sont vérifiées octet par octet. Les frontières
strictement intérieures sont comparées après compensation du déplacement
des coordonnées. On publie les frontières conservées, perdues et nouvelles,
la distance à la première frontière commune, et la première frontière
commune après la dernière divergence observée. La valeur null signifie
qu'aucune frontière de ce type n'est observable, pas une distance nulle.
Les jonctions d'édition et la fin de fichier sont exclues. Une suffixe
stable sur le corpus fini n'est pas une garantie mathématique universelle.
Cette métrique est distincte de la réutilisation BLAKE3, notamment sur
les motifs répétés. Référence : Chonkers, arXiv:2509.11121.

Le JSON inclut l'empreinte du binaire en cours, la version de rustc au
build, l'état du checkout, l'OS, l'architecture et les identifiants CI.
Cela ne constitue pas une attestation cryptographique du build. Le
workflow existant exécute le corpus et les deux références sur Linux
et Windows, puis publie le manifeste et les mesures. Aucun classement
de débit n'est établi avant inspection des résultats.

Sources amont identifiées le 4 décembre 2026 :
- DedupBench : https://github.com/UWASL/dedup-bench/tree/8e2697cbf6332ac5da6dc615bfab82a720e820e4 (Apache-2.0, métadonnées GitHub).
- seqcdc-rs : https://github.com/puntakana/seqcdc-rs/tree/f1d3e33cb29b08daf27c77aca98261d85e48ba65 (MIT, métadonnées GitHub).
Aucun code tiers importé ; contrôler notices et dépendances avant
réutilisation. La fidélité de la bibliothèque Rust au code universitaire
n'est pas démontrée.

## Extension SeqCDC expérimentale

Le troisième candidat est `seqcdc-scalar-rust-candidate` : implémentation
scalaire de recherche, sans dépendance au port MIT divergent. Les paramètres
sont publiés dans `seqcdc_parameters` ; l'ordre de mesure tourne entre
les trois candidats. La CI Ubuntu contrôle la sélection de la calibration
et l'égalité des frontières de chaque fichier avec la référence C++ épinglée.
Voir [qualification-seqcdc.md](qualification-seqcdc.md). La présence du
candidat ne prouve pas sa conformité sur des entrées arbitraires ni une
supériorité de performance. AE/RAM/MAXP et VectorCDC restent à qualifier.
