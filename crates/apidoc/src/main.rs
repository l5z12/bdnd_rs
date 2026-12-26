//! Standalone CLI for generating interactive API documentation portals directly from Rust ASTs.

use apidoc::config::parse_typed_status_mode;
use apidoc::{ApidocConfig, SiteWarning, generate_from_config, write_site_with_assets};
use std::fs;
use std::path::PathBuf;
use std::process;

fn main() {
    if let Err(err) = run() {
        eprintln!("apidoc error: {err}");
        process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut config_path: Option<PathBuf> = None;
    let mut crate_override: Option<PathBuf> = None;
    let mut out_override: Option<PathBuf> = None;
    let mut catalog_override: Option<PathBuf> = None;
    let mut extra_script_override: Option<PathBuf> = None;
    let mut logo_override: Option<PathBuf> = None;
    let mut repo_override: Option<String> = None;
    let mut warning_overrides: Vec<String> = Vec::new();
    let mut show_typed_override: Option<String> = None;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                println!(
                    "Usage: apidoc [OPTIONS]\n\
                     \n\
                     Options:\n\
                       --config <path>                Path to apidoc.toml (auto-loads ./apidoc.toml if present)\n\
                       --crate <dir>                  Override target Rust crate directory\n\
                       --out <dir>                    Override output directory (default: site)\n\
                       --catalog <path>               Override Markdown endpoint catalog path\n\
                       --extra-script <path>          Override extra JavaScript plugin path\n\
                       --logo <path>                  Override brand logo image path\n\
                       --repository <url>             Override source repository URL for header button\n\
                       --warning <text>               Add a site-wide warning banner (repeatable)\n\
                       --show-typed <auto|always|never>  Control typed-vs-cataloged UI visibility (default: auto)\n\
                       -h, --help                     Print this help message"
                );
                return Ok(());
            }
            "--config" if i + 1 < args.len() => {
                config_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--crate" if i + 1 < args.len() => {
                crate_override = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--out" if i + 1 < args.len() => {
                out_override = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--catalog" if i + 1 < args.len() => {
                catalog_override = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--extra-script" if i + 1 < args.len() => {
                extra_script_override = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--logo" if i + 1 < args.len() => {
                logo_override = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--repository" if i + 1 < args.len() => {
                repo_override = Some(args[i + 1].clone());
                i += 2;
            }
            "--warning" if i + 1 < args.len() => {
                warning_overrides.push(args[i + 1].clone());
                i += 2;
            }
            "--show-typed" if i + 1 < args.len() => {
                show_typed_override = Some(args[i + 1].clone());
                i += 2;
            }
            other => {
                return Err(format!(
                    "unknown or incomplete argument `{other}` (use --help)"
                ));
            }
        }
    }

    let mut cfg = if let Some(path) = config_path {
        ApidocConfig::load(&path)?
    } else {
        let default_cfg = PathBuf::from("apidoc.toml");
        if default_cfg.exists() {
            ApidocConfig::load(&default_cfg)?
        } else {
            ApidocConfig {
                crate_path: PathBuf::from("."),
                ..ApidocConfig::default()
            }
        }
    };

    if let Some(p) = crate_override {
        cfg.crate_path = p;
    }
    if let Some(p) = out_override {
        cfg.out_dir = Some(p);
    }
    if let Some(p) = catalog_override {
        cfg.catalog = Some(p);
    }
    if let Some(p) = extra_script_override {
        cfg.extra_script = Some(p);
    }
    if let Some(p) = logo_override {
        cfg.logo = Some(p);
    }
    if let Some(url) = repo_override {
        cfg.repository = Some(url);
    }
    for msg in warning_overrides {
        if !msg.trim().is_empty() {
            cfg.warnings.push(SiteWarning {
                title: String::new(),
                message: msg,
                level: "warning".to_owned(),
                dismissible: true,
            });
        }
    }
    if let Some(mode) = show_typed_override {
        cfg.show_typed_status = parse_typed_status_mode(&mode)?;
    }

    let out_dir = cfg.out_dir.clone().unwrap_or_else(|| PathBuf::from("site"));
    let extra_script = match cfg.extra_script {
        Some(ref path) if path.exists() => Some(
            fs::read_to_string(path)
                .map_err(|err| format!("failed to read {}: {err}", path.display()))?,
        ),
        _ => None,
    };
    let logo_asset = match cfg.logo {
        Some(ref path) if path.exists() => {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| {
                    e.chars()
                        .filter(|c| c.is_ascii_alphanumeric())
                        .collect::<String>()
                        .to_ascii_lowercase()
                })
                .filter(|e| !e.is_empty())
                .unwrap_or_else(|| "svg".to_owned());
            let bytes = fs::read(path)
                .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
            Some((format!("logo.{ext}"), bytes))
        }
        _ => None,
    };
    let logo_arg = logo_asset
        .as_ref()
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()));

    let spec = generate_from_config(&cfg)?;
    let typed_count = spec
        .endpoints
        .iter()
        .filter(|e| e.status == "typed")
        .count();
    write_site_with_assets(&spec, &out_dir, extra_script.as_deref(), logo_arg)
        .map_err(|err| format!("failed to write {}: {err}", out_dir.display()))?;

    println!(
        "Generated {} ({} total endpoints: {} typed in Rust, {} cataloged; {} profiles; {} tokens; {} constants; {} schemas; {} algorithms; {} workflows)",
        out_dir.display(),
        spec.endpoints.len(),
        typed_count,
        spec.endpoints.len().saturating_sub(typed_count),
        spec.profiles.len(),
        spec.tokens.len(),
        spec.constants.len(),
        spec.schemas.len(),
        spec.algorithms.len(),
        spec.workflows.len()
    );

    Ok(())
}
