# `tholos pack` — archiver un répertoire

```text
tholos pack <RÉPERTOIRE> <ARCHIVE> [--level N] [--parity P]
```

- `--level` : niveau zstd, de 1 à 22 (défaut : 15).
- `--parity` : budget de parité Reed-Solomon en % de l'archive ; `0` n'écrit aucune section de parité.

Seuls les fichiers réguliers sont archivés (récursivement) ; les liens symboliques et les autres
entrées sont ignorés. Les chemins sont enregistrés relatifs au répertoire, séparés par `/`, en UTF-8.

## Garanties

- **Mémoire bornée** : chaque fichier est lu en flux et découpé à la volée ; seul le morceau courant
  (au plus 256 KiB avec les paramètres par défaut) est en mémoire, en plus des tables de l'archive
  (une entrée par morceau unique et par fichier). Un fichier plus grand que la mémoire vive
  s'archive.
- **Déterminisme** : deux archivages du même arbre, avec les mêmes options et la même version de
  zstd, produisent les mêmes octets. Les coupes faites en flux sont exactement celles d'un découpage
  du fichier entier (`vault_core::chunk::split_reader` et `split`, test de non-régression
  `crates/vault-core/tests/pack_stream.rs`).
- **Atomicité** : l'archive est écrite dans `<ARCHIVE>.tholos-tmp`, puis renommée une fois complète.
  Une interruption laisse l'archive précédente intacte.
- **Idempotence** : si `ARCHIVE` se trouve dans `RÉPERTOIRE`, elle n'est pas archivée elle-même ;
  relancer la commande redonne la même racine.

## Limites connues

- Un fichier modifié pendant l'archivage est enregistré tel qu'il a été lu (taille et racine
  cohérentes avec les octets lus) : figer la source pendant l'opération si la cohérence entre
  fichiers compte.
- La section de parité est calculée après coup sur l'archive écrite, relue par mmap ; la section
  elle-même (≈ P % de l'archive) est construite en mémoire avant d'être écrite.

## Exemple

```sh
tholos pack ./jeux jeux.vault --parity 5
tholos verify jeux.vault
```
