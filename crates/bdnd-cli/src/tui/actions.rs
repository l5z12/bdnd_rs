//! Background async task spawners feeding [`AppEvent`] updates back into the TUI loop.

use crate::tui::state::{AccountSummary, ActiveTab, AppEvent, ToastLevel};
use crate::ui::qr::QrMatrix;
use bdnd::{
    Bdnd, CancelToken, DownloadOptions, Error, ListOptions, QrPollStatus, SearchOptions,
    TransferEvent, TransferObserver, UploadOptions, parse_share_link,
};
use bdnd_core::types::{RemotePath, SharePeriod, SortOrder};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;

struct TuiTransferObserver {
    id: u64,
    tx: UnboundedSender<AppEvent>,
}

impl TransferObserver for TuiTransferObserver {
    fn on_event(&self, event: TransferEvent) {
        let _ = self
            .tx
            .send(AppEvent::TransferUpdate { id: self.id, event });
    }
}

pub fn spawn_account_refresh(client: Bdnd, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        if let Some(sess) = client.session().await {
            let name = match client.auth().whoami().await {
                Ok(u) => u
                    .netdisk_name
                    .or(u.baidu_name)
                    .or(u.uname)
                    .unwrap_or_else(|| format!("uk:{}", sess.uk)),
                Err(_) => format!("uk:{}", sess.uk),
            };
            let _ = tx.send(AppEvent::AccountLoaded(AccountSummary {
                uk: sess.uk,
                name,
                vip: sess.vip,
                vip_level: sess.vip_level,
            }));
        }
        if let Ok(q) = client.fs().quota().await {
            let _ = tx.send(AppEvent::QuotaLoaded {
                used: q.used,
                total: q.total,
            });
        }
    });
}

pub fn spawn_load_dir(
    client: Bdnd,
    path: String,
    order: SortOrder,
    desc: bool,
    tx: UnboundedSender<AppEvent>,
) {
    tokio::spawn(async move {
        let remote = match RemotePath::new(&path) {
            Ok(p) => p,
            Err(e) => {
                let _ = tx.send(AppEvent::Error(e.to_string()));
                return;
            }
        };
        let opts = ListOptions {
            order,
            desc,
            limit: 1000,
            ..ListOptions::default()
        };
        match client.fs().list_all(&remote, &opts).await {
            Ok(entries) => {
                let _ = tx.send(AppEvent::DirLoaded {
                    path: remote.to_string(),
                    entries,
                    is_search: false,
                    search_keyword: None,
                });
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("Failed to list {path}: {e}")));
            }
        }
    });
}

pub fn spawn_search(client: Bdnd, keyword: String, dir: String, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        let opts = SearchOptions {
            dir: RemotePath::new(&dir).ok(),
            recursion: true,
            page: 1,
            num: 200,
            category: None,
        };
        match client.fs().search(&keyword, &opts).await {
            Ok((entries, _has_more)) => {
                let _ = tx.send(AppEvent::DirLoaded {
                    path: dir,
                    entries,
                    is_search: true,
                    search_keyword: Some(keyword),
                });
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("Search failed: {e}")));
            }
        }
    });
}

pub fn spawn_load_shares(client: Bdnd, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        match client.share().records(1, 100).await {
            Ok(resp) => {
                let _ = tx.send(AppEvent::SharesLoaded(resp.list));
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("Failed to load shares: {e}")));
            }
        }
    });
}

pub fn spawn_load_recycle(client: Bdnd, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        let root = RemotePath::root();
        match client.recycle().list(&root, 1, 200).await {
            Ok(resp) => {
                let _ = tx.send(AppEvent::RecycleLoaded(resp.list));
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("Failed to load recycle bin: {e}")));
            }
        }
    });
}

pub fn spawn_load_cloud_dl(client: Bdnd, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        match client.cloud_dl().list(0, 50, None).await {
            Ok(resp) => {
                let _ = tx.send(AppEvent::CloudDlLoaded(resp.task_info));
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("Failed to load cloud_dl: {e}")));
            }
        }
    });
}

pub fn spawn_load_tickets(client: Bdnd, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        match client.tickets().list_speedup(None).await {
            Ok(resp) => {
                let _ = tx.send(AppEvent::TicketsLoaded(resp.priviledge_list));
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("Failed to load tickets: {e}")));
            }
        }
    });
}

pub fn spawn_qr_login(client: Bdnd, cancel: CancelToken, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        for attempt in 1..=3usize {
            if cancel.is_cancelled() {
                return;
            }
            let qr = match client.auth().start_qr_login().await {
                Ok(q) => q,
                Err(e) => {
                    let _ = tx.send(AppEvent::LoginFailed(e.to_string()));
                    return;
                }
            };
            let img_url = if qr.img_url.starts_with("//") {
                format!("https:{}", qr.img_url)
            } else {
                qr.img_url.clone()
            };
            let matrix = match qr.qr_png_bytes().await {
                Ok(bytes) => QrMatrix::from_png_bytes(&bytes).ok(),
                Err(_) => None,
            };
            let _ = tx.send(AppEvent::QrReady {
                qr: matrix,
                img_url,
                status: "Waiting for scan with Baidu Netdisk app…".into(),
            });

            let res = qr
                .wait_for_login(Duration::from_secs(180), Some(&cancel), |st| match st {
                    QrPollStatus::Scanned => {
                        let _ = tx.send(AppEvent::QrStatus(
                            "QR scanned — confirm login on your phone…".into(),
                        ));
                    }
                    QrPollStatus::Confirmed { .. } => {
                        let _ = tx.send(AppEvent::QrStatus(
                            "Confirmed — bootstrapping signed session…".into(),
                        ));
                    }
                    _ => {}
                })
                .await;

            match res {
                Ok(sess) => {
                    let name = client
                        .auth()
                        .whoami()
                        .await
                        .ok()
                        .and_then(|u| u.netdisk_name.or(u.baidu_name).or(u.uname))
                        .unwrap_or_else(|| format!("uk:{}", sess.uk));
                    let _ = tx.send(AppEvent::LoginSucceeded(AccountSummary {
                        uk: sess.uk,
                        name,
                        vip: sess.vip,
                        vip_level: sess.vip_level,
                    }));
                    spawn_account_refresh(client.clone(), tx.clone());
                    spawn_load_dir(client, "/".into(), SortOrder::Name, false, tx);
                    return;
                }
                Err(Error::QrExpired) if attempt < 3 => {
                    let _ = tx.send(AppEvent::QrStatus(
                        "QR expired — refreshing automatically…".into(),
                    ));
                    continue;
                }
                Err(Error::Cancelled) => return,
                Err(e) => {
                    let _ = tx.send(AppEvent::LoginFailed(e.to_string()));
                    return;
                }
            }
        }
    });
}

pub fn spawn_cookie_login(
    client: Bdnd,
    bduss: String,
    stoken: String,
    tx: UnboundedSender<AppEvent>,
) {
    tokio::spawn(async move {
        match client.auth().login_with_cookies(&bduss, &stoken).await {
            Ok(sess) => {
                let name = client
                    .auth()
                    .whoami()
                    .await
                    .ok()
                    .and_then(|u| u.netdisk_name.or(u.baidu_name).or(u.uname))
                    .unwrap_or_else(|| format!("uk:{}", sess.uk));
                let _ = tx.send(AppEvent::LoginSucceeded(AccountSummary {
                    uk: sess.uk,
                    name,
                    vip: sess.vip,
                    vip_level: sess.vip_level,
                }));
                spawn_account_refresh(client.clone(), tx.clone());
                spawn_load_dir(client, "/".into(), SortOrder::Name, false, tx);
            }
            Err(e) => {
                let _ = tx.send(AppEvent::LoginFailed(e.to_string()));
            }
        }
    });
}

pub fn spawn_download(
    client: Bdnd,
    job_id: u64,
    remote_path: String,
    local_path: PathBuf,
    cancel: CancelToken,
    tx: UnboundedSender<AppEvent>,
) {
    tokio::spawn(async move {
        let remote = match RemotePath::new(&remote_path) {
            Ok(p) => p,
            Err(e) => {
                let _ = tx.send(AppEvent::TransferFinished {
                    id: job_id,
                    result: Err(e.to_string()),
                });
                return;
            }
        };
        let observer = Arc::new(TuiTransferObserver {
            id: job_id,
            tx: tx.clone(),
        });
        let opts = DownloadOptions {
            resume: true,
            verify_md5: Some(true),
            observer,
            cancel: Some(cancel),
            ..DownloadOptions::default()
        };
        let res = client
            .transfer()
            .download_file(&remote, &local_path, &opts)
            .await;
        let result = match res {
            Ok(r) => Ok(format!("Downloaded {}", r.remote_path)),
            Err(e) => Err(e.to_string()),
        };
        let _ = tx.send(AppEvent::TransferFinished { id: job_id, result });
    });
}

pub fn spawn_upload(
    client: Bdnd,
    job_id: u64,
    local_path: PathBuf,
    remote_path: String,
    cancel: CancelToken,
    tx: UnboundedSender<AppEvent>,
) {
    tokio::spawn(async move {
        let remote = match RemotePath::new(&remote_path) {
            Ok(p) => p,
            Err(e) => {
                let _ = tx.send(AppEvent::TransferFinished {
                    id: job_id,
                    result: Err(e.to_string()),
                });
                return;
            }
        };
        let observer = Arc::new(TuiTransferObserver {
            id: job_id,
            tx: tx.clone(),
        });
        let opts = UploadOptions {
            rapid: true,
            resume: true,
            observer,
            cancel: Some(cancel),
            ..UploadOptions::default()
        };
        let res = client
            .transfer()
            .upload_file(&local_path, &remote, &opts)
            .await;
        let result = match res {
            Ok(r) => Ok(format!("Uploaded {} (rapid={})", r.path, r.rapid)),
            Err(e) => Err(e.to_string()),
        };
        let _ = tx.send(AppEvent::TransferFinished { id: job_id, result });
    });
}

pub fn spawn_mkdir(client: Bdnd, full_path: String, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        let res = match RemotePath::new(&full_path) {
            Ok(p) => client.fs().mkdir(&p).await.map(|_| ()),
            Err(e) => Err(e.into()),
        };
        match res {
            Ok(()) => {
                let _ = tx.send(AppEvent::OpFinished {
                    toast: (ToastLevel::Success, format!("Created {full_path}")),
                    refresh: Some(ActiveTab::Files),
                });
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("mkdir failed: {e}")));
            }
        }
    });
}

pub fn spawn_rename(client: Bdnd, path: String, new_name: String, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        let res = match RemotePath::new(&path) {
            Ok(p) => client
                .fs()
                .rename(&p, &new_name, &bdnd::FileOpOptions::default())
                .await
                .map(|_| ()),
            Err(e) => Err(e.into()),
        };
        match res {
            Ok(()) => {
                let _ = tx.send(AppEvent::OpFinished {
                    toast: (ToastLevel::Success, format!("Renamed to {new_name}")),
                    refresh: Some(ActiveTab::Files),
                });
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("rename failed: {e}")));
            }
        }
    });
}

pub fn spawn_delete(client: Bdnd, paths: Vec<String>, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        let remote_paths: std::result::Result<Vec<RemotePath>, _> =
            paths.iter().map(RemotePath::new).collect();
        let res = match remote_paths {
            Ok(list) => client
                .fs()
                .delete(&list, &bdnd::FileOpOptions::default())
                .await
                .map(|_| list.len()),
            Err(e) => Err(e.into()),
        };
        match res {
            Ok(n) => {
                let _ = tx.send(AppEvent::OpFinished {
                    toast: (
                        ToastLevel::Success,
                        format!("Moved {n} item(s) to recycle bin"),
                    ),
                    refresh: Some(ActiveTab::Files),
                });
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("delete failed: {e}")));
            }
        }
    });
}

pub fn spawn_share_create(
    client: Bdnd,
    fs_ids: Vec<u64>,
    pwd: String,
    period: SharePeriod,
    tx: UnboundedSender<AppEvent>,
) {
    tokio::spawn(async move {
        let public = pwd.is_empty();
        match client.share().create(&fs_ids, &pwd, period, public).await {
            Ok(resp) => {
                let msg = if pwd.is_empty() {
                    format!("Shared: {}", resp.link)
                } else {
                    format!("Shared: {} (pwd: {pwd})", resp.link)
                };
                let _ = tx.send(AppEvent::OpFinished {
                    toast: (ToastLevel::Success, msg),
                    refresh: Some(ActiveTab::Shares),
                });
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("share create failed: {e}")));
            }
        }
    });
}

pub fn spawn_share_cancel(client: Bdnd, share_ids: Vec<u64>, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        match client.share().cancel(&share_ids).await {
            Ok(_) => {
                let _ = tx.send(AppEvent::OpFinished {
                    toast: (
                        ToastLevel::Success,
                        format!("Cancelled {} share(s)", share_ids.len()),
                    ),
                    refresh: Some(ActiveTab::Shares),
                });
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("share cancel failed: {e}")));
            }
        }
    });
}

pub fn spawn_share_inspect(client: Bdnd, link: String, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        let parsed = parse_share_link(&link);
        match client.share().short_url_info(&parsed.shorturl).await {
            Ok(info) => {
                let _ = tx.send(AppEvent::OpFinished {
                    toast: (
                        ToastLevel::Info,
                        format!(
                            "Share {}: shareid={:?}, uk={:?}, {} item(s)",
                            parsed.shorturl,
                            info.shareid,
                            info.uk,
                            info.list.len()
                        ),
                    ),
                    refresh: None,
                });
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("share inspect failed: {e}")));
            }
        }
    });
}

pub fn spawn_recycle_restore(client: Bdnd, fs_ids: Vec<u64>, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        match client.recycle().restore(&fs_ids).await {
            Ok(_) => {
                let _ = tx.send(AppEvent::OpFinished {
                    toast: (
                        ToastLevel::Success,
                        format!("Restored {} item(s)", fs_ids.len()),
                    ),
                    refresh: Some(ActiveTab::Recycle),
                });
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("restore failed: {e}")));
            }
        }
    });
}

pub fn spawn_recycle_delete(client: Bdnd, fs_ids: Vec<u64>, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        match client.recycle().delete(&fs_ids).await {
            Ok(_) => {
                let _ = tx.send(AppEvent::OpFinished {
                    toast: (
                        ToastLevel::Success,
                        format!("Permanently deleted {} item(s)", fs_ids.len()),
                    ),
                    refresh: Some(ActiveTab::Recycle),
                });
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("permanent delete failed: {e}")));
            }
        }
    });
}

pub fn spawn_recycle_clear(client: Bdnd, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        match client.recycle().clear().await {
            Ok(_) => {
                let _ = tx.send(AppEvent::OpFinished {
                    toast: (ToastLevel::Success, "Recycle bin cleared".into()),
                    refresh: Some(ActiveTab::Recycle),
                });
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("clear failed: {e}")));
            }
        }
    });
}

pub fn spawn_cloud_dl_add(
    client: Bdnd,
    url: String,
    save_path: String,
    tx: UnboundedSender<AppEvent>,
) {
    tokio::spawn(async move {
        let res = match RemotePath::new(&save_path) {
            Ok(p) => client.cloud_dl().add(&url, &p).await,
            Err(e) => Err(e.into()),
        };
        match res {
            Ok(resp) => {
                let _ = tx.send(AppEvent::OpFinished {
                    toast: (
                        ToastLevel::Success,
                        format!("Queued cloud_dl task_id={:?}", resp.task_id),
                    ),
                    refresh: Some(ActiveTab::CloudDl),
                });
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("cloud_dl add failed: {e}")));
            }
        }
    });
}

pub fn spawn_cloud_dl_cancel(client: Bdnd, task_id: u64, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        match client.cloud_dl().cancel(task_id).await {
            Ok(_) => {
                let _ = tx.send(AppEvent::OpFinished {
                    toast: (ToastLevel::Success, format!("Cancelled task {task_id}")),
                    refresh: Some(ActiveTab::CloudDl),
                });
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("cancel failed: {e}")));
            }
        }
    });
}

pub fn spawn_cloud_dl_delete(client: Bdnd, task_id: u64, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        match client.cloud_dl().delete(task_id).await {
            Ok(_) => {
                let _ = tx.send(AppEvent::OpFinished {
                    toast: (ToastLevel::Success, format!("Deleted task {task_id}")),
                    refresh: Some(ActiveTab::CloudDl),
                });
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("delete failed: {e}")));
            }
        }
    });
}

pub fn spawn_cloud_dl_clear(client: Bdnd, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        match client.cloud_dl().clear().await {
            Ok(_) => {
                let _ = tx.send(AppEvent::OpFinished {
                    toast: (ToastLevel::Success, "Cleared offline downloads".into()),
                    refresh: Some(ActiveTab::CloudDl),
                });
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("clear failed: {e}")));
            }
        }
    });
}

pub fn spawn_ticket_consume(client: Bdnd, id: String, tx: UnboundedSender<AppEvent>) {
    tokio::spawn(async move {
        match client.tickets().consume_speedup(&id).await {
            Ok(_) => {
                let _ = tx.send(AppEvent::OpFinished {
                    toast: (ToastLevel::Success, format!("Redeemed ticket {id}")),
                    refresh: Some(ActiveTab::Tickets),
                });
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Error(format!("ticket redeem failed: {e}")));
            }
        }
    });
}
