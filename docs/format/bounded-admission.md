# Admission bornée — profil candidat ST-07 Virtual Learn

2026-12-04. Réutilise les corrections #39 (allocations faillibles des tables) et #74 (fenêtre zstd explicite, frame unique). Aucun changement du format ni du lecteur historique. La vue `BoundedArchive` emprunte une tranche immuable déjà acquise par le consommateur : pas de mmap, ni cache partagé, ni réparation ou extraction automatique. Elle n'authentifie pas les octets.

## Recherche critique et limites

- Ramananandro et al., [EverParse, USENIX Security 2019](https://www.usenix.org/conference/usenixsecurity19/presentation/delignat-lavaud), section 1 architecture, section 2 sécurité du parsing : séparation spécification/implémentation et contraintes composables. Leur vérification formelle en F* ne se transfère pas à ce module Rust. Réutilisation des invariants et non du générateur.
- Aschermann et al., [NAUTILUS, NDSS 2019](https://www.ndss-symposium.org/ndss-paper/nautilus-fishing-for-deep-bugs-with-grammars/), section IV : génération structurée, minimisation et instrumentation de couverture. Les tests de ce changement sont déterministes, pas une campagne NAUTILUS.
- Anantharaman, [thèse Dartmouth 2022](https://digitalcommons.dartmouth.edu/dissertations/80/) : validation des entrées selon la grammaire du format. Appliquer à la spécification existante, pas créer un format parallèle.
- [Rust Vec::try_reserve_exact](https://doc.rust-lang.org/std/vec/struct.Vec.html) : réserver de manière faillible ; ne garantit pas la consommation RSS globale.

## Profil
Budget explicite archive, tables, parité, fichiers, chunks, références cumulées, chemins, fichiers clairs, expansion totale et codec. Contrôles de disposition contiguë et calculs vérifiés avant allocations ; deux trailers identiques ; tables du parseur commun, correspondance hash/index. Décompression par morceau et vérification BLAKE3 ; sortie vers sink temporaire. Pas d'API acceptant un chemin arbitraire. Profil strict peut rejeter des archives historiques réparables : réparation séparée. La parité est bornée mais opaque ; son intégrité cryptographique dépend de l'authentification externe de l'archive, aucune validation de géométrie RS. Les racines Merkle de fichiers et d'archive ne sont pas recalculées dans cette voie ; le consommateur Virtual Learn doit vérifier SHA-256, tailles, manifeste et fermeture TUF, contenu scientifique et publication CAS. Ne pas traiter une simple ouverture comme preuve de contenu. Aucun plafond RSS global ni garantie temps CPU/concurrence ; limites de consommation cumulative par opération côté appelant. La tranche complète reste en mémoire : profil laboratoire pour packs modestes, pas solution streaming finale.

## Expériences
Tests writer réel avec doublons et fichiers vides, budgets refusés, troncatures systématiques, comparaison octet pour octet. CI attendue. Protocole suivant : corpus reproductible commun avec TV-RD-004, mesure RSS, temps, p95/p99, couverture instrumentée et comparaison avec ZIP32 sur les mêmes octets. Pas de résultats inventés ni d'affirmation de nouveauté. Lecture ciblée des sections de deux articles complets et résumé doctoral ; revue systématique encore ouverte.
