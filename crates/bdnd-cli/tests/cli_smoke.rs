//! Smoke tests for the `bdnd` CLI binary (`--help`, `crypto`, `config`, `completions`).

use std::process::Command;

fn bdnd_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_bdnd"))
}

#[test]
fn test_cli_help() {
    let out = bdnd_bin().arg("--help").output().expect("run bdnd --help");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("auth"));
    assert!(stdout.contains("upload"));
    assert!(stdout.contains("download"));
    assert!(stdout.contains("crypto"));
}

#[test]
fn test_cli_crypto_chunk_size_json() {
    let out = bdnd_bin()
        .args(["crypto", "chunk-size", "10GiB", "--json"])
        .output()
        .expect("run crypto chunk-size");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid json");
    assert_eq!(val["file_size"], 10_737_418_240u64);
    assert_eq!(val["chunk_size"], 16_777_216u64); // 16 MiB
}

#[test]
fn test_cli_crypto_devuid_deterministic() {
    let out = bdnd_bin()
        .args([
            "crypto",
            "devuid",
            "--pc-code",
            "A1B2C3D4E5F6478990123456789ABCDE",
            "--json",
        ])
        .output()
        .expect("run crypto devuid");
    assert!(out.status.success());
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid json");
    assert!(
        val["devuid"]
            .as_str()
            .is_some_and(|s| s.starts_with("BDIMXV2-O_"))
    );
}

#[test]
fn test_cli_config_show_json() {
    let tmp = std::env::temp_dir().join(format!("bdnd-cli-cfg-{}.toml", std::process::id()));
    std::fs::write(&tmp, "platform = \"linux\"\nmax_retries = 5\n").unwrap();
    let out = bdnd_bin()
        .args([
            "--config",
            tmp.to_str().unwrap(),
            "config",
            "show",
            "--json",
        ])
        .output()
        .expect("run config show");
    let _ = std::fs::remove_file(&tmp);
    assert!(out.status.success());
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid json");
    assert_eq!(val["config"]["platform"], "linux");
    assert_eq!(val["config"]["max_retries"], 5);
}

#[test]
fn test_cli_completions_powershell() {
    let out = bdnd_bin()
        .args(["completions", "powershell"])
        .output()
        .expect("run completions");
    assert!(out.status.success());
    assert!(!out.stdout.is_empty());
}
