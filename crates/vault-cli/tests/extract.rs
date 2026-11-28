//! Non-régression de `tholos extract` : binaire réel, extraction complète et
//! sélective, refus des sélecteurs inconnus, aucun fichier tronqué laissé
//! après un morceau corrompu, relance idempotente (fichiers à jour non réécrits).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn tholos(args: &[&std::ffi::OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tholos"))
        .args(args)
        .output()
        .expect("lancement de tholos")
}

fn run(args: &[&str]) -> Output {
    let a: Vec<&std::ffi::OsStr> = args.iter().map(std::ffi::OsStr::new).collect();
    tholos(&a)
}

fn workdir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("extract-{name}"));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn noise(len: usize, seed: u64) -> Vec<u8> {
    let mut x = seed | 1;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x & 0xff) as u8
        })
        .collect()
}

/// Arbre source + archive sans parité ; renvoie (répertoire, archive).
fn packed(name: &str) -> (PathBuf, PathBuf) {
    let d = workdir(name);
    let src = d.join("src");
    fs::create_dir_all(src.join("docs/sous")).unwrap();
    fs::write(src.join("gros.bin"), noise(2 * 1024 * 1024 + 17, 9)).unwrap();
    fs::write(src.join("docs/a.txt"), "alpha\n".repeat(1000)).unwrap();
    fs::write(src.join("docs/sous/b.txt"), "beta").unwrap();
    fs::write(src.join("docs-hors.txt"), "hors").unwrap();
    let archive = d.join("a.vault");
    let o = run(&[
        "pack",
        src.to_str().unwrap(),
        archive.to_str().unwrap(),
        "--parity",
        "0",
    ]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    (d, archive)
}

fn listing(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(p) = stack.pop() {
        for e in fs::read_dir(&p).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_dir() {
                stack.push(e.path());
            } else {
                let rel = e.path().strip_prefix(dir).unwrap().to_path_buf();
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn full_extraction_restores_the_tree() {
    let (d, archive) = packed("full");
    let out = d.join("out");
    let o = run(&["extract", archive.to_str().unwrap(), out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(
        listing(&out),
        ["docs-hors.txt", "docs/a.txt", "docs/sous/b.txt", "gros.bin"]
    );
    for rel in ["gros.bin", "docs/a.txt", "docs/sous/b.txt", "docs-hors.txt"] {
        assert_eq!(
            fs::read(out.join(rel)).unwrap(),
            fs::read(d.join("src").join(rel)).unwrap(),
            "{rel}"
        );
    }
    assert!(String::from_utf8_lossy(&o.stdout).contains("4 fichier(s) extrait(s)"));
}

#[test]
fn selective_extraction_takes_files_and_directories_only() {
    let (d, archive) = packed("select");
    let out = d.join("out");
    let o = run(&[
        "extract",
        archive.to_str().unwrap(),
        out.to_str().unwrap(),
        "docs",
        "gros.bin",
    ]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    // `docs` ne capture pas `docs-hors.txt` : un répertoire, pas un préfixe de nom.
    assert_eq!(listing(&out), ["docs/a.txt", "docs/sous/b.txt", "gros.bin"]);
}

#[test]
fn unknown_selector_fails_before_writing_anything() {
    let (d, archive) = packed("unknown");
    let out = d.join("out");
    let o = run(&[
        "extract",
        archive.to_str().unwrap(),
        out.to_str().unwrap(),
        "docs",
        "absent",
    ]);
    assert!(!o.status.success());
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("absent"), "{err}");
    assert!(!out.exists());
}

#[test]
fn corrupted_chunk_leaves_no_truncated_file() {
    let (d, archive) = packed("corrupt");
    // Corrompre un octet au milieu des frames de gros.bin (en-tête de 64 o,
    // gros.bin est le premier fichier non trivial écrit après `docs*`).
    let mut bytes = fs::read(&archive).unwrap();
    let mid = 64 + 40_000 + 1024 * 1024;
    bytes[mid] ^= 0xff;
    fs::write(&archive, &bytes).unwrap();

    let out = d.join("out");
    let o = run(&["extract", archive.to_str().unwrap(), out.to_str().unwrap()]);
    assert!(!o.status.success());
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("gros.bin"), "{err}");
    assert!(err.contains("tholos verify"), "{err}");
    let files = listing(&out);
    assert!(!files.iter().any(|f| f.contains("gros.bin")), "{files:?}");
    assert!(files.contains(&"docs/a.txt".to_string()), "{files:?}");
}

fn mtime(p: &Path) -> std::time::SystemTime {
    fs::metadata(p).unwrap().modified().unwrap()
}

#[test]
fn rerun_skips_up_to_date_files_and_rewrites_the_others() {
    let (d, archive) = packed("rerun");
    let src = d.join("src");
    let out = d.join("out");
    let a = archive.to_str().unwrap();
    let o = run(&["extract", a, out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));

    // Trois écarts : contenu modifié à taille égale, fichier tronqué, fichier
    // supprimé. Le quatrième (`docs/sous/b.txt`) reste intact.
    let mut gros = fs::read(out.join("gros.bin")).unwrap();
    gros[1_500_000] ^= 0x01;
    fs::write(out.join("gros.bin"), &gros).unwrap();
    fs::write(out.join("docs/a.txt"), "alpha\n").unwrap();
    fs::remove_file(out.join("docs-hors.txt")).unwrap();
    let intact = out.join("docs/sous/b.txt");
    let before = mtime(&intact);
    std::thread::sleep(std::time::Duration::from_millis(20));

    let o = run(&["extract", a, out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let stdout = String::from_utf8_lossy(&o.stdout);
    assert!(
        stdout.contains("3 fichier(s) extrait(s)") && stdout.contains("1 déjà à jour"),
        "{stdout}"
    );
    assert_eq!(mtime(&intact), before, "fichier à jour non réécrit");
    for rel in ["gros.bin", "docs/a.txt", "docs/sous/b.txt", "docs-hors.txt"] {
        assert_eq!(
            fs::read(out.join(rel)).unwrap(),
            fs::read(src.join(rel)).unwrap(),
            "{rel}"
        );
    }
}

#[test]
fn up_to_date_check_reads_only_tables_not_frames() {
    // Une fois l'extraction faite, une corruption des frames de l'archive
    // n'empêche pas une relance de constater que tout est à jour : la
    // comparaison ne décompresse rien.
    let (d, archive) = packed("rerun-corrupt");
    let out = d.join("out");
    let a = archive.to_str().unwrap();
    assert!(run(&["extract", a, out.to_str().unwrap()]).status.success());
    let mut bytes = fs::read(&archive).unwrap();
    bytes[64 + 40_000 + 1024 * 1024] ^= 0xff;
    fs::write(&archive, &bytes).unwrap();

    let o = run(&["extract", a, out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stdout)
        .contains("0 fichier(s) extrait(s) (0 octets), 4 déjà à jour"));
}

#[cfg(unix)]
#[test]
fn symlink_at_destination_is_replaced_not_followed() {
    let (d, archive) = packed("symlink");
    let out = d.join("out");
    fs::create_dir_all(&out).unwrap();
    // Un lien vers une copie identique hors de la destination n'est pas « à
    // jour » : il est remplacé par un fichier régulier, la cible reste intacte.
    let outside = d.join("dehors.txt");
    fs::copy(d.join("src/docs-hors.txt"), &outside).unwrap();
    std::os::unix::fs::symlink(&outside, out.join("docs-hors.txt")).unwrap();

    let o = run(&[
        "extract",
        archive.to_str().unwrap(),
        out.to_str().unwrap(),
        "docs-hors.txt",
    ]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let meta = fs::symlink_metadata(out.join("docs-hors.txt")).unwrap();
    assert!(meta.file_type().is_file(), "lien remplacé par un fichier");
    assert_eq!(fs::read(&outside).unwrap(), b"hors");
}
