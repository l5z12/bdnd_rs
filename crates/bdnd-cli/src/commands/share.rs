use crate::cli::ShareCommand;
use crate::output::print_json;
use bdnd::{Bdnd, PollOptions, Result};
use bdnd_core::types::{OnDup, RemotePath, SharePeriod};

fn parse_period(days: u32) -> Result<SharePeriod> {
    match days {
        0 => Ok(SharePeriod::Permanent),
        1 => Ok(SharePeriod::OneDay),
        7 => Ok(SharePeriod::SevenDays),
        30 => Ok(SharePeriod::ThirtyDays),
        other => Err(bdnd::Error::Config(format!(
            "unsupported share duration `{other}` days (expected 0, 1, 7, or 30)"
        ))),
    }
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
                println!("shareid:  {}", resp.shareid);
                println!("link:     {}", resp.link);
                if !resp.shorturl.is_empty() {
                    println!("shorturl: {}", resp.shorturl);
                }
                if !pwd.is_empty() {
                    println!("pwd:      {pwd}");
                }
                Ok(())
            }
        }
        ShareCommand::Verify { surl, pwd } => {
            let resp = client.share().verify(&surl, &pwd).await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("{}", resp.randsk);
                Ok(())
            }
        }
        ShareCommand::List {
            shareid,
            uk,
            dir,
            sekey,
            page,
            num,
        } => {
            let dir_path = match dir {
                Some(ref d) => Some(RemotePath::new(d)?),
                None => None,
            };
            let resp = client
                .share()
                .list(shareid, uk, dir_path.as_ref(), sekey.as_deref(), page, num)
                .await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("{} entry(ies)", resp.list.len());
                for item in &resp.list {
                    let fs_id = item.get("fs_id").and_then(|v| v.as_u64()).unwrap_or(0);
                    let path = item.get("path").and_then(|v| v.as_str()).unwrap_or("");
                    println!("  {fs_id}  {path}");
                }
                Ok(())
            }
        }
        ShareCommand::Save {
            shareid,
            from_uk,
            dest,
            sekey,
            no_wait,
            fs_ids,
        } => {
            let dest_path = RemotePath::new(&dest)?;
            let resp = client
                .share()
                .save(
                    shareid,
                    from_uk,
                    &fs_ids,
                    &dest_path,
                    sekey.as_deref(),
                    OnDup::Fail,
                    !no_wait,
                    &PollOptions::default(),
                )
                .await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("Saved {} item(s) to {dest_path}", fs_ids.len());
                Ok(())
            }
        }
        ShareCommand::Records { page, num } => {
            let resp = client.share().records(page, num).await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("{} active share(s)", resp.list.len());
                for item in &resp.list {
                    println!("  {}", serde_json::to_string(item).unwrap_or_default());
                }
                Ok(())
            }
        }
        ShareCommand::Cancel { share_ids } => {
            let resp = client.share().cancel(&share_ids).await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("Cancelled {} share(s)", share_ids.len());
                Ok(())
            }
        }
    }
}
