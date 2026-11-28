# `tholos extract` — extraire tout ou partie d'une archive

```text
tholos extract <ARCHIVE> <RÉPERTOIRE> [CHEMIN…]
```

- Sans `CHEMIN` : toute l'archive est extraite dans `RÉPERTOIRE`.
- Avec un ou plusieurs `CHEMIN` : seuls ces fichiers sont extraits. Un chemin est soit le chemin
  exact d'un fichier, soit un répertoire (tous les fichiers sous `rép/`), tels que `tholos list` les
  affiche, sans barre initiale. `docs` sélectionne `docs/a.txt` mais pas `docs-hors.txt`.
- Un chemin sans correspondance ou qui sortirait de l'archive (`..`, `/…`) arrête la commande avant
  toute écriture.

## Garanties

- **Mémoire bornée** : chaque fichier est écrit morceau par morceau (`Archive::write_file_to` dans
  `vault-core`) ; un fichier de plusieurs gigaoctets n'est jamais chargé en entier.
- **Vérification** : chaque morceau est contrôlé par son empreinte BLAKE3 avant d'être écrit.
- **Pas de fichier tronqué** : l'écriture passe par `<cible>.tholos-part`, renommé en `<cible>`
  seulement une fois complet. Un morceau corrompu supprime le fichier partiel ; les autres fichiers
  sont extraits, et la commande se termine en erreur en listant les échecs.
- **Idempotente** : un fichier déjà présent à destination n'est pas réécrit s'il est un fichier
  régulier de la taille attendue et si chacun de ses morceaux a l'empreinte BLAKE3 enregistrée dans
  l'archive (`vault_core::merkle::file_content_matches`). Cette comparaison ne lit que les tables de
  l'archive, jamais ses frames : rien n'est décompressé. Un fichier modifié, tronqué, absent, ou un
  lien symbolique à sa place est (ré)écrit ; un lien est remplacé, jamais suivi.
- **Relançable** : après une interruption, ou après `tholos repair`, relancer la même commande
  n'écrit que ce qui manque ou diffère. La sortie distingue les fichiers écrits des fichiers déjà à
  jour : `3 fichier(s) extrait(s) (2097225 octets), 1 déjà à jour, dans ./sortie`.

## Exemples

```sh
tholos extract jeux.vault ./sortie                     # tout
tholos extract jeux.vault ./sortie saves/ config.ini   # un répertoire et un fichier
```

En cas d'échec (`échec : gros.bin : morceau 12 corrompu …`) : `tholos verify jeux.vault`, puis
`tholos repair jeux.vault` si la parité le permet, et relancer l'extraction.
