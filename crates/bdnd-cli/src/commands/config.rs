use crate::cli::ConfigCommand;
use crate::config::CliConfig;
use crate::ui::theme::{print_json, print_kv_card, success};
use bdnd::{JsonFileSessionStore, Result};
use serde_json::json;
use std::path::Path;

pub fn run(action: ConfigCommand, cfg_path: &Path, cfg: &CliConfig, as_json: bool) -> Result<()> {
    let default_session = JsonFileSessionStore::default_path().ok();
    match action {
        ConfigCommand::Show => {
            if as_json {
                print_json(&json!({
                    "config_path": cfg_path,
                    "config": cfg,
                }))
            } else {
                let mut pairs = vec![
                    ("config", cfg_path.display().to_string()),
                    (
                        "session",
                        cfg.session_path
                            .as_deref()
                            .or(default_session.as_deref())
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| "<unset>".into()),
                    ),
                ];
                if let Some(ref p) = cfg.platform {
                    pairs.push(("platform", p.clone()));
                }
                if let Some(ref v) = cfg.os_ver {
                    pairs.push(("os_ver", v.clone()));
                }
                if let Some(ref v) = cfg.channel_id {
                    pairs.push(("channel_id", v.clone()));
                }
                if let Some(w) = cfg.win64 {
                    pairs.push(("win64", w.to_string()));
                }
                if let Some(ref d) = cfg.devuid {
                    pairs.push(("devuid", d.clone()));
                }
                if let Some(ref v) = cfg.app_ver {
                    pairs.push(("app_ver", v.clone()));
                }
                if let Some(ref v) = cfg.sdk_ver {
                    pairs.push(("sdk_ver", v.clone()));
                }
                if let Some(ref v) = cfg.kernel_ver {
                    pairs.push(("kernel_ver", v.clone()));
                }
                if let Some(ref p) = cfg.proxy {
                    pairs.push(("proxy", p.clone()));
                }
                if let Some(t) = cfg.timeout_secs {
                    pairs.push(("timeout", format!("{t}s")));
                }
                if let Some(r) = cfg.max_retries {
                    pairs.push(("max_retries", r.to_string()));
                }
                if let Some(rps) = cfg.rate_limit_rps {
                    pairs.push(("rate_limit", format!("{rps} req/s")));
                }
                if let Some(ref bw) = cfg.bandwidth_limit {
                    pairs.push(("bandwidth", format!("{bw}/s")));
                }
                if let Some(e) = cfg.eck {
                    pairs.push(("eck", e.to_string()));
                }
                if let Some(e) = cfg.ehps {
                    pairs.push(("ehps", e.to_string()));
                }
                if let Some(ref n) = cfg.ndut_fmt {
                    pairs.push(("ndut_fmt", n.clone()));
                }
                if let Some(c) = cfg.upload_concurrency {
                    pairs.push(("upload_concurrency", c.to_string()));
                }
                if let Some(c) = cfg.download_concurrency {
                    pairs.push(("download_concurrency", c.to_string()));
                }
                print_kv_card("Effective Configuration", &pairs);
                Ok(())
            }
        }
        ConfigCommand::Path => {
            if as_json {
                print_json(&json!({
                    "config_path": cfg_path,
                    "session_path": cfg.session_path.as_deref().or(default_session.as_deref()),
                    "checkpoint_dir": cfg.checkpoint_dir.clone().or_else(CliConfig::default_checkpoint_dir),
                }))
            } else {
                print_kv_card(
                    "Paths",
                    &[
                        ("config", cfg_path.display().to_string()),
                        (
                            "session",
                            cfg.session_path
                                .as_deref()
                                .or(default_session.as_deref())
                                .map(|p| p.display().to_string())
                                .unwrap_or_else(|| "<unset>".into()),
                        ),
                        (
                            "checkpoints",
                            cfg.checkpoint_dir
                                .clone()
                                .or_else(CliConfig::default_checkpoint_dir)
                                .map(|p| p.display().to_string())
                                .unwrap_or_else(|| "<unset>".into()),
                        ),
                    ],
                );
                Ok(())
            }
        }
        ConfigCommand::Init { force } => {
            if cfg_path.exists() && !force {
                return Err(bdnd::Error::Config(format!(
                    "{} already exists (pass --force to overwrite)",
                    cfg_path.display()
                )));
            }
            let starter = CliConfig {
                platform: Some("windows".to_owned()),
                timeout_secs: Some(60),
                max_retries: Some(3),
                eck: Some(0),
                upload_concurrency: Some(4),
                download_concurrency: Some(4),
                ..CliConfig::default()
            };
            starter.save(cfg_path)?;
            if as_json {
                print_json(&json!({ "created": cfg_path }))
            } else {
                println!(
                    "{} Wrote starter config to {}",
                    success("✓"),
                    cfg_path.display()
                );
                Ok(())
            }
        }
    }
}
