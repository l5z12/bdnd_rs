use crate::cli::AuthCommand;
use crate::output::{mask_secret, print_json};
use bdnd::{Bdnd, CancelToken, QrPollStatus, Result};
use serde_json::json;
use std::time::Duration;

pub async fn run(client: &Bdnd, action: AuthCommand, as_json: bool) -> Result<()> {
    match action {
        AuthCommand::Login { save_qr, timeout } => {
            let qr = client.auth().start_qr_login().await?;
            let img_url = if qr.img_url.starts_with("//") {
                format!("https:{}", qr.img_url)
            } else {
                qr.img_url.clone()
            };
            if let Some(ref path) = save_qr {
                let png = qr.qr_png_bytes().await?;
                tokio::fs::write(path, png).await?;
                if !as_json {
                    eprintln!("Saved QR image to {}", path.display());
                }
            }
            if !as_json {
                eprintln!("Scan QR code URL: {img_url}");
                eprintln!("Waiting for confirmation (Ctrl-C to cancel)...");
            }
            let cancel = CancelToken::new();
            let cancel_sig = cancel.clone();
            tokio::spawn(async move {
                let _ = tokio::signal::ctrl_c().await;
                cancel_sig.cancel();
            });
            let sess = qr
                .wait_for_login(Duration::from_secs(timeout), Some(&cancel), |st| {
                    if !as_json {
                        match st {
                            QrPollStatus::Scanned => eprintln!("QR scanned — confirm in app..."),
                            QrPollStatus::Confirmed { .. } => {
                                eprintln!("Confirmed — bootstrapping session...")
                            }
                            _ => {}
                        }
                    }
                })
                .await?;
            if as_json {
                print_json(&json!({
                    "uk": sess.uk,
                    "vip": sess.vip.as_u8(),
                    "vip_level": sess.vip_level,
                    "bduss": mask_secret(&sess.cookies.bduss),
                }))
            } else {
                println!(
                    "Logged in (uk={}, vip={}, vip_level={})",
                    sess.uk, sess.vip, sess.vip_level
                );
                Ok(())
            }
        }
        AuthCommand::Cookies { bduss, stoken } => {
            let sess = client.auth().login_with_cookies(&bduss, &stoken).await?;
            if as_json {
                print_json(&json!({
                    "uk": sess.uk,
                    "vip": sess.vip.as_u8(),
                    "vip_level": sess.vip_level,
                    "bduss": mask_secret(&sess.cookies.bduss),
                }))
            } else {
                println!(
                    "Session bootstrapped and saved (uk={}, vip={}, vip_level={})",
                    sess.uk, sess.vip, sess.vip_level
                );
                Ok(())
            }
        }
        AuthCommand::Passport { bduss, ptoken } => {
            let sess = client
                .auth()
                .login_with_bduss_ptoken(&bduss, &ptoken)
                .await?;
            if as_json {
                print_json(&json!({
                    "uk": sess.uk,
                    "vip": sess.vip.as_u8(),
                    "vip_level": sess.vip_level,
                    "bduss": mask_secret(&sess.cookies.bduss),
                }))
            } else {
                println!(
                    "Passport exchanged and session saved (uk={}, vip={}, vip_level={})",
                    sess.uk, sess.vip, sess.vip_level
                );
                Ok(())
            }
        }
        AuthCommand::Refresh => {
            let sess = client.auth().refresh_session().await?;
            if as_json {
                print_json(&json!({
                    "uk": sess.uk,
                    "vip": sess.vip.as_u8(),
                    "vip_level": sess.vip_level,
                }))
            } else {
                println!(
                    "Session refreshed (uk={}, vip={}, vip_level={})",
                    sess.uk, sess.vip, sess.vip_level
                );
                Ok(())
            }
        }
        AuthCommand::Logout => {
            client.auth().logout().await?;
            if as_json {
                print_json(&json!({ "logged_out": true }))
            } else {
                println!("Logged out and cleared stored session.");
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
                        println!("Authenticated: yes");
                        println!("uk:            {}", s.uk);
                        println!("vip:           {} (level {})", s.vip, s.vip_level);
                        println!("bduss:         {}", mask_secret(&s.cookies.bduss));
                        println!("stoken:        {}", mask_secret(&s.cookies.stoken));
                        println!("bdstoken:      {}", mask_secret(&s.bdstoken));
                        println!("sign_key:      {}", mask_secret(&s.sign_key));
                        println!("platform:      {}", cfg.platform);
                        println!("devuid:        {}", cfg.devuid);
                        Ok(())
                    }
                }
                None => {
                    if as_json {
                        print_json(&json!({ "authenticated": false }))
                    } else {
                        println!("Authenticated: no");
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
        println!("uk:           {}", u.uk);
        if let Some(name) = u.baidu_name.or(u.uname) {
            println!("baidu_name:   {name}");
        }
        if let Some(nick) = u.netdisk_name {
            println!("netdisk_name: {nick}");
        }
        Ok(())
    }
}
