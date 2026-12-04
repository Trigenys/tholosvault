# Vérification des métriques dérivées — TV-RD-004

Le second vérificateur indépendant contrôle H3/H4 (p99 par tranches,
normalisation par la calibration publiée, rapports des médianes de temps,
montages), H5 (normalisation par volume protégé, médianes, taux par scénario
et couverture des graines), H9 (durées, taille de l'archive et débit relatif).
Les deux conventions de médiane historiques sont conservées : nearest rank
pour les entiers, médiane supérieure pour median_f64. Tolérance numérique
relative et absolue 1e-12 pour les valeurs dérivées, jamais pour relâcher
un seuil scientifique. Les tailles de série et les groupes attendus sont
contrôlés, notamment les séries absentes lorsque le pilote ou curl manque.

```sh
python -m unittest discover -s bench/tools -p 'test_verify_*.py'
python bench/tools/verify_ratios.py bench/results/live-ci
```

La vérification ne valide pas les observations elles-mêmes, ni la provenance
cryptographique du binaire. Les ratios H3/H4 utilisent encore la calibration
BLAKE3 publiée : les 31 valeurs de calibration restent à conserver. Les
observations déterministes et les métriques H9 de correction ne sont pas
rejouées par ce script. Les répétitions ne sont pas des runs indépendants.

Références : Kalibera et Jones, ISMM 2013 (https://kar.kent.ac.uk/33611/),
pour la distinction des niveaux de répétition ; SLSA v1.2
(https://slsa.dev/spec/v1.2/build-provenance), pour la distinction entre
données de provenance et attestation vérifiable. Aucun niveau SLSA revendiqué.
