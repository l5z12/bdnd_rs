use crate::output::{format_bytes, print_json, print_table};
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
        println!("(empty)");
        return;
    }
    let rows: Vec<Vec<String>> = items
        .iter()
        .map(|m| {
            vec![
                if m.isdir == 1 { "DIR" } else { "FILE" }.to_owned(),
                if m.isdir == 1 {
                    "-".to_owned()
                } else {
                    format_bytes(m.size)
                },
                m.fs_id.to_string(),
                m.path.clone(),
            ]
        })
        .collect();
    print_table(&["TYPE", "SIZE", "FS_ID", "PATH"], &rows);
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
            println!("{}", m.path);
            println!("  fs_id: {}", m.fs_id);
            println!("  type:  {}", if m.isdir == 1 { "dir" } else { "file" });
            println!("  size:  {} ({} bytes)", format_bytes(m.size), m.size);
            if let Some(ref md5) = m.md5 {
                println!("  md5:   {md5}");
            }
            if let Some(ref dl) = m.dlink {
                println!("  dlink: {dl}");
            }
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
    let entries = client
        .fs()
        .walk(
            &remote,
            &WalkOptions {
                max_depth,
                list: ListOptions::default(),
            },
        )
        .await?;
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
        for e in &entries {
            let indent = "  ".repeat(e.depth);
            let marker = if e.meta.isdir == 1 { "/" } else { "" };
            let name = if e.meta.server_filename.is_empty() {
                &e.meta.path
            } else {
                &e.meta.server_filename
            };
            if e.meta.isdir == 1 {
                println!("{indent}{name}{marker}");
            } else {
                println!("{indent}{name}  ({})", format_bytes(e.meta.size));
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
            println!("Ensured directory {remote}");
            Ok(())
        }
    } else {
        let fs_id = client.fs().mkdir(&remote).await?;
        if as_json {
            print_json(&json!({ "path": remote.as_str(), "fs_id": fs_id }))
        } else {
            println!("Created {remote} (fs_id={fs_id})");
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
    let resp = if is_copy {
        client.fs().copy(&src_paths, &dest_path, &opts).await?
    } else {
        client
            .fs()
            .move_items(&src_paths, &dest_path, &opts)
            .await?
    };
    if as_json {
        print_json(&resp)
    } else {
        let verb = if is_copy { "Copied" } else { "Moved" };
        println!("{verb} {} item(s) to {dest_path}", src_paths.len());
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
        println!("Renamed {remote} -> {new_name}");
        Ok(())
    }
}

pub async fn rm(client: &Bdnd, paths: &[String], wait: bool, as_json: bool) -> Result<()> {
    let remote_paths: Vec<RemotePath> = paths
        .iter()
        .map(RemotePath::new)
        .collect::<bdnd_core::Result<_>>()?;
    let opts = FileOpOptions {
        wait,
        ..FileOpOptions::default()
    };
    let resp = client.fs().delete(&remote_paths, &opts).await?;
    if as_json {
        print_json(&resp)
    } else {
        println!("Deleted {} item(s) to recycle bin", remote_paths.len());
        Ok(())
    }
}

pub async fn quota(client: &Bdnd, as_json: bool) -> Result<()> {
    let q = client.fs().quota().await?;
    if as_json {
        print_json(&q)
    } else {
        let free = q.free.unwrap_or_else(|| q.total.saturating_sub(q.used));
        let pct = if q.total > 0 {
            (q.used as f64 / q.total as f64) * 100.0
        } else {
            0.0
        };
        println!("Total: {}", format_bytes(q.total));
        println!("Used:  {} ({pct:.1}%)", format_bytes(q.used));
        println!("Free:  {}", format_bytes(free));
        if q.expire {
            println!("Note:  Some bonus quota expires within 7 days.");
        }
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
        let (next_cursor, entries, reset) = client.fs().diff_all(cursor, block_list).await?;
        if as_json {
            print_json(&json!({
                "cursor": next_cursor,
                "reset": reset,
                "entries": entries,
            }))
        } else {
            println!("cursor:  {next_cursor}");
            println!("reset:   {reset}");
            println!("entries: {}", entries.len());
            Ok(())
        }
    } else {
        let resp = client.fs().diff(cursor, block_list).await?;
        if as_json {
            print_json(&resp)
        } else {
            println!("cursor:   {}", resp.cursor);
            println!("has_more: {}", resp.has_more);
            println!("reset:    {}", resp.reset);
            println!("entries:  {}", resp.entries.len());
            Ok(())
        }
    }
}
