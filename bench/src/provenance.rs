//! Provenance séparée du schéma de résultats historique tholos-bench/1.
//! Aucun argument arbitraire, chemin privé ou environnement complet n'est exporté.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::Command;

use anyhow::Result;
use serde_json::json;

use crate::Args;

fn command(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8(output.stdout).ok()?.trim().to_string())
}

fn binary_digest() -> Result<String> {
    let mut file = fs::File::open(std::env::current_exe()?)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

fn checkout_state(status: Option<&str>) -> &'static str {
    match status {
        Some("") => "clean",
        Some(_) => "dirty",
        None => "unknown",
    }
}

fn cpu_model() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        fs::read_to_string("/proc/cpuinfo")
            .ok()?
            .lines()
            .find_map(|line| {
                let (key, value) = line.split_once(':')?;
                (key.trim() == "model name").then(|| value.trim().to_string())
            })
    }
    #[cfg(windows)]
    {
        std::env::var("PROCESSOR_IDENTIFIER").ok()
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        None
    }
}

fn ram_bytes() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        let contents = fs::read_to_string("/proc/meminfo").ok()?;
        let kib = contents.lines().find_map(|line| {
            let rest = line.strip_prefix("MemTotal:")?;
            rest.split_whitespace().next()?.parse::<u64>().ok()
        })?;
        kib.checked_mul(1024)
    }
    #[cfg(windows)]
    {
        windows_os()?
            .get("TotalVisibleMemorySize")?
            .as_u64()?
            .checked_mul(1024)
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        None
    }
}

#[cfg(windows)]
fn windows_os() -> Option<serde_json::Value> {
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-CimInstance Win32_OperatingSystem | Select-Object Version,TotalVisibleMemorySize | ConvertTo-Json -Compress",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    serde_json::from_slice(&output.stdout).ok()
}

fn kernel_version() -> Option<String> {
    #[cfg(windows)]
    {
        Some(windows_os()?.get("Version")?.as_str()?.to_owned())
    }
    #[cfg(not(windows))]
    {
        command("uname", &["-r"])
    }
}

fn env_value(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|s| !s.is_empty())
}

pub(super) fn write(dir: &Path, config_bytes: &[u8], args: &Args) -> Result<()> {
    let checkout = command("git", &["rev-parse", "HEAD"]);
    let status = command(
        "git",
        &["status", "--porcelain", "--untracked-files=normal"],
    );
    let config_hash = blake3::hash(config_bytes).to_hex().to_string();
    let digest = binary_digest()?;
    let document = json!({
        "schema": "tholos-bench-provenance/1",
        "config_blake3": config_hash,
        "executable_blake3": digest,
        "rustc_at_build": env!("THOLOS_BENCH_RUSTC"),
        "checkout_at_run": checkout,
        "checkout_state_at_run": checkout_state(status.as_deref()),
        "ci": {
            "run_id": env_value("GITHUB_RUN_ID"),
            "run_attempt": env_value("GITHUB_RUN_ATTEMPT"),
            "github_sha": env_value("GITHUB_SHA"),
            "runner_os": env_value("RUNNER_OS"),
            "runner_arch": env_value("RUNNER_ARCH"),
            "runner_environment": env_value("RUNNER_ENVIRONMENT")
        },
        "parameters": {
            "profile": args.profile,
            "only": args.only,
            "require_env": args.require_env
        },
        "host": {
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "cpu_model": cpu_model(),
            "ram_bytes": ram_bytes(),
            "kernel": kernel_version(),
            "curl_version": command("curl", &["--version"])
        },
        "cache_policy": {
            "os_page_cache": "uncontrolled",
            "corpus_preparation": "may_warm_cache",
            "cold_cache_claim_allowed": false
        }
    });
    fs::create_dir_all(dir)?;
    fs::write(dir.join("config.used.json"), config_bytes)?;
    fs::write(
        dir.join("provenance.json"),
        serde_json::to_string_pretty(&document)? + "\n",
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_is_not_clean() {
        assert_eq!(checkout_state(None), "unknown");
        assert_eq!(checkout_state(Some("")), "clean");
        assert_eq!(checkout_state(Some(" M bench/config.json")), "dirty");
    }

    #[test]
    fn exact_config_bytes_are_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let args = Args {
            cdc_corpus: false,
            profile: "ci".into(),
            config: dir.path().join("input.json"),
            out: dir.path().to_path_buf(),
            corpus_root: dir.path().join("corpus"),
            only: vec!["H1".into()],
            summary_md: None,
            require_env: vec![],
        };
        let bytes = b"{ \"example\": 1 }\n";
        write(dir.path(), bytes, &args).unwrap();
        assert_eq!(
            fs::read(dir.path().join("config.used.json")).unwrap(),
            bytes
        );
        let doc: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.path().join("provenance.json")).unwrap()).unwrap();
        assert_eq!(
            doc["config_blake3"],
            blake3::hash(bytes).to_hex().to_string()
        );
        assert_eq!(doc["cache_policy"]["cold_cache_claim_allowed"], false);
        assert_eq!(doc["parameters"]["only"][0], "H1");
    }
}
