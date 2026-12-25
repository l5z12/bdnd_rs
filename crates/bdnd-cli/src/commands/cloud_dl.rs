use crate::cli::{CloudDlCommand, CloudDlFilter};
use crate::output::print_json;
use bdnd::{Bdnd, Result};
use bdnd_core::api::cloud_dl::CloudDlTaskStatus;
use bdnd_core::types::RemotePath;

pub async fn run(client: &Bdnd, action: CloudDlCommand, as_json: bool) -> Result<()> {
    match action {
        CloudDlCommand::Add { url, save_path } => {
            let remote = RemotePath::new(&save_path)?;
            let resp = client.cloud_dl().add(&url, &remote).await?;
            if as_json {
                print_json(&resp)
            } else {
                println!(
                    "Submitted task_id={:?} (rapid={:?})",
                    resp.task_id, resp.rapid_download
                );
                Ok(())
            }
        }
        CloudDlCommand::List {
            start,
            limit,
            status,
        } => {
            let st = status.map(|s| match s {
                CloudDlFilter::Finished => CloudDlTaskStatus::Finished,
                CloudDlFilter::Downloading => CloudDlTaskStatus::Downloading,
                CloudDlFilter::All => CloudDlTaskStatus::All,
            });
            let resp = client.cloud_dl().list(start, limit, st).await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("{} task(s)", resp.task_info.len());
                for item in &resp.task_info {
                    println!("  {}", serde_json::to_string(item).unwrap_or_default());
                }
                Ok(())
            }
        }
        CloudDlCommand::Query { task_ids } => {
            let resp = client.cloud_dl().query(&task_ids).await?;
            if as_json {
                print_json(&resp)
            } else {
                for (id, info) in &resp.task_info {
                    println!(
                        "  {id}: {}",
                        serde_json::to_string(info).unwrap_or_default()
                    );
                }
                Ok(())
            }
        }
        CloudDlCommand::Cancel { task_id } => {
            let resp = client.cloud_dl().cancel(task_id).await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("Cancelled task {task_id}");
                Ok(())
            }
        }
        CloudDlCommand::Delete { task_id } => {
            let resp = client.cloud_dl().delete(task_id).await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("Deleted task {task_id}");
                Ok(())
            }
        }
        CloudDlCommand::Clear => {
            let resp = client.cloud_dl().clear().await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("Cleared offline download tasks.");
                Ok(())
            }
        }
    }
}
