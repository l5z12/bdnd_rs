use crate::cli::ShareCommand;
use crate::ui::progress::spinner;
use crate::ui::prompts::prompt_text;
use crate::ui::table::{
    accent_cell, dir_badge_cell, file_badge_cell, muted_cell, right_cell, right_muted_cell,
    styled_table, success_cell,
};
use crate::ui::theme::{format_bytes, format_timestamp, muted, print_json, print_kv_card, success};
use bdnd::{Bdnd, Error, PollOptions, Result, parse_share_link};
use bdnd_core::types::{OnDup, RemotePath, SharePeriod};

fn parse_period(days: u32) -> Result<SharePeriod> {
    match days {
        0 => Ok(SharePeriod::Permanent),
        1 => Ok(SharePeriod::OneDay),
        7 => Ok(SharePeriod::SevenDays),
        30 => Ok(SharePeriod::ThirtyDays),
        other => Err(Error::Config(format!(
            "unsupported share duration `{other}` days (expected 0, 1, 7, or 30)"
        ))),
    }
}

fn print_share_entries(items: &[serde_json::Value]) {
    if items.is_empty() {
        println!("{}", muted("(no entries)"));
        return;
    }
    let mut table = styled_table(&["TYPE", "PATH", "SIZE", "MODIFIED", "FS_ID"]);
    for item in items {
        let isdir = item.get("isdir").and_then(|v| v.as_u64()).unwrap_or(0) == 1;
        let path = item
            .get("path")
            .or_else(|| item.get("server_filename"))
            .and_then(|v| v.as_str())
            .unwrap_or("-");
        let size = item.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
        let mtime = item
            .get("server_mtime")
            .and_then(|v| v.as_u64())
            .map(format_timestamp)
            .unwrap_or_else(|| "-".into());
        let fs_id = item.get("fs_id").and_then(|v| v.as_u64()).unwrap_or(0);
        table.add_row(vec![
            if isdir {
                dir_badge_cell()
            } else {
                file_badge_cell()
            },
            if isdir {
                accent_cell(format!("{path}/"))
            } else {
                comfy_table::Cell::new(path)
            },
            if isdir {
                right_muted_cell("-")
            } else {
                right_cell(format_bytes(size))
            },
            comfy_table::Cell::new(mtime),
            right_cell(fs_id),
        ]);
    }
    println!("{table}");
}

async fn resolve_share_target(
    client: &Bdnd,
    link: Option<&str>,
    pwd: Option<&str>,
    shareid: Option<u64>,
    uk: Option<u64>,
    sekey: Option<&str>,
) -> Result<(u64, u64, Option<String>)> {
    if let Some(raw_link) = link {
        let parsed = parse_share_link(raw_link);
        let info = client.share().short_url_info(&parsed.shorturl).await?;
        let sid = shareid.or(info.shareid).ok_or_else(|| {
            Error::Config(format!(
                "shorturlinfo did not return shareid for `{raw_link}`"
            ))
        })?;
        let owner_uk = uk.or(info.uk).ok_or_else(|| {
            Error::Config(format!("shorturlinfo did not return uk for `{raw_link}`"))
        })?;
        let resolved_sekey = if let Some(k) = sekey {
            Some(k.to_owned())
        } else if let Some(p) = pwd.or(parsed.pwd.as_deref()) {
            let v = client.share().verify(&parsed.surl, p).await?;
            Some(v.randsk)
        } else {
            None
        };
        return Ok((sid, owner_uk, resolved_sekey));
    }
    let sid = shareid
        .ok_or_else(|| Error::Config("pass either --link <url> or --shareid <id>".into()))?;
    let owner_uk = uk.ok_or_else(|| {
        Error::Config("pass either --link <url> or both --shareid and --uk/--from-uk".into())
    })?;
    Ok((sid, owner_uk, sekey.map(ToOwned::to_owned)))
}

pub async fn run(client: &Bdnd, action: ShareCommand, as_json: bool) -> Result<()> {
    match action {
        ShareCommand::Create {
            fs_ids,
            pwd,
            days,
            public,
        } => {
            let period = parse_period(days)?;
            let resp = client.share().create(&fs_ids, &pwd, period, public).await?;
            if as_json {
                print_json(&resp)
            } else {
                let mut pairs = vec![("shareid", resp.shareid.to_string()), ("link", resp.link)];
                if !resp.shorturl.is_empty() {
                    pairs.push(("shorturl", resp.shorturl));
                }
                if !pwd.is_empty() {
                    pairs.push(("pwd", pwd));
                }
                print_kv_card("Share Created", &pairs);
                Ok(())
            }
        }
        ShareCommand::Info { link } => {
            let parsed = parse_share_link(&link);
            let info = client.share().short_url_info(&parsed.shorturl).await?;
            if as_json {
                print_json(&info)
            } else {
                let mut pairs = vec![
                    ("shorturl", parsed.shorturl),
                    (
                        "shareid",
                        info.shareid
                            .map(|v| v.to_string())
                            .unwrap_or_else(|| "-".into()),
                    ),
                    (
                        "uk",
                        info.uk.map(|v| v.to_string()).unwrap_or_else(|| "-".into()),
                    ),
                ];
                if let Some(ref p) = parsed.pwd {
                    pairs.push(("pwd", p.clone()));
                }
                print_kv_card("Share Info", &pairs);
                if !info.list.is_empty() {
                    print_share_entries(&info.list);
                }
                Ok(())
            }
        }
        ShareCommand::Verify { link, pwd } => {
            let parsed = parse_share_link(&link);
            let passcode = match pwd.or(parsed.pwd) {
                Some(p) => p,
                None if !as_json => prompt_text("Share passcode:")?,
                None => {
                    return Err(Error::Config(
                        "missing share passcode (pass `pwd` argument or include `?pwd=` in URL)"
                            .into(),
                    ));
                }
            };
            let resp = client.share().verify(&parsed.surl, &passcode).await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("{}", resp.randsk);
                Ok(())
            }
        }
        ShareCommand::List {
            link,
            pwd,
            shareid,
            uk,
            dir,
            sekey,
            page,
            num,
        } => {
            let (sid, owner_uk, resolved_sekey) = resolve_share_target(
                client,
                link.as_deref(),
                pwd.as_deref(),
                shareid,
                uk,
                sekey.as_deref(),
            )
            .await?;
            let dir_path = match dir {
                Some(ref d) => Some(RemotePath::new(d)?),
                None => None,
            };
            let resp = client
                .share()
                .list(
                    sid,
                    owner_uk,
                    dir_path.as_ref(),
                    resolved_sekey.as_deref(),
                    page,
                    num,
                )
                .await?;
            if as_json {
                print_json(&resp)
            } else {
                print_share_entries(&resp.list);
                Ok(())
            }
        }
        ShareCommand::Save {
            link,
            pwd,
            shareid,
            from_uk,
            dest,
            sekey,
            no_wait,
            fs_ids,
        } => {
            let (sid, owner_uk, resolved_sekey) = resolve_share_target(
                client,
                link.as_deref(),
                pwd.as_deref(),
                shareid,
                from_uk,
                sekey.as_deref(),
            )
            .await?;
            let dest_path = RemotePath::new(&dest)?;
            let sp = spinner(
                &format!("Saving {} item(s) to {dest_path}...", fs_ids.len()),
                as_json,
            );
            let res = client
                .share()
                .save(
                    sid,
                    owner_uk,
                    &fs_ids,
                    &dest_path,
                    resolved_sekey.as_deref(),
                    OnDup::Fail,
                    !no_wait,
                    &PollOptions::default(),
                )
                .await;
            sp.finish_and_clear();
            let resp = res?;
            if as_json {
                print_json(&resp)
            } else {
                println!(
                    "{} Saved {} item(s) to {dest_path}",
                    success("✓"),
                    fs_ids.len()
                );
                Ok(())
            }
        }
        ShareCommand::Records { page, num } => {
            let resp = client.share().records(page, num).await?;
            if as_json {
                print_json(&resp)
            } else if resp.list.is_empty() {
                println!("{}", muted("(no active shares)"));
                Ok(())
            } else {
                let mut table =
                    styled_table(&["SHARE ID", "LINK", "PWD", "VIEWS", "CREATED", "STATUS"]);
                for item in &resp.list {
                    let sid = item
                        .get("shareId")
                        .or_else(|| item.get("shareid"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    let shortlink = item
                        .get("shortlink")
                        .or_else(|| item.get("link"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("-");
                    let pwd = item
                        .get("passwd")
                        .or_else(|| item.get("pwd"))
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .unwrap_or("-");
                    let views = item
                        .get("vCnt")
                        .or_else(|| item.get("vcnt"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    let ctime = item
                        .get("ctime")
                        .and_then(|v| v.as_u64())
                        .map(format_timestamp)
                        .unwrap_or_else(|| "-".into());
                    let status = item.get("status").and_then(|v| v.as_i64()).unwrap_or(0);
                    let status_label = match status {
                        0 => success_cell("active"),
                        _ => muted_cell(format!("code {status}")),
                    };
                    table.add_row(vec![
                        right_cell(sid),
                        comfy_table::Cell::new(shortlink),
                        comfy_table::Cell::new(pwd),
                        right_cell(views),
                        comfy_table::Cell::new(ctime),
                        status_label,
                    ]);
                }
                println!("{table}");
                Ok(())
            }
        }
        ShareCommand::Cancel { share_ids } => {
            let resp = client.share().cancel(&share_ids).await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("{} Cancelled {} share(s)", success("✓"), share_ids.len());
                Ok(())
            }
        }
    }
}
