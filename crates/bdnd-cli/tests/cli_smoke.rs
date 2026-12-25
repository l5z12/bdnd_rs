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
    assert!(stdout.contains("tui"));
    assert!(stdout.contains("auth"));
    assert!(stdout.contains("upload"));
    assert!(stdout.contains("download"));
    assert!(stdout.contains("crypto"));
}

#[test]
fn test_cli_subcommand_helps() {
    for args in [
        &["tui", "--help"][..],
        &["auth", "login", "--help"][..],
        &["share", "info", "--help"][..],
    ] {
        let out = bdnd_bin().args(args).output().expect("run --help");
        assert!(out.status.success(), "failed for {args:?}");
    }
    let auth_out = bdnd_bin()
        .args(["auth", "login", "--help"])
        .output()
        .unwrap();
    let auth_help = String::from_utf8_lossy(&auth_out.stdout);
    assert!(auth_help.contains("--open"));
    assert!(auth_help.contains("--no-qr"));
}

#[test]
fn test_cli_crypto_streaming_hashes_json() {
    let tmp = std::env::temp_dir().join(format!("bdnd-cli-hash-{}.bin", std::process::id()));
    std::fs::write(&tmp, b"hello baidu netdisk").unwrap();
    let path_str = tmp.to_str().unwrap();

    let md5_out = bdnd_bin()
        .args(["crypto", "md5", path_str, "--json"])
        .output()
        .unwrap();
    let slice_out = bdnd_bin()
        .args(["crypto", "slice-md5", path_str, "--json"])
        .output()
        .unwrap();
    let crc_out = bdnd_bin()
        .args(["crypto", "crc32", path_str, "--json"])
        .output()
        .unwrap();
    let _ = std::fs::remove_file(&tmp);

    assert!(md5_out.status.success());
    assert!(slice_out.status.success());
    assert!(crc_out.status.success());

    let md5_val: serde_json::Value = serde_json::from_slice(&md5_out.stdout).unwrap();
    let slice_val: serde_json::Value = serde_json::from_slice(&slice_out.stdout).unwrap();
    let crc_val: serde_json::Value = serde_json::from_slice(&crc_out.stdout).unwrap();
    // File is smaller than 256 KiB so md5 == slice_md5.
    assert_eq!(md5_val["md5"], slice_val["slice_md5"]);
    assert!(crc_val["crc32"].as_u64().is_some());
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

#[test]
fn test_cli_init_non_interactive_with_device_fields_json() {
    let tmp_dir = std::env::temp_dir().join(format!("bdnd-cli-init-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let cfg_path = tmp_dir.join("config.toml");
    let sess_path = tmp_dir.join("session.json");

    let help_out = bdnd_bin().args(["init", "--help"]).output().unwrap();
    assert!(help_out.status.success());

    let out = bdnd_bin()
        .args([
            "--config",
            cfg_path.to_str().unwrap(),
            "--session",
            sess_path.to_str().unwrap(),
            "--platform",
            "mac",
            "--eck",
            "1",
            "init",
            "--non-interactive",
            "--os-ver",
            "14.6.1",
            "--pc-code",
            "A1B2C3D4E5F6478990123456789ABCDE",
            "--mac",
            "AABBCCDDEEFF",
            "--json",
        ])
        .output()
        .expect("run bdnd init");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid json");
    let devuid = val["devuid"].as_str().unwrap();
    assert!(devuid.starts_with("BDIMXV2-O_"));
    assert!(devuid.contains("-M_AABBCCDDEEFF-"));
    assert!(
        val["user_agent"]
            .as_str()
            .unwrap()
            .contains("PC-Mac;14.6.1")
    );

    let show_out = bdnd_bin()
        .args([
            "--config",
            cfg_path.to_str().unwrap(),
            "config",
            "show",
            "--json",
        ])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&tmp_dir);
    assert!(show_out.status.success());
    let show: serde_json::Value = serde_json::from_slice(&show_out.stdout).unwrap();
    assert_eq!(show["config"]["platform"], "mac");
    assert_eq!(show["config"]["os_ver"], "14.6.1");
    assert_eq!(show["config"]["devuid"], devuid);
    assert_eq!(show["config"]["eck"], 1);
}
