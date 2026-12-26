use crate::ui::progress::IndicatifObserver;
use crate::ui::table::{right_cell, styled_table};
use crate::ui::theme::{format_bytes, muted, parse_byte_size, print_json, success};
use bdnd::{Bdnd, CancelToken, DownloadOptions, Result, UploadOptions};
use bdnd_core::types::{AppId, RemotePath, UploadRtype};
use serde_json::json;
use std::path::Path;
use std::sync::Arc;

fn parse_rtype(raw: &str) -> Result<UploadRtype> {
    match raw.to_ascii_lowercase().as_str() {
        "fail" | "0" => Ok(UploadRtype::Fail),
        "rename" | "1" => Ok(UploadRtype::Rename),
        "rename-diff" | "2" => Ok(UploadRtype::RenameOnDiff),
        "overwrite" | "3" => Ok(UploadRtype::Overwrite),
        other => Err(bdnd::Error::Config(format!(
            "invalid rtype `{other}` (expected fail, rename, rename-diff, or overwrite)"
        ))),
    }
}

fn spawn_ctrl_c_cancel() -> CancelToken {
    let cancel = CancelToken::new();
    let cloned = cancel.clone();
    tokio::spawn(async move {
        let _ = tokio::signal::ctrl_c().await;
        cloned.cancel();
    });
    cancel
}

#[allow(clippy::too_many_arguments)]
pub async fn upload(
    client: &Bdnd,
    local: &Path,
    remote: &str,
    recursive: bool,
    rapid: bool,
    resume: bool,
    use_part_commit: bool,
    concurrency: Option<usize>,
    rtype: &str,
    as_json: bool,
) -> Result<()> {
    let remote_path = RemotePath::new(remote)?;
    let opts = UploadOptions {
        rtype: parse_rtype(rtype)?,
        rapid,
        concurrency,
        use_part_commit: Some(use_part_commit),
        resume,
        observer: Arc::new(IndicatifObserver::new(as_json)),
        cancel: Some(spawn_ctrl_c_cancel()),
        ..UploadOptions::default()
    };

    if recursive || local.is_dir() {
        let reports = client
            .transfer()
            .upload_dir(local, &remote_path, &opts, None)
            .await?;
        if as_json {
            let out: Vec<_> = reports
                .iter()
                .map(|r| {
                    json!({
                        "fs_id": r.fs_id,
                        "path": r.path,
                        "size": r.size,
                        "md5": r.md5,
                        "rapid": r.rapid,
                        "parts_uploaded": r.parts_uploaded,
                        "parts_resumed": r.parts_resumed,
                    })
                })
                .collect();
            print_json(&out)
        } else {
            println!("Uploaded {} file(s) to {remote_path}", reports.len());
            Ok(())
        }
    } else {
        let r = client
            .transfer()
            .upload_file(local, &remote_path, &opts)
            .await?;
        if as_json {
            print_json(&json!({
                "fs_id": r.fs_id,
                "path": r.path,
                "size": r.size,
                "md5": r.md5,
                "rapid": r.rapid,
                "parts_uploaded": r.parts_uploaded,
                "parts_resumed": r.parts_resumed,
            }))
        } else {
            println!(
                "Uploaded {} ({}, fs_id={}, rapid={})",
                r.path,
                format_bytes(r.size),
                r.fs_id,
                r.rapid
            );
            Ok(())
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn download(
    client: &Bdnd,
    remote: &str,
    local: &Path,
    resume: bool,
    verify: bool,
    concurrency: Option<usize>,
    chunk_size: Option<&str>,
    eck: Option<u8>,
    as_json: bool,
) -> Result<()> {
    let remote_path = RemotePath::new(remote)?;
    let dest = if local.is_dir() {
        let name = remote_path
            .as_str()
            .rsplit('/')
            .find(|s| !s.is_empty())
            .unwrap_or("download.bin");
        local.join(name)
    } else {
        local.to_path_buf()
    };
    let parsed_chunk = match chunk_size {
        Some(s) => Some(
            parse_byte_size(s)
                .map_err(|e| bdnd::Error::Config(format!("invalid chunk_size `{s}`: {e}")))?,
        ),
        None => None,
    };
    let opts = DownloadOptions {
        eck,
        concurrency,
        chunk_size: parsed_chunk,
        resume,
        verify_md5: Some(verify),
        observer: Arc::new(IndicatifObserver::new(as_json)),
        cancel: Some(spawn_ctrl_c_cancel()),
        ..DownloadOptions::default()
    };

    let r = client
        .transfer()
        .download_file(&remote_path, &dest, &opts)
        .await?;
    if as_json {
        print_json(&json!({
            "remote_path": r.remote_path,
            "local_path": r.local_path,
            "size": r.size,
            "encrypted": r.encrypted,
            "md5_verified": r.md5_verified,
        }))
    } else {
        println!(
            "Downloaded {} -> {} ({}, encrypted={}, md5_verified={})",
            r.remote_path,
            r.local_path.display(),
            format_bytes(r.size),
            r.encrypted,
            r.md5_verified
        );
        Ok(())
    }
}

fn compact_url(raw: &str) -> String {
    const MAX_LEN: usize = 76;
    let base = raw.split_once('?').map_or(raw, |(head, _)| head);
    let truncated = raw.len() != base.len();
    if base.len() <= MAX_LEN {
        if truncated {
            format!("{base}...")
        } else {
            base.to_owned()
        }
    } else {
        let mut end = MAX_LEN.saturating_sub(3);
        while end > 0 && !base.is_char_boundary(end) {
            end -= 1;
        }
        format!("{}...", &base[..end])
    }
}

pub async fn locate(client: &Bdnd, remote: &str, eck: Option<u8>, as_json: bool) -> Result<()> {
    let remote_path = RemotePath::new(remote)?;
    let loc = client
        .transfer()
        .locate_download(&remote_path, eck, None, AppId::Personal)
        .await?;
    if as_json {
        print_json(&loc)
    } else {
        let mut table = styled_table(&["POOL", "RANK", "ENC", "URL"]);
        for u in &loc.urls {
            table.add_row(vec![
                comfy_table::Cell::new("primary"),
                right_cell(u.rank),
                comfy_table::Cell::new(if u.encrypt == 1 { "yes" } else { "no" }),
                comfy_table::Cell::new(compact_url(&u.url)),
            ]);
        }
        for u in &loc.bakurls {
            table.add_row(vec![
                comfy_table::Cell::new("backup"),
                right_cell(u.rank),
                comfy_table::Cell::new(if u.encrypt == 1 { "yes" } else { "no" }),
                comfy_table::Cell::new(compact_url(&u.url)),
            ]);
        }
        println!("{table}");
        println!("{}", muted("Run with --json for full signed CDN URLs."));
        if let Some(ref k) = loc.encrypt_key {
            println!(
                "{} Encrypt key: mode={} bits={} slice_size={:?}",
                success("•"),
                k.algorithm_mode,
                k.algorithm_bit,
                k.slice_size.or(loc.slice_size)
            );
        }
        Ok(())
    }
}
