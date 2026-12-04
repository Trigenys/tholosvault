//! Liaison différée de winfsp-x64.dll (feature `winfsp`, Windows seulement).
//! `cargo:rustc-link-arg` ne se propage pas depuis vault-mount : chaque binaire
//! qui l'embarque doit l'émettre lui-même, sinon il ne démarre pas sans le pilote.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=RUSTC");
    let compiler = std::env::var_os("RUSTC")
        .and_then(|rustc| std::process::Command::new(rustc).arg("-Vv").output().ok())
        .filter(|out| out.status.success())
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .map(|s| s.lines().collect::<Vec<_>>().join(" | "))
        .unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=THOLOS_BENCH_RUSTC={compiler}");
    #[cfg(all(windows, feature = "winfsp"))]
    winfsp::build::winfsp_link_delayload();
}
