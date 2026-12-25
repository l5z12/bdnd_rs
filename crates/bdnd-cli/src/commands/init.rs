//! Interactive and scriptable `bdnd init` device-identity and configuration wizard.

use crate::cli::{AuthCommand, InitArgs};
use crate::commands::auth;
use crate::config::{CliConfig, parse_platform};
use crate::ui::prompts::render_config;
use crate::ui::theme::{
    accent, badge_vip, info, muted, parse_byte_size, print_json, print_kv_card, success, warn,
};
use bdnd::{Bdnd, Error, JsonFileSessionStore, Result, SessionStore, generate_random_devuid};
use bdnd_core::crypto::{DevUid, PcGuid};
use bdnd_core::profile::TransportProfile;
use bdnd_core::types::Platform;
use inquire::{Confirm, Select, Text};
use serde_json::json;
use std::io::IsTerminal;
use std::path::Path;

fn random_hex_upper(len_bytes: usize) -> Result<String> {
    let mut buf = vec![0u8; len_bytes];
    getrandom::getrandom(&mut buf)
        .map_err(|e| Error::Config(format!("failed to generate random bytes: {e}")))?;
    Ok(hex::encode_upper(buf))
}

fn platform_label(p: Platform) -> &'static str {
    match p {
        Platform::Windows => "windows",
        Platform::Mac => "mac",
        Platform::Linux
        | Platform::LinuxAarch64
        | Platform::LinuxLoong64
        | Platform::LinuxMips64el => "linux",
    }
}

fn build_devuid_from_args(args: &InitArgs, platform: Platform) -> Result<DevUid> {
    if let Some(ref raw) = args.devuid {
        return Ok(DevUid::from_raw(raw.trim().to_owned()));
    }
    if let Some(ref pc_code) = args.pc_code {
        let mac = match args.mac {
            Some(ref m) => m.trim().to_ascii_uppercase(),
            None => random_hex_upper(6)?,
        };
        let vol = match args.vol {
            Some(ref v) => v.trim().to_ascii_uppercase(),
            None => random_hex_upper(4)?,
        };
        let guid = PcGuid {
            cpu: args.cpu.trim().to_owned(),
            disk: args.disk.trim().to_owned(),
            mac,
            vol,
        };
        return Ok(DevUid::generate(
            &pc_code.trim().to_ascii_uppercase(),
            &guid,
        )?);
    }
    generate_random_devuid(platform)
}

async fn sync_existing_session_config(
    session_path: &Path,
    new_cfg: &bdnd_core::ClientConfig,
) -> Result<bool> {
    let store = JsonFileSessionStore::new(session_path.to_path_buf());
    let Some(mut profile) = store.load().await? else {
        return Ok(false);
    };
    profile.client_config = new_cfg.clone();
    store.save(&profile).await?;
    Ok(true)
}

async fn prompt_sign_in(
    client: &Bdnd,
    has_session: bool,
    rc: inquire::ui::RenderConfig<'static>,
) -> Result<()> {
    let choices = if has_session {
        vec![
            "Skip for now",
            "QR code login",
            "Cookie login",
            "Passport (BDUSS + ptoken) login",
            "Refresh current session",
        ]
    } else {
        vec![
            "QR code login",
            "Cookie login",
            "Passport (BDUSS + ptoken) login",
            "Skip for now",
        ]
    };
    let choice = Select::new("Sign in now?", choices)
        .without_filtering()
        .with_render_config(rc)
        .prompt()
        .map_err(|_| Error::Cancelled)?;

    match choice {
        "QR code login" => {
            auth::run(
                client,
                AuthCommand::Login {
                    save_qr: None,
                    open: false,
                    no_qr: false,
                    timeout: 180,
                },
                false,
            )
            .await
        }
        "Cookie login" => {
            auth::run(
                client,
                AuthCommand::Cookies {
                    bduss: None,
                    stoken: None,
                },
                false,
            )
            .await
        }
        "Passport (BDUSS + ptoken) login" => {
            auth::run(
                client,
                AuthCommand::Passport {
                    bduss: None,
                    ptoken: None,
                },
                false,
            )
            .await
        }
        "Refresh current session" => auth::run(client, AuthCommand::Refresh, false).await,
        _ => Ok(()),
    }
}

pub async fn run(
    args: InitArgs,
    cfg_path: &Path,
    mut cfg: CliConfig,
    yes: bool,
    verbose: bool,
    as_json: bool,
) -> Result<()> {
    let interactive = !args.non_interactive && !yes && !as_json && std::io::stdin().is_terminal();

    let session_path = match cfg.session_path {
        Some(ref p) => p.clone(),
        None => JsonFileSessionStore::default_path()?,
    };

    if !interactive {
        if cfg_path.exists() && !args.force && !yes {
            return Err(Error::Config(format!(
                "{} already exists (pass --force or --yes to update)",
                cfg_path.display()
            )));
        }
        let platform = match cfg.platform {
            Some(ref p) => parse_platform(p)?,
            None => CliConfig::detect_host_platform(),
        };
        cfg.platform = Some(platform_label(platform).to_owned());
        if let Some(v) = args.os_ver.clone() {
            cfg.os_ver = Some(v);
        } else if cfg.os_ver.is_none() {
            cfg.os_ver = Some(CliConfig::default_os_ver(platform).to_owned());
        }
        if let Some(v) = args.channel_id.clone() {
            cfg.channel_id = Some(v);
        }
        if let Some(w) = args.win64 {
            cfg.win64 = Some(w);
        } else if platform == Platform::Windows && cfg.win64.is_none() {
            cfg.win64 = Some(true);
        }
        if let Some(v) = args.app_ver.clone() {
            cfg.app_ver = Some(v);
        }
        if let Some(v) = args.sdk_ver.clone() {
            cfg.sdk_ver = Some(v);
        }
        if let Some(v) = args.kernel_ver.clone() {
            cfg.kernel_ver = Some(v);
        }
        if args.devuid.is_some() || args.pc_code.is_some() || cfg.devuid.is_none() {
            let devuid = build_devuid_from_args(&args, platform)?;
            cfg.devuid = Some(devuid.as_str().to_owned());
        }
        if let Some(e) = args.ehps {
            cfg.ehps = Some(e);
        } else if cfg.ehps.is_none() {
            cfg.ehps = Some(0);
        }
        if cfg.eck.is_none() {
            cfg.eck = Some(0);
        }
        if let Some(ref n) = args.ndut_fmt {
            cfg.ndut_fmt = if n.trim().is_empty() {
                None
            } else {
                Some(n.trim().to_owned())
            };
        }
        if let Some(c) = args.upload_concurrency {
            cfg.upload_concurrency = Some(c.max(1));
        } else if cfg.upload_concurrency.is_none() {
            cfg.upload_concurrency = Some(4);
        }
        if let Some(c) = args.download_concurrency {
            cfg.download_concurrency = Some(c.max(1));
        } else if cfg.download_concurrency.is_none() {
            cfg.download_concurrency = Some(4);
        }
        if cfg.timeout_secs.is_none() {
            cfg.timeout_secs = Some(60);
        }
        if cfg.max_retries.is_none() {
            cfg.max_retries = Some(3);
        }

        cfg.save(cfg_path)?;
        let client = cfg.to_builder(verbose)?.build()?;
        let effective = client.config().await;
        let synced = sync_existing_session_config(&session_path, &effective).await?;
        let user_agent = TransportProfile::PanDesktop.user_agent(&effective);

        if as_json {
            return print_json(&json!({
                "config_path": cfg_path,
                "session_path": session_path,
                "session_synced": synced,
                "devuid": effective.devuid.as_str(),
                "user_agent": user_agent,
                "config": cfg,
            }));
        }

        println!("{}", success("Configuration saved"));
        print_kv_card(
            "Device & Client Configuration",
            &[
                ("config", cfg_path.display().to_string()),
                ("platform", effective.platform.to_string()),
                ("os_ver", effective.os_ver),
                ("channel_id", effective.channel_id),
                ("devuid", effective.devuid.to_string()),
                ("user_agent", user_agent),
                ("eck", effective.eck.to_string()),
                (
                    "session",
                    if synced {
                        "updated".into()
                    } else {
                        "unchanged".into()
                    },
                ),
            ],
        );
        return Ok(());
    }

    // Interactive setup wizard
    let rc = render_config();
    let existing_session = JsonFileSessionStore::new(session_path.clone())
        .load()
        .await?
        .and_then(|p| p.session);

    let cfg_state = if cfg_path.exists() {
        info("exists")
    } else {
        muted("not created yet")
    };
    let sess_state = match existing_session {
        Some(ref s) => format!("uk={}, {}", s.uk, badge_vip(s.vip, s.vip_level)),
        None => muted("not signed in yet"),
    };

    println!("\n{}", accent("Baidu Netdisk CLI — Device & Client Setup"));
    println!(
        "{} {}  ({})",
        muted("Config: "),
        cfg_path.display(),
        cfg_state
    );
    println!(
        "{} {}  ({})\n",
        muted("Session:"),
        session_path.display(),
        sess_state
    );

    if cfg_path.exists() && !args.force {
        let choices = if existing_session.is_none() {
            vec![
                "Sign in now (keep existing config.toml)",
                "Update device & client config",
                "Cancel",
            ]
        } else {
            vec![
                "Update device & client config",
                "Sign in / switch account (keep existing config.toml)",
                "Refresh current session tokens",
                "Cancel",
            ]
        };
        let action = Select::new(
            "config.toml already exists. What would you like to do?",
            choices,
        )
        .without_filtering()
        .with_render_config(rc)
        .prompt()
        .map_err(|_| Error::Cancelled)?;

        match action {
            "Sign in now (keep existing config.toml)" => {
                let client = cfg.to_builder(verbose)?.build_and_load().await?;
                return prompt_sign_in(&client, false, rc).await;
            }
            "Sign in / switch account (keep existing config.toml)" => {
                let client = cfg.to_builder(verbose)?.build_and_load().await?;
                return prompt_sign_in(&client, true, rc).await;
            }
            "Refresh current session tokens" => {
                let client = cfg.to_builder(verbose)?.build_and_load().await?;
                return auth::run(&client, AuthCommand::Refresh, false).await;
            }
            "Update device & client config" => {}
            _ => {
                println!("{}", muted("Aborted."));
                return Ok(());
            }
        }
    }

    // 1. Platform
    let current_plat = cfg
        .platform
        .as_deref()
        .and_then(|s| parse_platform(s).ok())
        .unwrap_or_else(CliConfig::detect_host_platform);
    let plat_choices = vec!["Windows", "macOS", "Linux"];
    let plat_default = match current_plat {
        Platform::Windows => 0,
        Platform::Mac => 1,
        Platform::Linux
        | Platform::LinuxAarch64
        | Platform::LinuxLoong64
        | Platform::LinuxMips64el => 2,
    };
    let plat_sel = Select::new("Desktop platform to emulate:", plat_choices)
        .with_starting_cursor(plat_default)
        .without_filtering()
        .with_render_config(rc)
        .prompt()
        .map_err(|_| Error::Cancelled)?;
    let platform = match plat_sel {
        "macOS" => Platform::Mac,
        "Linux" => Platform::Linux,
        _ => Platform::Windows,
    };
    cfg.platform = Some(platform_label(platform).to_owned());

    // 2. OS version
    let default_os_ver = args
        .os_ver
        .clone()
        .or_else(|| {
            if platform == current_plat {
                cfg.os_ver.clone()
            } else {
                None
            }
        })
        .unwrap_or_else(|| CliConfig::default_os_ver(platform).to_owned());
    let os_ver = Text::new("OS version string:")
        .with_default(&default_os_ver)
        .with_render_config(rc)
        .prompt()
        .map_err(|_| Error::Cancelled)?;
    cfg.os_ver = Some(os_ver.trim().to_owned());

    // 3. 64-bit Windows flag
    if platform == Platform::Windows {
        let win64 = Confirm::new("Report 64-bit Windows (win64=1)?")
            .with_default(args.win64.or(cfg.win64).unwrap_or(true))
            .with_render_config(rc)
            .prompt()
            .map_err(|_| Error::Cancelled)?;
        cfg.win64 = Some(win64);
    }

    // 4. Device ID (devuid)
    let mut dev_choices = Vec::new();
    let has_existing_devuid = cfg.devuid.as_deref().is_some_and(|s| !s.is_empty());
    if has_existing_devuid {
        dev_choices.push("Keep existing devuid");
    }
    dev_choices.push("Generate random valid devuid (Recommended)");
    dev_choices.push("Generate from hardware fingerprint (pc_code / CPU / disk / MAC / vol)");
    dev_choices.push("Paste existing devuid (BDIMXV2-O_...)");

    let dev_choice = Select::new("Device identifier (devuid):", dev_choices)
        .without_filtering()
        .with_render_config(rc)
        .prompt()
        .map_err(|_| Error::Cancelled)?;

    if dev_choice.starts_with("Keep") {
        // leave cfg.devuid intact
    } else if dev_choice.starts_with("Generate random") {
        let devuid = generate_random_devuid(platform)?;
        cfg.devuid = Some(devuid.as_str().to_owned());
    } else if dev_choice.starts_with("Generate from hardware") {
        let rand_pc = args.pc_code.clone().unwrap_or(random_hex_upper(16)?);
        let rand_mac = args.mac.clone().unwrap_or(random_hex_upper(6)?);
        let rand_vol = args.vol.clone().unwrap_or(random_hex_upper(4)?);

        let pc_code = Text::new("pc_code (32 uppercase hex chars):")
            .with_default(&rand_pc)
            .with_render_config(rc)
            .prompt()
            .map_err(|_| Error::Cancelled)?;
        let cpu = Text::new("CPU serial:")
            .with_default(&args.cpu)
            .with_render_config(rc)
            .prompt()
            .map_err(|_| Error::Cancelled)?;
        let disk = Text::new("Disk serial:")
            .with_default(&args.disk)
            .with_render_config(rc)
            .prompt()
            .map_err(|_| Error::Cancelled)?;
        let mac = Text::new("MAC address (12 uppercase hex, no colons):")
            .with_default(&rand_mac)
            .with_render_config(rc)
            .prompt()
            .map_err(|_| Error::Cancelled)?;
        let vol = Text::new("Volume serial (8 uppercase hex):")
            .with_default(&rand_vol)
            .with_render_config(rc)
            .prompt()
            .map_err(|_| Error::Cancelled)?;

        let guid = PcGuid {
            cpu: cpu.trim().to_owned(),
            disk: disk.trim().to_owned(),
            mac: mac.trim().to_ascii_uppercase(),
            vol: vol.trim().to_ascii_uppercase(),
        };
        let devuid = DevUid::generate(&pc_code.trim().to_ascii_uppercase(), &guid)?;
        cfg.devuid = Some(devuid.as_str().to_owned());
    } else {
        let raw = Text::new("Paste devuid (BDIMXV2-O_...):")
            .with_render_config(rc)
            .prompt()
            .map_err(|_| Error::Cancelled)?;
        let candidate = DevUid::from_raw(raw.trim().to_owned());
        if !candidate.verify_crc32() {
            println!(
                "{} CRC-32 checksum did not verify against the BDIMXV2-O_ format.",
                warn("warn:")
            );
            let keep = Confirm::new("Save this devuid anyway?")
                .with_default(false)
                .with_render_config(rc)
                .prompt()
                .map_err(|_| Error::Cancelled)?;
            if !keep {
                return Err(Error::Cancelled);
            }
        }
        cfg.devuid = Some(candidate.as_str().to_owned());
    }

    // 5. Optional advanced client version fields
    let customize_adv = Confirm::new("Customize client versions & channel_id (advanced)?")
        .with_default(false)
        .with_render_config(rc)
        .prompt()
        .map_err(|_| Error::Cancelled)?;
    if customize_adv {
        let app_ver = Text::new("app_ver:")
            .with_default(
                args.app_ver
                    .as_deref()
                    .or(cfg.app_ver.as_deref())
                    .unwrap_or(bdnd_core::profile::DEFAULT_APP_VER),
            )
            .with_render_config(rc)
            .prompt()
            .map_err(|_| Error::Cancelled)?;
        let sdk_ver = Text::new("sdk_ver:")
            .with_default(
                args.sdk_ver
                    .as_deref()
                    .or(cfg.sdk_ver.as_deref())
                    .unwrap_or(bdnd_core::profile::DEFAULT_SDK_VER),
            )
            .with_render_config(rc)
            .prompt()
            .map_err(|_| Error::Cancelled)?;
        let kernel_ver = Text::new("kernel_ver:")
            .with_default(
                args.kernel_ver
                    .as_deref()
                    .or(cfg.kernel_ver.as_deref())
                    .unwrap_or(bdnd_core::profile::DEFAULT_KERNEL_VER),
            )
            .with_render_config(rc)
            .prompt()
            .map_err(|_| Error::Cancelled)?;
        let channel_id = Text::new("channel_id:")
            .with_default(
                args.channel_id
                    .as_deref()
                    .or(cfg.channel_id.as_deref())
                    .unwrap_or(platform.default_channel_id()),
            )
            .with_render_config(rc)
            .prompt()
            .map_err(|_| Error::Cancelled)?;
        let ndut = Text::new("ndut_fmt (optional, leave empty to omit):")
            .with_default(
                args.ndut_fmt
                    .as_deref()
                    .or(cfg.ndut_fmt.as_deref())
                    .unwrap_or(""),
            )
            .with_render_config(rc)
            .prompt()
            .map_err(|_| Error::Cancelled)?;

        cfg.app_ver = Some(app_ver.trim().to_owned());
        cfg.sdk_ver = Some(sdk_ver.trim().to_owned());
        cfg.kernel_ver = Some(kernel_ver.trim().to_owned());
        cfg.channel_id = Some(channel_id.trim().to_owned());
        cfg.ndut_fmt = if ndut.trim().is_empty() {
            None
        } else {
            Some(ndut.trim().to_owned())
        };
    }

    // 6. Transit encryption & HTTPS locate flags
    let eck_choices = vec![
        "0 — Plaintext CDN URLs",
        "1 — Transit-encrypted CDN URLs (AES decrypted locally)",
    ];
    let eck_sel = Select::new("CDN transit encryption (eck):", eck_choices)
        .with_starting_cursor(usize::from(cfg.eck.unwrap_or(0) == 1))
        .without_filtering()
        .with_render_config(rc)
        .prompt()
        .map_err(|_| Error::Cancelled)?;
    cfg.eck = Some(u8::from(eck_sel.starts_with('1')));

    let ehps_choices = vec![
        "0 — Default HTTP/CDN locate",
        "1 — Prefer HTTPS locate (ehps=1)",
    ];
    let ehps_sel = Select::new("PCS locate HTTPS flag (ehps):", ehps_choices)
        .with_starting_cursor(usize::from(args.ehps.or(cfg.ehps).unwrap_or(0) == 1))
        .without_filtering()
        .with_render_config(rc)
        .prompt()
        .map_err(|_| Error::Cancelled)?;
    cfg.ehps = Some(u8::from(ehps_sel.starts_with('1')));

    // 7. Transfer concurrency, proxy & bandwidth cap
    let up_default = args
        .upload_concurrency
        .or(cfg.upload_concurrency)
        .unwrap_or(4)
        .to_string();
    let up_str = Text::new("Upload chunk concurrency:")
        .with_default(&up_default)
        .with_render_config(rc)
        .prompt()
        .map_err(|_| Error::Cancelled)?;
    cfg.upload_concurrency = Some(up_str.trim().parse::<usize>().unwrap_or(4).max(1));

    let dl_default = args
        .download_concurrency
        .or(cfg.download_concurrency)
        .unwrap_or(4)
        .to_string();
    let dl_str = Text::new("Download range concurrency:")
        .with_default(&dl_default)
        .with_render_config(rc)
        .prompt()
        .map_err(|_| Error::Cancelled)?;
    cfg.download_concurrency = Some(dl_str.trim().parse::<usize>().unwrap_or(4).max(1));

    let proxy = Text::new("HTTP/HTTPS/SOCKS proxy URL (optional):")
        .with_default(cfg.proxy.as_deref().unwrap_or(""))
        .with_render_config(rc)
        .prompt()
        .map_err(|_| Error::Cancelled)?;
    cfg.proxy = if proxy.trim().is_empty() {
        None
    } else {
        Some(proxy.trim().to_owned())
    };

    let bw = Text::new("Transfer bandwidth limit (e.g. 10M, 512KiB; empty = unlimited):")
        .with_default(cfg.bandwidth_limit.as_deref().unwrap_or(""))
        .with_render_config(rc)
        .prompt()
        .map_err(|_| Error::Cancelled)?;
    if bw.trim().is_empty() {
        cfg.bandwidth_limit = None;
    } else {
        let _ = parse_byte_size(bw.trim())
            .map_err(|e| Error::Config(format!("invalid bandwidth limit `{}`: {e}", bw.trim())))?;
        cfg.bandwidth_limit = Some(bw.trim().to_owned());
    }

    if cfg.timeout_secs.is_none() {
        cfg.timeout_secs = Some(60);
    }
    if cfg.max_retries.is_none() {
        cfg.max_retries = Some(3);
    }

    cfg.save(cfg_path)?;
    let client = cfg.to_builder(verbose)?.build_and_load().await?;
    let effective = client.config().await;
    let synced = sync_existing_session_config(&session_path, &effective).await?;
    let user_agent = TransportProfile::PanDesktop.user_agent(&effective);

    println!("\n{}", success("✓ Configuration saved"));
    print_kv_card(
        "Device & Client Configuration",
        &[
            ("config", cfg_path.display().to_string()),
            ("platform", effective.platform.to_string()),
            ("os_ver", effective.os_ver),
            ("channel_id", effective.channel_id),
            ("devuid", effective.devuid.to_string()),
            ("user_agent", user_agent),
            ("eck", effective.eck.to_string()),
            ("ehps", effective.ehps.to_string()),
            (
                "concurrency",
                format!(
                    "up={} / down={}",
                    cfg.upload_concurrency.unwrap_or(4),
                    cfg.download_concurrency.unwrap_or(4)
                ),
            ),
            (
                "session",
                if synced {
                    info("synced existing session.json")
                } else {
                    muted("not signed in yet")
                },
            ),
        ],
    );

    // 8. Optional immediate sign-in
    println!();
    prompt_sign_in(&client, synced, rc).await
}
