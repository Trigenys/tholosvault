# Profil de décodage borné — contribution ST-07 Virtual Learn

2026-12-04. Réutilisation du codec zstd existant, sans nouveau format ni dépendance. Le lecteur historique n'est pas modifié ; `codec::decompress_bounded` est une primitive opt-in, pas encore raccordée à Archive.

## Références et hypothèses
- [RFC 8878](https://www.rfc-editor.org/rfc/rfc8878.html) : tailles de frame et fenêtre, possibilité de refuser des besoins mémoire excessifs.
- [RFC 9659](https://www.rfc-editor.org/rfc/rfc9659.html) : principe de plafond de fenêtre (le profil HTTP ne s'applique pas directement à l'archive).
- [Blazytko et al., GRIMOIRE, USENIX Security 2019](https://www.usenix.org/conference/usenixsecurity19/presentation/blazytko) : fuzzing structuré ; corpus et couverture à mesurer, pas de campagne exécutée dans cette PR.
- [Fifield, USENIX WOOT 2019](https://www.usenix.org/conference/woot19/presentation/fifield) : amplification des archives ZIP ; ne pas extrapoler les chiffres à zstd/TholosVault.
- [API zstd Rust](https://docs.rs/zstd/latest/zstd/stream/read/struct.Decoder.html), [zstd-safe](https://docs.rs/zstd-safe/latest/zstd_safe/).

## Invariants
Plafonds explicites entrée/sortie et log2 de fenêtre ; magic zstd standard, exactement une frame, taille annoncée égale à l'attendu, allocation de sortie faillible, lecture exacte et EOF. Le streaming applique le paramètre de fenêtre ; pas de décodeur maison. Tests de roundtrip, refus des tailles impossibles, troncatures, suffixes, concaténations et fenêtre excessive. CI attendue.

## R&D / suite
Comparer coût du profil strict et du bulk sur mêmes chunks (p50/p95, RSS, CPU), puis introduire budget de tables/références, portée du cache et lecture depuis snapshot privé. Tester variations structurelles valides et invalides, corpus réel autorisé et traces de consommation. PR #39 indépendante traite la plausibilité des allocations de tables ; ce travail ne la remplace pas. Le budget de sortie ne couvre pas toute la mémoire processus ni la durée CPU. Aucun benchmark, fuzzing, intégration Virtual Learn, activation de format ou qualification hostile globale revendiqué. Profil et limites à calibrer selon le matériel.

## Correction expérimentale — 2026-12-04

La CI du SHA 3e086f6 a passé rustfmt/clippy mais échoué sur `bounded_decode_refuses_window_above_policy` sous [Ubuntu](https://github.com/Trigenys/tholosvault/actions/runs/47275307685/job/144847683594) et [Windows](https://github.com/Trigenys/tholosvault/actions/runs/47275307685/job/144847683437), 43/44 tests sur chaque OS. Le paramètre window_log_max seul ne suffit pas à imposer une politique applicative stricte dans le cas testé. Selon le [RFC 8878 §3.1.1.4](https://www.rfc-editor.org/rfc/rfc8878.html#section-3.1.1.4), en mono-segment la fenêtre vaut la taille du contenu ; sinon elle vaut base + (base/8)*mantisse, avec base=2^(10+exposant). Vérifier explicitement ces deux représentations après les validations zstd-safe et avant la création du décodeur/du tampon de sortie ; conserver le paramètre de fenêtre en défense en profondeur. Cas limites ajoutés (mantisse, exposant maximal, header tronqué, seuil exact mono-segment). CI nouvelle attendue ; aucune mesure RSS ou qualification archive globale. Le lecteur historique n'est pas modifié.
