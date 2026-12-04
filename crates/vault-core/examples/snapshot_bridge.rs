//! Banc interprocessus : source héritée, pas de chemin d'archive ni ABI C.
//! Ce programme de laboratoire ne réalise aucune décision de confiance.

use std::fs::File;
use std::io::{self, Write};

use vault_core::codec::DecodeLimits;
use vault_core::{AdmissionLimits, SnapshotArchive};

#[cfg(unix)]
fn snapshot_file() -> io::Result<File> {
    use std::os::fd::AsFd;
    Ok(File::from(io::stdin().as_fd().try_clone_to_owned()?))
}

#[cfg(windows)]
fn snapshot_file() -> io::Result<File> {
    use std::os::windows::io::AsHandle;
    Ok(File::from(io::stdin().as_handle().try_clone_to_owned()?))
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Profil fixe de laboratoire, non négocié par le contenu.
    let limits = AdmissionLimits {
        archive_bytes: 16 * 1024 * 1024,
        table_bytes: 1024 * 1024,
        parity_bytes: 2 * 1024 * 1024,
        files: 257,
        chunks: 4096,
        references: 8192,
        path_bytes: 256,
        file_bytes: 16 * 1024 * 1024,
        expanded_bytes: 64 * 1024 * 1024,
        decode: DecodeLimits {
            max_compressed: 2 * 1024 * 1024,
            max_output: 1024 * 1024,
            max_window_log: 20,
        },
    };
    let mut args = std::env::args().skip(1);
    let name = args.next().ok_or("nom logique requis")?;
    let size = args.next().ok_or("taille requise")?.parse::<u64>()?;
    if args.next().is_some() || size > limits.file_bytes {
        return Err("requête hors profil".into());
    }
    let file = snapshot_file()?;
    if !file.metadata()?.is_file() {
        return Err("source non régulière".into());
    }
    let mut archive = SnapshotArchive::open(file, limits)?;
    let index = archive
        .files()
        .iter()
        .position(|f| f.path == name && f.size == size)
        .ok_or("objet logique absent ou taille incohérente")?;
    let mut out = io::stdout().lock();
    archive.write_file_to(index, &mut out)?;
    out.flush()?;
    Ok(())
}

fn main() -> std::process::ExitCode {
    if run().is_err() {
        // Ne pas recopier des chemins ou erreurs fournis par l'archive.
        eprintln!("snapshot bridge refused");
        std::process::ExitCode::FAILURE
    } else {
        std::process::ExitCode::SUCCESS
    }
}
