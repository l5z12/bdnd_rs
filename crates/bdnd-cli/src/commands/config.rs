use crate::cli::ConfigCommand;
use crate::config::CliConfig;
use crate::output::print_json;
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
                println!("Config file: {}", cfg_path.display());
                println!(
                    "Session:     {}",
                    cfg.session_path
                        .as_deref()
                        .or(default_session.as_deref())
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "<unset>".into())
                );
                if let Some(ref p) = cfg.platform {
                    println!("Platform:    {p}");
                }
                if let Some(ref p) = cfg.proxy {
                    println!("Proxy:       {p}");
                }
                if let Some(t) = cfg.timeout_secs {
                    println!("Timeout:     {t}s");
                }
                if let Some(r) = cfg.max_retries {
                    println!("Max retries: {r}");
                }
                if let Some(rps) = cfg.rate_limit_rps {
                    println!("Rate limit:  {rps} req/s");
                }
                if let Some(ref bw) = cfg.bandwidth_limit {
                    println!("Bandwidth:   {bw}/s");
                }
                if let Some(e) = cfg.eck {
                    println!("eck:         {e}");
                }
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
                println!("config:      {}", cfg_path.display());
                println!(
                    "session:     {}",
                    cfg.session_path
                        .as_deref()
                        .or(default_session.as_deref())
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "<unset>".into())
                );
                println!(
                    "checkpoints: {}",
                    cfg.checkpoint_dir
                        .clone()
                        .or_else(CliConfig::default_checkpoint_dir)
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "<unset>".into())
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
                println!("Wrote starter config to {}", cfg_path.display());
                Ok(())
            }
        }
    }
}
