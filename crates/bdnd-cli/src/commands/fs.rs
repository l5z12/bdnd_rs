use crate::ui::progress::spinner;
use crate::ui::prompts::prompt_confirm;
use crate::ui::table::{
    accent_cell, dir_badge_cell, file_badge_cell, right_cell, right_muted_cell, styled_table,
};
use crate::ui::theme::{
    accent, badge_dir, badge_file, format_bytes, format_quota_bar, format_timestamp, muted,
    print_json, print_kv_card, success, warn,
};
use bdnd::{Bdnd, FileOpOptions, ListOptions, MetaOptions, Result, SearchOptions, WalkOptions};
use bdnd_core::api::fs::FileMeta;
use bdnd_core::types::{OnDup, RemotePath, SortOrder};
use serde_json::json;

fn parse_order(raw: &str) -> Result<SortOrder> {
    match raw.to_ascii_lowercase().as_str() {
        "name" => Ok(SortOrder::Name),
        "time" => Ok(SortOrder::Time),
        "size" => Ok(SortOrder::Size),
        other => Err(bdnd::Error::Config(format!(
            "invalid sort order `{other}` (expected name, time, or size)"
        ))),
    }
}

fn parse_ondup(raw: &str) -> Result<OnDup> {
    match raw.to_ascii_lowercase().as_str() {
        "fail" => Ok(OnDup::Fail),
        "newcopy" => Ok(OnDup::NewCopy),
        "overwrite" => Ok(OnDup::Overwrite),
        "skip" => Ok(OnDup::Skip),
        other => Err(bdnd::Error::Config(format!(
            "invalid ondup policy `{other}` (expected fail, newcopy, overwrite, or skip)"
        ))),
    }
}

fn print_metas(items: &[FileMeta]) {
    if items.is_empty() {
        println!("{}", muted("(empty directory)"));
        return;
    }
    let mut table = styled_table(&["TYPE", "NAME / PATH", "SIZE", "MODIFIED", "FS_ID"]);
    for m in items {
        let kind = if m.isdir == 1 {
            dir_badge_cell()
        } else {
            file_badge_cell()
        };
        let label = if m.isdir == 1 {
            accent_cell(format!("{}/", m.path))
        } else {
            comfy_table::Cell::new(&m.path)
        };
        let size = if m.isdir == 1 {
            right_muted_cell("-")
        } else {
            right_cell(format_bytes(m.size))
        };
        let mtime = m
            .server_mtime
            .map(format_timestamp)
            .unwrap_or_else(|| "-".into());
        table.add_row(vec![
            kind,
            label,
            size,
            comfy_table::Cell::new(mtime),
            right_cell(m.fs_id),
        ]);
    }
    println!("{table}");
}

pub async fn ls(
    client: &Bdnd,
    path: &str,
    order: &str,
    desc: bool,
    limit: u32,
    all: bool,
    as_json: bool,
) -> Result<()> {
    let remote = RemotePath::new(path)?;
    let opts = ListOptions {
        order: parse_order(order)?,
        desc,
        start: 0,
        limit,
        show_empty: true,
    };
    let list = if all {
        client.fs().list_all(&remote, &opts).await?
    } else {
        client.fs().list(&remote, &opts).await?
    };
    if as_json {
        print_json(&list)
    } else {
        print_metas(&list);
        Ok(())
    }
}

pub async fn stat(
    client: &Bdnd,
    paths: &[String],
    dlink: bool,
    blocks: bool,
    thumb: bool,
    as_json: bool,
) -> Result<()> {
    let remote_paths: Vec<RemotePath> = paths
        .iter()
        .map(RemotePath::new)
        .collect::<bdnd_core::Result<_>>()?;
    let opts = MetaOptions {
        dlink,
        thumb,
        extra: true,
        blocks,
    };
    let info = client.fs().metas_by_paths(&remote_paths, &opts).await?;
    if as_json {
        print_json(&info)
    } else {
        for m in &info {
            let mut pairs = vec![
                ("fs_id", m.fs_id.to_string()),
                (
                    "type",
                    if m.isdir == 1 {
                        badge_dir()
                    } else {
                        badge_file()
                    },
                ),
                (
                    "size",
                    format!("{} ({} bytes)", format_bytes(m.size), m.size),
                ),
            ];
            if let Some(ts) = m.server_mtime {
                pairs.push(("modified", format_timestamp(ts)));
            }
            if let Some(md5) = m.decoded_md5() {
                pairs.push(("md5", md5));
            }
            if let Some(ref bl) = m.block_list {
                pairs.push(("blocks", format!("{} chunk(s)", bl.len())));
            }
            if let Some(ref dl) = m.dlink {
                pairs.push(("dlink", dl.clone()));
            }
            print_kv_card(&m.path, &pairs);
        }
        Ok(())
    }
}

pub async fn tree(
    client: &Bdnd,
    path: &str,
    max_depth: Option<usize>,
    as_json: bool,
) -> Result<()> {
    let remote = RemotePath::new(path)?;
    let sp = spinner(&format!("Walking {remote}..."), as_json);
    let res = client
        .fs()
        .walk(
            &remote,
            &WalkOptions {
                max_depth,
                list: ListOptions::default(),
            },
        )
        .await;
    sp.finish_and_clear();
    let entries = res?;
    if as_json {
        let out: Vec<_> = entries
            .iter()
            .map(|e| {
                json!({
                    "depth": e.depth,
                    "path": e.meta.path,
                    "isdir": e.meta.isdir == 1,
                    "size": e.meta.size,
                    "fs_id": e.meta.fs_id,
                })
            })
            .collect();
        print_json(&out)
    } else {
        println!("{}", accent(remote.as_str()));
        if entries.is_empty() {
            println!("{}", muted("  (empty)"));
            return Ok(());
        }
        // Track whether each depth level still has following siblings.
        let mut has_next_at_depth: Vec<bool> = Vec::new();
        for (idx, e) in entries.iter().enumerate() {
            let depth = e.depth;
            let is_last = !entries[idx + 1..]
                .iter()
                .take_while(|later| later.depth >= depth)
                .any(|later| later.depth == depth);
            if has_next_at_depth.len() <= depth {
                has_next_at_depth.resize(depth + 1, false);
            }
            has_next_at_depth[depth] = !is_last;

            let mut prefix = String::new();
            for &cont in has_next_at_depth.iter().take(depth) {
                prefix.push_str(if cont { "│   " } else { "    " });
            }
            let branch = if is_last { "└── " } else { "├── " };
            let name = if e.meta.server_filename.is_empty() {
                e.meta.path.as_str()
            } else {
                e.meta.server_filename.as_str()
            };
            if e.meta.isdir == 1 {
                println!(
                    "{}{}{}",
                    muted(&format!("{prefix}{branch}")),
                    accent(name),
                    accent("/")
                );
            } else {
                println!(
                    "{}{}  {}",
                    muted(&format!("{prefix}{branch}")),
                    name,
                    muted(&format_bytes(e.meta.size))
                );
            }
        }
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn search(
    client: &Bdnd,
    keyword: &str,
    dir: Option<&str>,
    page: u32,
    num: u32,
    all: bool,
    recursion: bool,
    as_json: bool,
) -> Result<()> {
    let dir_path = match dir {
        Some(d) => Some(RemotePath::new(d)?),
        None => None,
    };
    let opts = SearchOptions {
        dir: dir_path,
        recursion,
        page,
        num,
        category: None,
    };
    let items = if all {
        client.fs().search_all(keyword, &opts).await?
    } else {
        client.fs().search(keyword, &opts).await?.0
    };
    if as_json {
        print_json(&items)
    } else {
        print_metas(&items);
        Ok(())
    }
}

pub async fn mkdir(client: &Bdnd, path: &str, parents: bool, as_json: bool) -> Result<()> {
    let remote = RemotePath::new(path)?;
    if parents {
        client.fs().mkdir_all(&remote).await?;
        if as_json {
            print_json(&json!({ "path": remote.as_str(), "ok": true }))
        } else {
            println!("{} Ensured directory {remote}", success("✓"));
            Ok(())
        }
    } else {
        let fs_id = client.fs().mkdir(&remote).await?;
        if as_json {
            print_json(&json!({ "path": remote.as_str(), "fs_id": fs_id }))
        } else {
            println!("{} Created {remote} (fs_id={fs_id})", success("✓"));
            Ok(())
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn copy_or_move(
    client: &Bdnd,
    is_copy: bool,
    sources: &[String],
    dest: &str,
    ondup: &str,
    wait: bool,
    as_json: bool,
) -> Result<()> {
    let src_paths: Vec<RemotePath> = sources
        .iter()
        .map(RemotePath::new)
        .collect::<bdnd_core::Result<_>>()?;
    let dest_path = RemotePath::new(dest)?;
    let opts = FileOpOptions {
        ondup: parse_ondup(ondup)?,
        wait,
        ..FileOpOptions::default()
    };
    let verb = if is_copy { "Copying" } else { "Moving" };
    let sp = spinner(
        &format!("{verb} {} item(s) to {dest_path}...", src_paths.len()),
        as_json,
    );
    let res = if is_copy {
        client.fs().copy(&src_paths, &dest_path, &opts).await
    } else {
        client.fs().move_items(&src_paths, &dest_path, &opts).await
    };
    sp.finish_and_clear();
    let resp = res?;
    if as_json {
        print_json(&resp)
    } else {
        let done = if is_copy { "Copied" } else { "Moved" };
        println!(
            "{} {done} {} item(s) to {dest_path}",
            success("✓"),
            src_paths.len()
        );
        Ok(())
    }
}

pub async fn rename(client: &Bdnd, path: &str, new_name: &str, as_json: bool) -> Result<()> {
    let remote = RemotePath::new(path)?;
    let resp = client
        .fs()
        .rename(&remote, new_name, &FileOpOptions::default())
        .await?;
    if as_json {
        print_json(&resp)
    } else {
        println!("{} Renamed {remote} -> {new_name}", success("✓"));
        Ok(())
    }
}

pub async fn rm(
    client: &Bdnd,
    paths: &[String],
    wait: bool,
    yes: bool,
    as_json: bool,
) -> Result<()> {
    let remote_paths: Vec<RemotePath> = paths
        .iter()
        .map(RemotePath::new)
        .collect::<bdnd_core::Result<_>>()?;
    if !as_json
        && !prompt_confirm(
            &format!("Move {} item(s) to the recycle bin?", remote_paths.len()),
            yes,
            as_json,
        )?
    {
        println!("{}", muted("Aborted."));
        return Ok(());
    }
    let opts = FileOpOptions {
        wait,
        ..FileOpOptions::default()
    };
    let sp = spinner(
        &format!("Deleting {} item(s)...", remote_paths.len()),
        as_json,
    );
    let res = client.fs().delete(&remote_paths, &opts).await;
    sp.finish_and_clear();
    let resp = res?;
    if as_json {
        print_json(&resp)
    } else {
        println!(
            "{} Deleted {} item(s) to recycle bin",
            success("✓"),
            remote_paths.len()
        );
        Ok(())
    }
}

pub async fn quota(client: &Bdnd, as_json: bool) -> Result<()> {
    let q = client.fs().quota().await?;
    if as_json {
        print_json(&q)
    } else {
        let free = if q.total >= q.used {
            q.total - q.used
        } else {
            q.free.unwrap_or(0)
        };
        let pct = if q.total > 0 {
            (q.used as f64 / q.total as f64) * 100.0
        } else {
            0.0
        };
        let bar = format_quota_bar(q.used, q.total, 28);
        let mut pairs = vec![
            ("usage", format!("{bar}  {pct:.1}%")),
            ("used", format_bytes(q.used)),
            ("free", format_bytes(free)),
            ("total", format_bytes(q.total)),
        ];
        if q.expire {
            pairs.push(("note", warn("Some bonus quota expires within 7 days.")));
        }
        print_kv_card("Storage Quota", &pairs);
        Ok(())
    }
}

pub async fn diff(
    client: &Bdnd,
    cursor: Option<&str>,
    all: bool,
    block_list: bool,
    as_json: bool,
) -> Result<()> {
    if all {
        let sp = spinner("Fetching filediff deltas...", as_json);
        let res = client.fs().diff_all(cursor, block_list).await;
        sp.finish_and_clear();
        let (next_cursor, entries, reset) = res?;
        if as_json {
            print_json(&json!({
                "cursor": next_cursor,
                "reset": reset,
                "entries": entries,
            }))
        } else {
            print_kv_card(
                "FileDiff Snapshot",
                &[
                    ("cursor", next_cursor),
                    ("reset", reset.to_string()),
                    ("entries", entries.len().to_string()),
                ],
            );
            Ok(())
        }
    } else {
        let resp = client.fs().diff(cursor, block_list).await?;
        if as_json {
            print_json(&resp)
        } else {
            print_kv_card(
                "FileDiff Page",
                &[
                    ("cursor", resp.cursor),
                    ("has_more", resp.has_more.to_string()),
                    ("reset", resp.reset.to_string()),
                    ("entries", resp.entries.len().to_string()),
                ],
            );
            Ok(())
        }
    }
}
