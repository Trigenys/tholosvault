//! Génère les graines de fuzzing dans `fuzz/corpus/<cible>/` (ou le dossier
//! passé en argument). Idempotent : réécrit les mêmes octets à chaque appel.

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("corpus"));
    match vault_fuzz::write_seed_corpus(&dir) {
        Ok(n) => {
            println!("{n} graine(s) écrite(s) dans {}", dir.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!(
                "échec de la génération des graines dans {} : {e}",
                dir.display()
            );
            ExitCode::FAILURE
        }
    }
}
