# Installer tholos

`tholos` est la ligne de commande de tholosvault. Elle est publiée sous forme de binaires prêts à
l'emploi sur la page [Releases](https://github.com/Trigenys/tholosvault/releases) du dépôt, à partir
de `v0.1.0`. Binaires non signés (décision D9 de `docs/produit/cadrage-surfaces.md`).

## 1. Télécharger

Sur la page de la release (ex. `v0.1.0`), section « Assets », prendre l'archive de son système
**et** le fichier `SHA256SUMS` :

| Système | Archive |
|---|---|
| Linux x86_64 | `tholos-vX.Y.Z-x86_64-unknown-linux-gnu.tar.gz` |
| Windows x86_64 | `tholos-vX.Y.Z-x86_64-pc-windows-msvc.zip` |
| macOS Apple Silicon (arm64) | `tholos-vX.Y.Z-aarch64-apple-darwin.tar.gz` |

Chaque archive contient le binaire `tholos` (`tholos.exe` sous Windows), `LICENSE` et `README.md`.
Pas de binaire macOS Intel ni Linux arm64 pour l'instant : compiler depuis les sources (§ 5).

## 2. Vérifier l'intégrité

`SHA256SUMS` liste l'empreinte SHA-256 de chaque archive de la release. Dans le dossier où se
trouvent l'archive et `SHA256SUMS` :

```sh
# Linux
sha256sum --check --ignore-missing SHA256SUMS
# macOS
shasum -a 256 --check --ignore-missing SHA256SUMS
```

La sortie attendue est `tholos-…: OK`. Toute autre réponse (`FAILED`, aucune ligne vérifiée) : ne pas
utiliser l'archive, la télécharger de nouveau.

Sous Windows (PowerShell) :

```powershell
$attendu = (Select-String -Path .\SHA256SUMS -Pattern 'x86_64-pc-windows-msvc.zip').Line.Split(' ')[0]
$obtenu = (Get-FileHash .\tholos-vX.Y.Z-x86_64-pc-windows-msvc.zip -Algorithm SHA256).Hash.ToLower()
if ($obtenu -eq $attendu) { 'OK' } else { 'ÉCHEC : ne pas utiliser cette archive' }
```

`SHA256SUMS` protège contre un téléchargement tronqué ou altéré en route ; il est publié au même
endroit que les archives et ne remplace donc pas une signature (prévue après le MVP).

## 3. Installer

**Linux**

```sh
tar -xzf tholos-vX.Y.Z-x86_64-unknown-linux-gnu.tar.gz
install -m 755 tholos-vX.Y.Z-x86_64-unknown-linux-gnu/tholos ~/.local/bin/tholos
tholos --version
```

`~/.local/bin` doit figurer dans le `PATH` (sinon : `/usr/local/bin` avec `sudo`). Le binaire est
construit sur le runner `ubuntu-latest` de GitHub : sur une distribution plus ancienne (glibc plus
ancienne), il peut refuser de démarrer ; compiler alors depuis les sources (§ 5).

**macOS (Apple Silicon)**

```sh
tar -xzf tholos-vX.Y.Z-aarch64-apple-darwin.tar.gz
cd tholos-vX.Y.Z-aarch64-apple-darwin
xattr -d com.apple.quarantine tholos   # binaire non signé : lever la quarantaine de Gatekeeper
sudo install -m 755 tholos /usr/local/bin/tholos
tholos --version
```

Sans la commande `xattr`, macOS affiche « tholos ne peut pas être ouvert car le développeur ne peut
pas être vérifié ». Alternative : Réglages Système → Confidentialité et sécurité → « Ouvrir quand
même ».

**Windows**

1. Extraire le `.zip` (clic droit → « Extraire tout… ») dans un dossier stable, par exemple
   `%LOCALAPPDATA%\Programs\tholos`.
2. Ajouter ce dossier au `PATH` de l'utilisateur : Paramètres → Système → Informations système →
   Paramètres système avancés → Variables d'environnement.
3. Ouvrir un nouveau terminal et lancer `tholos --version`.

Binaire non signé : si SmartScreen affiche « Windows a protégé votre ordinateur », cliquer sur
« Informations complémentaires » puis « Exécuter quand même », après avoir vérifié l'empreinte (§ 2).

`tholos --version` doit afficher `tholos X.Y.Z`, la version de la release téléchargée.

## 4. Montage : pilote du système

Toutes les commandes fonctionnent sans pilote, sauf `tholos mount` :

| Système | Pilote | Installation |
|---|---|---|
| Linux | FUSE 3 | `sudo apt install fuse3` (Debian, Ubuntu) ou `sudo dnf install fuse3` (Fedora) |
| Windows | WinFsp | installeur sur [winfsp.dev](https://winfsp.dev/rel/) |
| macOS | — | montage pas encore pris en charge ; utiliser `tholos extract` ou `tholos cat` |

Sans pilote, `tholos mount` s'arrête avec un message qui indique quoi installer ; les autres
commandes ne sont pas affectées.

## 5. Compiler depuis les sources

Pour une cible sans binaire publié :

```sh
git clone https://github.com/Trigenys/tholosvault.git
cd tholosvault
git checkout vX.Y.Z
cargo install --locked --path crates/vault-cli
```

Rust stable récent requis (voir `rust-version` des crates). Sous Linux, `tholos mount` utilise
`fusermount3` à l'exécution ; aucune bibliothèque FUSE n'est nécessaire à la compilation.

## 6. App desktop

L'app desktop tholosvault (Mes archives, Nouvelle archive, Contenu d'une archive) est publiée dans la
même release, sous forme d'installeurs non signés. C'est un **aperçu** : les écrans Contrôler,
Réparer, Ouvrir comme un lecteur et Réglages arrivent dans les versions suivantes.

| Système | Fichier | Installation |
|---|---|---|
| Linux x86_64 (Debian, Ubuntu) | `tholosvault-desktop-vX.Y.Z-linux-x86_64.deb` | `sudo apt install ./tholosvault-desktop-vX.Y.Z-linux-x86_64.deb` |
| Linux x86_64 (autres) | `tholosvault-desktop-vX.Y.Z-linux-x86_64.AppImage` | `chmod +x` le fichier, puis le lancer |
| Windows x86_64 | `tholosvault-desktop-vX.Y.Z-windows-x86_64.msi` | double-clic ; SmartScreen : « Informations complémentaires » → « Exécuter quand même » |
| macOS Apple Silicon | `tholosvault-desktop-vX.Y.Z-macos-arm64.dmg` | glisser l'app dans Applications, puis `xattr -dr com.apple.quarantine /Applications/tholosvault.app` |

Vérifier l'empreinte avant d'installer, comme au § 2 : `SHA256SUMS` couvre aussi ces fichiers.
L'app utilise le même pilote que `tholos mount` (§ 4) pour ouvrir une archive comme un lecteur.
Sous Linux, l'app requiert WebKitGTK 4.1 (installé automatiquement par le `.deb`, présent sur les
bureaux GNOME et KDE récents pour l'AppImage).

## Désinstaller

Supprimer le binaire `tholos` (et le dossier créé à l'étape 3 sous Windows). tholos n'écrit aucun
fichier de configuration. L'app desktop se désinstalle par le gestionnaire du système (`sudo apt
remove tholosvault`, « Applications installées » sous Windows, corbeille sous macOS) ; sa liste
d'archives reste dans son dossier de données, les fichiers `.vault` ne sont jamais supprimés.
