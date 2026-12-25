use crate::cli::RecycleCommand;
use crate::output::print_json;
use bdnd::{Bdnd, Result};
use bdnd_core::types::RemotePath;

pub async fn run(client: &Bdnd, action: RecycleCommand, as_json: bool) -> Result<()> {
    match action {
        RecycleCommand::List { dir, page, num } => {
            let remote = RemotePath::new(&dir)?;
            let resp = client.recycle().list(&remote, page, num).await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("{} item(s) in recycle bin", resp.list.len());
                for item in &resp.list {
                    let fs_id = item.get("fs_id").and_then(|v| v.as_u64()).unwrap_or(0);
                    let path = item.get("path").and_then(|v| v.as_str()).unwrap_or("");
                    println!("  {fs_id}  {path}");
                }
                Ok(())
            }
        }
        RecycleCommand::Search { keyword, page, num } => {
            let resp = client.recycle().search(&keyword, page, num).await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("{} match(es)", resp.list.len());
                for item in &resp.list {
                    let fs_id = item.get("fs_id").and_then(|v| v.as_u64()).unwrap_or(0);
                    let path = item.get("path").and_then(|v| v.as_str()).unwrap_or("");
                    println!("  {fs_id}  {path}");
                }
                Ok(())
            }
        }
        RecycleCommand::Restore { fs_ids } => {
            let resp = client.recycle().restore(&fs_ids).await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("Restored {} item(s)", fs_ids.len());
                Ok(())
            }
        }
        RecycleCommand::Delete { fs_ids } => {
            let resp = client.recycle().delete(&fs_ids).await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("Permanently deleted {} item(s)", fs_ids.len());
                Ok(())
            }
        }
        RecycleCommand::Clear => {
            let resp = client.recycle().clear().await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("Recycle bin cleared.");
                Ok(())
            }
        }
    }
}
