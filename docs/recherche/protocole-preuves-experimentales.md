# Protocole de preuves expérimentales — TV-RD-004

Statut : première tranche d'instrumentation, pas qualification indépendante.
Le banc conserve son schéma de rapport historique et ajoute deux artefacts :
`config.used.json` (octets réellement analysés) et `provenance.json` (schéma
`tholos-bench-provenance/1`). L'empreinte BLAKE3 du binaire en cours et de la
configuration, la version de rustc observée au build, le commit et l'état
du checkout au run, les paramètres scientifiques et l'identité du run CI
sont séparés. Un checkout propre ne prouve pas l'origine du binaire :
l'empreinte n'est pas une attestation cryptographique de compilation.
Les champs indisponibles restent null ou unknown ; aucun environnement
complet, secret ou chemin local n'est publié. Sous Windows, RAM visible et version OS proviennent de Win32_OperatingSystem (CIM) ; les valeurs sont null si la requête échoue. Le modèle CPU Windows est celui fourni par PROCESSOR_IDENTIFIER. Référence : https://learn.microsoft.com/en-us/windows/win32/cimwin32prov/win32-operatingsystem.

## Protocole cache et bruit

Le cache de pages OS est non contrôlé : les lectures de préparation et de
validation peuvent le réchauffer. Aucun résultat de ce profil ne doit être
qualifié cold-cache. Une future expérience cold-cache exige un hôte
isolé et une procédure de réinitialisation vérifiée (pas de purge globale
sur le VPS partagé). Une expérience warm-cache exige une phase de
préchauffage définie et un critère d'état stationnaire. Publier ces deux
classes séparément et distinguer le cache applicatif du cache OS.
Les runners partagés valident des invariants et détectent des régressions ;
ils ne remplacent pas un hôte de référence. Fixer la configuration et le
corpus avant de mesurer, entrelacer baseline et candidat avec un ordre
prédéclaré, répéter sur plusieurs processus et rapporter incertitude et
échantillons bruts. Ne pas assouplir un seuil après observation sans ADR.

## Références (revue ciblée)

- Mytkowicz et al., ASPLOS 2009, *Producing Wrong Data Without Doing
  Anything Obviously Wrong!* DOI 10.1145/1508244.1508275.
  https://sape.inf.usi.ch/publications/asplos09.html — biais de mesure ;
  motive la capture de configuration et la variation contrôlée de l'ordre.
- Traeger et al., *A Nine Year Study of File System and Storage
  Benchmarking*, ACM TOS, 2008. https://research.ibm.com/publications/a-nine-year-study-of-file-system-and-storage-benchmarking
  — importance de la description des conditions de mesure.
- ACM SIGMOD Reproducibility Initiative, https://reproducibility.sigmod.org/
  — code, configuration, protocole, données brutes et analyse reproductible.

## Restant avant clôture

Recalcul indépendant des quantiles depuis les artefacts, répétitions
scalaires, états de cache contrôlés, qualification de l'instrumentation hôte Windows,
validation du bundle (TV-RD-027), qualification sur matériel de référence.
Ne pas confondre preuve de correction et preuve d'amélioration.
