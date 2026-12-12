//! Écriture atomique des fichiers de l'app (bibliothèque, réglages, fichier de
//! diagnostic) : fichier temporaire voisin, synchronisé, puis renommé. Une
//! interruption laisse l'ancien fichier intact, jamais un fichier tronqué.

use std::fs;
use std::io::Write;
use std::path::Path;

/// Écrit `body` dans `path` (dossier parent créé au besoin).
pub(crate) fn write_atomic(path: &Path, body: &[u8]) -> std::io::Result<()> {
    let dir = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d,
        _ => Path::new("."),
    };
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(body)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}
