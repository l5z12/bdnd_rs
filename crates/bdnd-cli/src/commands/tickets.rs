use crate::cli::TicketsCommand;
use crate::output::print_json;
use bdnd::{Bdnd, Result};

pub async fn run(client: &Bdnd, action: TicketsCommand, as_json: bool) -> Result<()> {
    match action {
        TicketsCommand::List => {
            let resp = client.tickets().list_speedup(None).await?;
            if as_json {
                print_json(&resp)
            } else {
                println!("{} speedup ticket(s)", resp.priviledge_list.len());
                for item in &resp.priviledge_list {
                    println!("  {}", serde_json::to_string(item).unwrap_or_default());
                }
                Ok(())
            }
        }
        TicketsCommand::Consume { priviledge_id } => {
            let resp = client.tickets().consume_speedup(&priviledge_id).await?;
            if as_json {
                print_json(&resp)
            } else {
                if let Some(sr) = resp.speed_ret {
                    println!(
                        "Ticket redeemed: duration={}s, timestamp={}, token={}",
                        sr.duration, sr.timestamp, sr.token
                    );
                } else {
                    println!("Ticket redeemed: {priviledge_id}");
                }
                Ok(())
            }
        }
    }
}
