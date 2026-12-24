# Fuzzing de vault-core

Suite de fuzzing du lecteur d'archives (TV-RD-026, issue #68). Elle présente des octets arbitraires
au lecteur comme une archive non fiable, puis vérifie qu'aucune entrée ne fait paniquer le processus,
déborde un calcul ou provoque une allocation non bornée. Une archive invalide doit produire une erreur
lisible, jamais un plantage de `tholos` ou de l'app desktop.

Espace de travail Cargo séparé : `cargo fuzz` exige la chaîne nightly, le workspace racine reste en
stable et n'est pas modifié.

## Cibles

| Cible | Chemin exercé | Utilisé par |
|---|---|---|
| `archive_open` | `Archive::open` (mmap), `verify_quick`, `verify`, lecture de chaque fichier et d'une plage, `scan_file` | `tholos info/verify/extract`, app desktop, montage |
| `bounded_open` | `BoundedArchive::open` (admission stricte en mémoire, budgets explicites), lecture de chaque fichier | consommateurs d'archives non fiables |
| `parse_tables` | `read_trailer_tail` puis `parse_archive_tables` sur des tables reçues séparément | `vault-fetch` (source distante) |
| `repair` | `repair_file` par la parité locale sur une copie jetable, puis réouverture et vérification | `tholos repair`, écran « Réparer » |

Les graines sont des archives valides produites par `pack_dir` (vide, un fichier, avec parité,
arborescence), à petits morceaux pour exercer plusieurs morceaux et groupes de parité.

## Utilisation

Non-régression, en stable, sans installation (graines, mutations déterministes, régressions
enregistrées) :

```sh
cargo test --manifest-path fuzz/Cargo.toml --release
```

Fuzzing réel (nightly et `cargo-fuzz`) :

```sh
rustup toolchain install nightly --profile minimal
cargo install cargo-fuzz --locked
cargo run --manifest-path fuzz/Cargo.toml --release --bin seed_corpus   # graines dans fuzz/corpus/
cd fuzz
cargo +nightly fuzz run archive_open -- -max_total_time=600 -rss_limit_mb=2048 -max_len=1048576
```

`corpus/` et `artifacts/` sont ignorés par git. Une entrée fautive trouvée par `cargo fuzz` est
écrite dans `fuzz/artifacts/<cible>/` ; après correction, la copier dans `fuzz/regressions/` (nom
explicite, et une note `.md` qui la décrit) : `tests/regression.rs` la rejoue à chaque exécution.

## CI

`.github/workflows/fuzz.yml` :

- sur une PR qui touche `crates/vault-core/**` ou `fuzz/**` : fmt, clippy et non-régression stable ;
- chaque nuit et à la demande (Actions → Fuzz → Run workflow) : `cargo fuzz` sur les quatre cibles,
  5 minutes par cible par défaut ; les entrées fautives sont publiées en artefact.
