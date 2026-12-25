use crate::cli::RecycleCommand;
use crate::ui::prompts::prompt_confirm;
use crate::ui::table::{
    accent_cell, dir_badge_cell, file_badge_cell, right_cell, right_muted_cell, styled_table,
};
use crate::ui::theme::{format_bytes, format_timestamp, muted, print_json, success};
use bdnd::{Bdnd, Result};
use bdnd_core::types::RemotePath;

fn json_u64(v: Option<&serde_json::Value>) -> Option<u64> {
    v.and_then(|x| {
        x.as_u64()
            .or_else(|| x.as_str().and_then(|s| s.trim().parse::<u64>().ok()))
    })
}

fn json_i64(v: Option<&serde_json::Value>) -> Option<i64> {
    v.and_then(|x| {
        x.as_i64()
            .or_else(|| x.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
    })
}

fn print_recycle_table(items: &[serde_json::Value]) {
    if items.is_empty() {
        println!("{}", muted("(recycle bin empty)"));
        return;
    }
    let mut table = styled_table(&["TYPE", "PATH", "SIZE", "DELETED", "LEFT (D)", "FS_ID"]);
    for item in items {
        let isdir = json_u64(item.get("isdir")).unwrap_or(0) == 1;
        let path = item
            .get("path")
            .or_else(|| item.get("server_filename"))
            .and_then(|v| v.as_str())
            .unwrap_or("-");
        let size = json_u64(item.get("size")).unwrap_or(0);
        let del_time = json_u64(item.get("server_mtime").or_else(|| item.get("delete_time")))
            .map(format_timestamp)
            .unwrap_or_else(|| "-".into());
        let left = json_i64(item.get("leftTime").or_else(|| item.get("lefttime")))
            .map(|d| d.to_string())
            .unwrap_or_else(|| "-".into());
        let fs_id = json_u64(item.get("fs_id")).unwrap_or(0);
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
            comfy_table::Cell::new(del_time),
            right_cell(left),
            right_cell(fs_id),
        ]);
    }
    println!("{table}");
}

pub async fn run(client: &Bdnd, action: RecycleCommand, yes: bool, as_json: bool) -> Result<()> {
    match action {
        RecycleCommand::List { dir, page, num } => {
            let remote = RemotePath::new(&dir)?;
            let resp = client.recycle().list(&remote, page, num).await?;
            if as_json {
                print_json(&resp)
            } else {
                print_recycle_table(&resp.list);
                Ok(())
            }
        }
        RecycleCommand::Search { keyword, page, num } => {
            let resp = client.recycle().search(&keyword, page, num).await?;
            if as_json {
                print_json(&resp)
            } else {
                print_recycle_table(&resp.list);
                Ok(())
            }
        }
        RecycleCommand::Restore { fs_ids } => {
            let resp = client.recycle().restore(&fs_ids).await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("{} Restored {} item(s)", success("✓"), fs_ids.len());
                Ok(())
            }
        }
        RecycleCommand::Delete { fs_ids } => {
            if !as_json
                && !prompt_confirm(
                    &format!(
                        "Permanently delete {} item(s) from the recycle bin? This cannot be undone.",
                        fs_ids.len()
                    ),
                    yes,
                    as_json,
                )?
            {
                println!("{}", muted("Aborted."));
                return Ok(());
            }
            let resp = client.recycle().delete(&fs_ids).await?;
            if as_json {
                print_json(&resp)
            } else {
                println!(
                    "{} Permanently deleted {} item(s)",
                    success("✓"),
                    fs_ids.len()
                );
                Ok(())
            }
        }
        RecycleCommand::Clear => {
            if !as_json
                && !prompt_confirm(
                    "Empty the entire recycle bin? This cannot be undone.",
                    yes,
                    as_json,
                )?
            {
                println!("{}", muted("Aborted."));
                return Ok(());
            }
            let resp = client.recycle().clear().await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("{} Recycle bin cleared.", success("✓"));
                Ok(())
            }
        }
    }
}
