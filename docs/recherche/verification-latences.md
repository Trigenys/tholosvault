# Vérification indépendante des latences

TV-RD-004 — contrôle des artefacts par Python standard, sans importer le code Rust de calcul.
Le banc utilise le rang entier `ceil(p*n/100)` (index zéro : rang moins un).
Les définitions de quantile varient selon les logiciels ; voir le
[NIST Engineering Statistics Handbook](https://www.itl.nist.gov/div898/handbook/prc/section2/prc262.htm).
Le contrôle utilise exactement le contrat nearest-rank du banc, sans interpolation.

```sh
python -m unittest discover -s bench/tools -p test_verify_samples.py
python bench/tools/verify_samples.py bench/results/live-ci/ci.json bench/results/live-ci/ci.samples.raw --require-samples
```

La CI existante exécute ce contrôle avant la publication des artefacts. Un résultat
scientifique négatif peut rester parfaitement reproductible : le vérificateur ne
modifie pas le verdict ni les seuils Rust. Il rejette les séries manquantes,
inconnues, incohérentes, les itérations discontinues et les quantiles divergents.
Il contrôle les p50/p95/p99 bruts, non les seuils dérivés (médiane des p99 par
tranches, ratios BLAKE3), ni les métriques scalaires dont les répétitions ne sont
pas encore enregistrées. Il ne prouve ni l'authenticité du run ni la validité
statistique de la taille de l'échantillon.

Les mesures sur runners partagés restent sensibles à la variation du stockage :
Cao et al., FAST 2017, [On the Performance Variation in Modern Storage Stacks](https://www.usenix.org/conference/fast17/technical-sessions/presentation/cao).
Ne pas transformer un contrôle arithmétique en revendication de performance.
