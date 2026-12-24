//! Non-régression stable des cibles de fuzzing : chaque cible est appelée sur
//! les graines valides (contrôle positif) puis sur des mutations
//! déterministes (octets modifiés, troncatures, zones d'en-tête et de
//! trailer). Toute panique fait échouer le test. Les plantages trouvés par
//! `cargo fuzz` sont ajoutés à `regressions/` et rejoués ici.

use std::path::Path;

use vault_core::{Archive, BoundedArchive};
use vault_fuzz::{admission_limits, seed_archives, tables_input};

fn all_targets(data: &[u8]) {
    vault_fuzz::bounded_open(data);
    vault_fuzz::archive_open(data);
    vault_fuzz::repair(data);
    vault_fuzz::parse_tables(data);
}

#[test]
fn les_graines_sont_des_archives_valides() {
    let seeds = seed_archives().expect("graines");
    assert_eq!(seeds.len(), 4);
    for (name, bytes) in &seeds {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("g.vault");
        std::fs::write(&path, bytes).unwrap();
        let archive = Archive::open(&path).unwrap_or_else(|e| panic!("{name} : {e}"));
        assert!(archive.verify().is_ok(), "{name} : vérification complète");
        BoundedArchive::open(bytes, admission_limits())
            .unwrap_or_else(|e| panic!("{name} (admission stricte) : {e}"));
        assert!(
            vault_fuzz::parse_tables(&tables_input(bytes)),
            "{name} : tables non analysées"
        );
    }
}

/// Générateur déterministe : même suite de mutations à chaque exécution.
struct XorShift(u64);

impl XorShift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[test]
fn mutations_deterministes_sans_panique() {
    let mut rng = XorShift(0x7401_05A7_u64);
    for (_, seed) in seed_archives().expect("graines") {
        let n = seed.len();
        // En-tête (64 o) et fin d'archive (trailers, 256 o) : chaque octet.
        let zones = (0..64.min(n)).chain(n.saturating_sub(256)..n);
        for pos in zones {
            let mut m = seed.clone();
            m[pos] ^= 0xFF;
            all_targets(&m);
        }
        // Corps : octets aléatoires remplacés.
        for _ in 0..64 {
            let mut m = seed.clone();
            let pos = (rng.next() as usize) % n;
            m[pos] = rng.next() as u8;
            all_targets(&m);
        }
        // Troncatures et extensions.
        for cut in [0, 1, 63, 64, 65, n / 2, n - 257, n - 256, n - 128, n - 1] {
            all_targets(&seed[..cut.min(n)]);
        }
        let mut longer = seed.clone();
        longer.extend_from_slice(&[0u8; 100]);
        all_targets(&longer);
    }
}

#[test]
fn rejoue_les_regressions_enregistrees() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("regressions");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "md") {
            continue;
        }
        let data = std::fs::read(&path).unwrap();
        all_targets(&data);
    }
}
