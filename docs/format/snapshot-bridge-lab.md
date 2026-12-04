# Pont snapshot interprocessus — laboratoire ST-07

2026-12-04. Réutilise SnapshotArchive de #77 et le writer existant. Ce banc ne constitue pas un choix d'ABI ni une interface produit publique.

## Références et décision
- Watson, Anderson, Laurie, Kennaway, [Capsicum: Practical Capabilities for UNIX, USENIX Security 2010](https://www.usenix.org/conference/usenixsecurity10/capsicum-practical-capabilities-unix) : transmettre une capacité plutôt qu'un chemin. Le banc n'installe pas Capsicum, ne fournit ni sandbox ni réduction OS des droits.
- [Rust I/O safety](https://doc.rust-lang.org/std/io/), [BorrowedFd](https://doc.rust-lang.org/std/os/fd/struct.BorrowedFd.html), [BorrowedHandle](https://doc.rust-lang.org/std/os/windows/io/struct.BorrowedHandle.html), [File](https://doc.rust-lang.org/std/fs/struct.File.html) : emprunt puis duplication possédée, curseur potentiellement partagé. Aucun unsafe dans le banc.
- [Python subprocess](https://docs.python.org/3/library/subprocess.html) : fichier ouvert comme stdin, sortie vers sink temporaire, délai, sans shell. [Rustonomicon FFI](https://doc.rust-lang.org/nomicon/ffi.html) : contrat de propriété à formaliser si FFI ultérieure.

## Banc
Le processus Python détient un snapshot de test, vérifie l'empreinte, puis lance l'exemple Rust avec stdin redirigé vers le descripteur déjà ouvert. Le lecteur duplique le handle via std, refuse une source non régulière, sélectionne un nom logique et une taille explicites, applique les plafonds du laboratoire, écrit un objet vers stdout. Pas de résolution de chemin du contenu ; aucune publication. Le parent ne touche pas au curseur pendant l'appel et réinitialise entre appels. Tests : données binaires, objet vide, objet manquant, taille incohérente, pipe refusé, source originale supprimée, empreinte du snapshot inchangée. CI existante Rust/AppFactory sur Windows et Ubuntu. Pas de dépendance nouvelle.

## Limites
Le helper hérite des droits du handle (pas de garantie read-only au niveau OS), le binaire et le parent sont de confiance ; pas de sandbox, pas de contrôle TUF, pas de contrôle du jeu exact d'entrées, pas de signature du binaire ni intégration dans le port Virtual Learn. Le protocole traite un objet par processus et un sink privé potentiellement partiel en cas d'erreur ; abandon du sink obligatoire. Pas de borne dure RSS/CPU/disque ni mesure de latence. Le profil de test (taille fixe) ne constitue pas un contrat de production. Prochaine expérience : comparer coût de lancement et protocole par session, vérifier SHA-256 et taille côté parent, lier au manifeste signé et garder THOLOS_V1 désactivé jusqu'à qualification. Consultation de l'article de conférence (résumé) et API, pas revue systématique.
