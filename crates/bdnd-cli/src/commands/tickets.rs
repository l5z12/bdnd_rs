use crate::cli::TicketsCommand;
use crate::ui::table::{right_cell, styled_table};
use crate::ui::theme::{format_timestamp, muted, print_json, print_kv_card, success};
use bdnd::{Bdnd, Result};

pub async fn run(client: &Bdnd, action: TicketsCommand, as_json: bool) -> Result<()> {
    match action {
        TicketsCommand::List => {
            let resp = client.tickets().list_speedup(None).await?;
            if as_json {
                print_json(&resp)
            } else if resp.priviledge_list.is_empty() {
                println!("{}", muted("(no speedup tickets available)"));
                Ok(())
            } else {
                let mut table = styled_table(&["ID", "TITLE", "DURATION", "EXPIRES", "STATUS"]);
                for item in &resp.priviledge_list {
                    let id = item
                        .get("priviledge_id")
                        .and_then(|v| {
                            v.as_str()
                                .map(ToOwned::to_owned)
                                .or_else(|| v.as_u64().map(|n| n.to_string()))
                                .or_else(|| v.as_i64().map(|n| n.to_string()))
                        })
                        .unwrap_or_else(|| "-".into());
                    let title = item
                        .get("title")
                        .or_else(|| item.get("desc"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("Speedup Ticket");
                    let dur = item
                        .get("duration")
                        .and_then(|v| {
                            v.as_u64()
                                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<u64>().ok()))
                        })
                        .map(|s| format!("{s}s"))
                        .unwrap_or_else(|| "-".into());
                    let exp = item
                        .get("expired_time")
                        .or_else(|| item.get("expire_time"))
                        .or_else(|| item.get("object_endtime"))
                        .or_else(|| item.get("end_time"))
                        .and_then(|v| {
                            v.as_u64()
                                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<u64>().ok()))
                        })
                        .map(format_timestamp)
                        .unwrap_or_else(|| "-".into());
                    let status = item
                        .get("status")
                        .and_then(|v| {
                            v.as_i64()
                                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
                        })
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| "-".into());
                    table.add_row(vec![
                        comfy_table::Cell::new(id),
                        comfy_table::Cell::new(title),
                        right_cell(dur),
                        comfy_table::Cell::new(exp),
                        comfy_table::Cell::new(status),
                    ]);
                }
                println!("{table}");
                Ok(())
            }
        }
        TicketsCommand::Consume { priviledge_id } => {
            let resp = client.tickets().consume_speedup(&priviledge_id).await?;
            if as_json {
                print_json(&resp)
            } else if let Some(sr) = resp.speed_ret {
                println!("{}", success("Ticket redeemed"));
                print_kv_card(
                    "Speedup Active",
                    &[
                        ("duration", format!("{}s", sr.duration)),
                        ("timestamp", format_timestamp(sr.timestamp)),
                        ("token", sr.token),
                    ],
                );
                Ok(())
            } else {
                println!("{} Ticket redeemed: {priviledge_id}", success("✓"));
                Ok(())
            }
        }
    }
}
