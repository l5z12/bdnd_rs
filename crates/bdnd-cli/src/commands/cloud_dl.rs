use crate::cli::{CloudDlCommand, CloudDlFilter};
use crate::ui::prompts::prompt_confirm;
use crate::ui::table::{
    error_cell, info_cell, muted_cell, right_cell, styled_table, success_cell, warn_cell,
};
use crate::ui::theme::{format_bytes, muted, print_json, print_kv_card, success};
use bdnd::{Bdnd, Result};
use bdnd_core::api::cloud_dl::CloudDlTaskStatus;
use bdnd_core::types::RemotePath;

fn status_badge(code: i64) -> comfy_table::Cell {
    match code {
        0 => success_cell("finished"),
        1 => info_cell("downloading"),
        2 => error_cell("system error"),
        3 => error_cell("missing resource"),
        4 => warn_cell("timeout"),
        5 => error_cell("failed"),
        6 => warn_cell("quota full"),
        7 => muted_cell("cancelled"),
        8 => warn_cell("exists"),
        9 => muted_cell("deleted"),
        10 => warn_cell("partial"),
        other => muted_cell(format!("code {other}")),
    }
}

fn format_task_row(id: &str, v: &serde_json::Value) -> Vec<comfy_table::Cell> {
    let name = v
        .get("task_name")
        .or_else(|| v.get("save_path"))
        .and_then(|x| x.as_str())
        .unwrap_or("-");
    let st = v
        .get("status")
        .and_then(|x| {
            x.as_str()
                .and_then(|s| s.parse().ok())
                .or_else(|| x.as_i64())
        })
        .unwrap_or(-1);
    let total = v
        .get("file_size")
        .and_then(|x| {
            x.as_str()
                .and_then(|s| s.parse().ok())
                .or_else(|| x.as_u64())
        })
        .unwrap_or(0);
    let done = v
        .get("finished_size")
        .and_then(|x| {
            x.as_str()
                .and_then(|s| s.parse().ok())
                .or_else(|| x.as_u64())
        })
        .unwrap_or(0);
    let pct = if total > 0 {
        format!("{:.0}%", (done as f64 / total as f64) * 100.0)
    } else {
        "-".into()
    };
    vec![
        right_cell(id),
        comfy_table::Cell::new(name),
        status_badge(st),
        right_cell(if total > 0 {
            format_bytes(total)
        } else {
            "-".into()
        }),
        right_cell(pct),
    ]
}

pub async fn run(client: &Bdnd, action: CloudDlCommand, yes: bool, as_json: bool) -> Result<()> {
    match action {
        CloudDlCommand::Add { url, save_path } => {
            let remote = RemotePath::new(&save_path)?;
            let resp = client.cloud_dl().add(&url, &remote).await?;
            if as_json {
                print_json(&resp)
            } else {
                print_kv_card(
                    "Offline Download Submitted",
                    &[
                        (
                            "task_id",
                            resp.task_id
                                .map(|id| id.to_string())
                                .unwrap_or_else(|| "-".into()),
                        ),
                        (
                            "rapid",
                            resp.rapid_download
                                .map(|r| r.to_string())
                                .unwrap_or_else(|| "-".into()),
                        ),
                        ("save_path", remote.to_string()),
                    ],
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
            } else if resp.task_info.is_empty() {
                println!("{}", muted("(no offline download tasks)"));
                Ok(())
            } else {
                let mut table =
                    styled_table(&["TASK ID", "NAME / SAVE PATH", "STATUS", "SIZE", "PROGRESS"]);
                for item in &resp.task_info {
                    let id = item
                        .get("task_id")
                        .and_then(|x| {
                            x.as_u64()
                                .map(|n| n.to_string())
                                .or_else(|| x.as_str().map(ToOwned::to_owned))
                        })
                        .unwrap_or_else(|| "-".into());
                    table.add_row(format_task_row(&id, item));
                }
                println!("{table}");
                Ok(())
            }
        }
        CloudDlCommand::Query { task_ids } => {
            let resp = client.cloud_dl().query(&task_ids).await?;
            if as_json {
                print_json(&resp)
            } else if resp.task_info.is_empty() {
                println!("{}", muted("(no matching tasks)"));
                Ok(())
            } else {
                let mut table =
                    styled_table(&["TASK ID", "NAME / SAVE PATH", "STATUS", "SIZE", "PROGRESS"]);
                for (id, info) in &resp.task_info {
                    table.add_row(format_task_row(id, info));
                }
                println!("{table}");
                Ok(())
            }
        }
        CloudDlCommand::Cancel { task_id } => {
            let resp = client.cloud_dl().cancel(task_id).await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("{} Cancelled task {task_id}", success("✓"));
                Ok(())
            }
        }
        CloudDlCommand::Delete { task_id } => {
            let resp = client.cloud_dl().delete(task_id).await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("{} Deleted task {task_id}", success("✓"));
                Ok(())
            }
        }
        CloudDlCommand::Clear => {
            if !as_json && !prompt_confirm("Clear all offline download tasks?", yes, as_json)? {
                println!("{}", muted("Aborted."));
                return Ok(());
            }
            let resp = client.cloud_dl().clear().await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("{} Cleared offline download tasks.", success("✓"));
                Ok(())
            }
        }
    }
}
