<!-- tholos:installation -->
## Installation

Choisissez l'archive de votre système, vérifiez-la, puis placez `tholos` dans votre `PATH`.
Guide complet : [docs/installation.md](https://github.com/Trigenys/tholosvault/blob/{{TAG}}/docs/installation.md).

| Système | Archive |
|---|---|
| Linux x86_64 | `tholos-{{TAG}}-x86_64-unknown-linux-gnu.tar.gz` |
| Windows x86_64 | `tholos-{{TAG}}-x86_64-pc-windows-msvc.zip` |
| macOS Apple Silicon (arm64) | `tholos-{{TAG}}-aarch64-apple-darwin.tar.gz` |

Vérifier l'intégrité (même dossier que `SHA256SUMS`) :

```sh
sha256sum --check --ignore-missing SHA256SUMS      # Linux
shasum -a 256 --check --ignore-missing SHA256SUMS  # macOS
```

```powershell
# Windows (PowerShell) : comparer à la ligne correspondante de SHA256SUMS
Get-FileHash .\tholos-{{TAG}}-x86_64-pc-windows-msvc.zip -Algorithm SHA256
```

**App desktop (aperçu)** — installeurs non signés, couverts par `SHA256SUMS` :

| Système | Installeur |
|---|---|
| Linux x86_64 | `tholosvault-desktop-{{TAG}}-linux-x86_64.deb` ou `….AppImage` |
| Windows x86_64 | `tholosvault-desktop-{{TAG}}-windows-x86_64.msi` |
| macOS Apple Silicon (arm64) | `tholosvault-desktop-{{TAG}}-macos-arm64.dmg` |

Binaires non signés : macOS (Gatekeeper) et Windows (SmartScreen) affichent un avertissement au
premier lancement ; la marche à suivre est dans le guide. Le montage (`tholos mount`) exige fuse3
sous Linux et WinFsp sous Windows ; il n'est pas encore pris en charge sous macOS.
