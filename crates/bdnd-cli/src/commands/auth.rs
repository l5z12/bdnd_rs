use crate::cli::AuthCommand;
use crate::ui::progress::spinner;
use crate::ui::prompts::{prompt_cookies, prompt_passport};
use crate::ui::qr::QrMatrix;
use crate::ui::theme::{
    accent, badge_vip, colors_enabled, mask_secret, muted, print_json, print_kv_card, success, warn,
};
use bdnd::{Bdnd, CancelToken, Error, QrPollStatus, Result};
use serde_json::json;
use std::io::IsTerminal;
use std::time::Duration;

const MAX_QR_REFRESHES: usize = 3;

pub async fn run(client: &Bdnd, action: AuthCommand, as_json: bool) -> Result<()> {
    match action {
        AuthCommand::Login {
            save_qr,
            open,
            no_qr,
            timeout,
        } => {
            let cancel = CancelToken::new();
            let cancel_sig = cancel.clone();
            tokio::spawn(async move {
                let _ = tokio::signal::ctrl_c().await;
                cancel_sig.cancel();
            });

            let interactive = !as_json && std::io::stderr().is_terminal();
            let mut attempt = 0usize;
            let sess = loop {
                attempt += 1;
                let auth_svc = client.auth();
                let qr = tokio::select! {
                    biased;
                    _ = cancel.cancelled() => return Err(Error::Cancelled),
                    res = auth_svc.start_qr_login() => res?,
                };
                let img_url = qr.qr_url();

                let want_png = save_qr.is_some() || open || (!no_qr && !as_json);
                let png_bytes = if want_png {
                    let fetched = tokio::select! {
                        biased;
                        _ = cancel.cancelled() => return Err(Error::Cancelled),
                        res = qr.qr_png_bytes() => res,
                    };
                    match fetched {
                        Ok(b) => Some(b),
                        Err(e) => {
                            if !as_json {
                                eprintln!("{} Could not download QR PNG: {e}", warn("warn:"));
                            }
                            None
                        }
                    }
                } else {
                    None
                };

                if let Some(ref png) = png_bytes {
                    if let Some(ref path) = save_qr {
                        tokio::fs::write(path, png).await?;
                        if !as_json {
                            eprintln!("Saved QR image to {}", path.display());
                        }
                    }
                    if open {
                        let target = if let Some(ref path) = save_qr {
                            path.clone()
                        } else {
                            let tmp = std::env::temp_dir()
                                .join(format!("bdnd-login-qr-{}.png", std::process::id()));
                            tokio::fs::write(&tmp, png).await?;
                            tmp
                        };
                        if let Err(e) = open::that(&target)
                            && !as_json
                        {
                            eprintln!("{} Failed to open image viewer: {e}", warn("warn:"));
                        }
                    }
                }

                if !no_qr && !as_json {
                    if let Some(ref png) = png_bytes {
                        match QrMatrix::from_png_bytes(png) {
                            Ok(matrix) => {
                                eprintln!(
                                    "\n{}",
                                    accent("Scan with the Baidu Netdisk mobile app:")
                                );
                                if colors_enabled() || std::io::stderr().is_terminal() {
                                    eprint!("{}", matrix.render_ansi(2));
                                } else {
                                    eprint!("{}", matrix.render_plain(2));
                                }
                            }
                            Err(e) => {
                                eprintln!(
                                    "{} Could not decode QR image for terminal: {e}",
                                    warn("warn:")
                                );
                            }
                        }
                    }
                    eprintln!("{} {img_url}", muted("QR URL:"));
                } else if !as_json {
                    eprintln!("Scan QR code URL: {img_url}");
                }

                let sp = spinner("Waiting for phone scan (Ctrl-C to cancel)...", as_json);
                let res = qr
                    .wait_for_login(Duration::from_secs(timeout), Some(&cancel), |st| match st {
                        QrPollStatus::Scanned => {
                            sp.set_message("QR scanned - confirm login in the app...");
                        }
                        QrPollStatus::Confirmed { .. } => {
                            sp.set_message("Confirmed - bootstrapping signed session...");
                        }
                        _ => {}
                    })
                    .await;

                match res {
                    Ok(sess) => {
                        sp.finish_and_clear();
                        break sess;
                    }
                    Err(Error::QrExpired) if interactive && attempt <= MAX_QR_REFRESHES => {
                        sp.finish_and_clear();
                        eprintln!(
                            "{}",
                            warn(&format!(
                                "QR code expired - refreshing ({attempt}/{MAX_QR_REFRESHES})..."
                            ))
                        );
                        continue;
                    }
                    Err(err) => {
                        sp.finish_and_clear();
                        return Err(err);
                    }
                }
            };

            if as_json {
                print_json(&json!({
                    "uk": sess.uk,
                    "vip": sess.vip.as_u8(),
                    "vip_level": sess.vip_level,
                    "bduss": mask_secret(&sess.cookies.bduss),
                }))
            } else {
                println!("{}", success("Login complete"));
                print_kv_card(
                    "Session Saved",
                    &[
                        ("uk", sess.uk.to_string()),
                        ("tier", badge_vip(sess.vip, sess.vip_level)),
                        ("bduss", mask_secret(&sess.cookies.bduss)),
                    ],
                );
                Ok(())
            }
        }
        AuthCommand::Cookies { bduss, stoken } => {
            let (bduss, stoken) = match (bduss, stoken) {
                (Some(b), Some(s)) => (b, s),
                (b_opt, s_opt) => {
                    let (pb, ps) = prompt_cookies()?;
                    (b_opt.unwrap_or(pb), s_opt.unwrap_or(ps))
                }
            };
            let sp = spinner("Bootstrapping session from cookies...", as_json);
            let res = client.auth().login_with_cookies(&bduss, &stoken).await;
            sp.finish_and_clear();
            let sess = res?;
            if as_json {
                print_json(&json!({
                    "uk": sess.uk,
                    "vip": sess.vip.as_u8(),
                    "vip_level": sess.vip_level,
                    "bduss": mask_secret(&sess.cookies.bduss),
                }))
            } else {
                println!("{}", success("Session bootstrapped and saved"));
                print_kv_card(
                    "Session Saved",
                    &[
                        ("uk", sess.uk.to_string()),
                        ("tier", badge_vip(sess.vip, sess.vip_level)),
                        ("bduss", mask_secret(&sess.cookies.bduss)),
                    ],
                );
                Ok(())
            }
        }
        AuthCommand::Passport { bduss, ptoken } => {
            let (bduss, ptoken) = match (bduss, ptoken) {
                (Some(b), Some(p)) => (b, p),
                (b_opt, p_opt) => {
                    let (pb, pp) = prompt_passport()?;
                    (b_opt.unwrap_or(pb), p_opt.unwrap_or(pp))
                }
            };
            let sp = spinner("Exchanging passport token...", as_json);
            let res = client.auth().login_with_bduss_ptoken(&bduss, &ptoken).await;
            sp.finish_and_clear();
            let sess = res?;
            if as_json {
                print_json(&json!({
                    "uk": sess.uk,
                    "vip": sess.vip.as_u8(),
                    "vip_level": sess.vip_level,
                    "bduss": mask_secret(&sess.cookies.bduss),
                }))
            } else {
                println!("{}", success("Passport exchanged and session saved"));
                print_kv_card(
                    "Session Saved",
                    &[
                        ("uk", sess.uk.to_string()),
                        ("tier", badge_vip(sess.vip, sess.vip_level)),
                        ("bduss", mask_secret(&sess.cookies.bduss)),
                    ],
                );
                Ok(())
            }
        }
        AuthCommand::Refresh => {
            let sp = spinner("Refreshing session state...", as_json);
            let res = client.auth().refresh_session().await;
            sp.finish_and_clear();
            let sess = res?;
            if as_json {
                print_json(&json!({
                    "uk": sess.uk,
                    "vip": sess.vip.as_u8(),
                    "vip_level": sess.vip_level,
                }))
            } else {
                println!("{}", success("Session refreshed"));
                print_kv_card(
                    "Session",
                    &[
                        ("uk", sess.uk.to_string()),
                        ("tier", badge_vip(sess.vip, sess.vip_level)),
                    ],
                );
                Ok(())
            }
        }
        AuthCommand::Logout => {
            client.auth().logout().await?;
            if as_json {
                print_json(&json!({ "logged_out": true }))
            } else {
                println!("{}", success("Logged out and cleared stored session."));
                Ok(())
            }
        }
        AuthCommand::Status => {
            let cfg = client.config().await;
            let sess = client.session().await;
            match sess {
                Some(s) => {
                    if as_json {
                        print_json(&json!({
                            "authenticated": true,
                            "uk": s.uk,
                            "uid": s.effective_uid(),
                            "vip": s.vip.as_u8(),
                            "vip_level": s.vip_level,
                            "bduss": mask_secret(&s.cookies.bduss),
                            "stoken": mask_secret(&s.cookies.stoken),
                            "bdstoken": mask_secret(&s.bdstoken),
                            "sign_key": mask_secret(&s.sign_key),
                            "platform": cfg.platform.to_string(),
                            "devuid": cfg.devuid.as_str(),
                        }))
                    } else {
                        print_kv_card(
                            "Auth Status",
                            &[
                                ("state", success("authenticated")),
                                ("uk", s.uk.to_string()),
                                ("uid", s.effective_uid().to_string()),
                                ("tier", badge_vip(s.vip, s.vip_level)),
                                ("bduss", mask_secret(&s.cookies.bduss)),
                                ("stoken", mask_secret(&s.cookies.stoken)),
                                ("bdstoken", mask_secret(&s.bdstoken)),
                                ("sign_key", mask_secret(&s.sign_key)),
                                ("platform", cfg.platform.to_string()),
                                ("devuid", cfg.devuid.to_string()),
                            ],
                        );
                        Ok(())
                    }
                }
                None => {
                    if as_json {
                        print_json(&json!({ "authenticated": false }))
                    } else {
                        print_kv_card(
                            "Auth Status",
                            &[
                                ("state", warn("not authenticated")),
                                ("hint", "run `bdnd auth login` to scan QR code".to_owned()),
                            ],
                        );
                        Ok(())
                    }
                }
            }
        }
    }
}

pub async fn whoami(client: &Bdnd, as_json: bool) -> Result<()> {
    let u = client.auth().whoami().await?;
    if as_json {
        print_json(&u)
    } else {
        let mut pairs = vec![("uk", u.uk.to_string())];
        if let Some(name) = u.baidu_name.or(u.uname).filter(|s| !s.is_empty()) {
            pairs.push(("username", name));
        }
        if let Some(nick) = u.netdisk_name.filter(|s| !s.is_empty()) {
            pairs.push(("netdisk_name", nick));
        }
        if let Some(avatar) = u.avatar_url.filter(|s| !s.is_empty()) {
            pairs.push(("avatar", avatar));
        }
        print_kv_card("Account Profile", &pairs);
        Ok(())
    }
}
