//! Contexte Tauri, puis liaison différée de winfsp-x64.dll (feature `winfsp`,
//! Windows seulement) : `cargo:rustc-link-arg` ne se propage pas depuis
//! vault-mount, chaque binaire doit l'émettre (même règle que vault-cli).

fn main() {
    tauri_build::build();
    #[cfg(all(windows, feature = "winfsp"))]
    winfsp::build::winfsp_link_delayload();
}
