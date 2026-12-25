//! Transfer observability, URL/server selection strategies, and checkpoint persistence.

use crate::error::{Error, Result};
use async_trait::async_trait;
use bdnd_core::api::download::LocateDownloadResponse;
use bdnd_core::api::upload::LocateUploadResponse;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Lifecycle and progress events emitted during uploads and downloads.
#[derive(Debug, Clone)]
pub enum TransferEvent {
    /// Upload started hashing a local file.
    UploadHashing {
        remote_path: String,
        total_bytes: u64,
    },
    /// Rapid-upload deduplication succeeded with zero chunks uploaded.
    UploadRapidHit { remote_path: String, fs_id: u64 },
    /// Precreate session allocated.
    UploadPrecreated {
        remote_path: String,
        upload_id: String,
        total_parts: usize,
        missing_parts: usize,
    },
    /// A single upload chunk finished.
    UploadPartDone {
        remote_path: String,
        part_seq: u32,
        part_bytes: u64,
        bytes_done: u64,
        total_bytes: u64,
    },
    /// Upload commit finalized.
    UploadCompleted {
        remote_path: String,
        fs_id: u64,
        total_bytes: u64,
        rapid: bool,
    },
    /// Download URL located.
    DownloadLocated {
        remote_path: String,
        total_bytes: u64,
        encrypted: bool,
        mirror_count: usize,
    },
    /// A single download byte range finished.
    DownloadRangeDone {
        remote_path: String,
        start: u64,
        end: u64,
        bytes_done: u64,
        total_bytes: u64,
    },
    /// Download worker fell back to the next mirror URL.
    DownloadMirrorFallback {
        remote_path: String,
        failed_url: String,
        next_url: String,
        reason: String,
    },
    /// Download verifying file MD5.
    DownloadVerifying { remote_path: String },
    /// Download finished cleanly.
    DownloadCompleted {
        remote_path: String,
        total_bytes: u64,
    },
}

/// Callback interface for tracking transfer progress and lifecycle events.
pub trait TransferObserver: Send + Sync {
    fn on_event(&self, event: TransferEvent);
}

/// No-op [`TransferObserver`].
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopObserver;

impl TransferObserver for NoopObserver {
    fn on_event(&self, _event: TransferEvent) {}
}

/// Closure-backed [`TransferObserver`].
pub struct FnObserver<F>(pub F);

impl<F> TransferObserver for FnObserver<F>
where
    F: Fn(TransferEvent) + Send + Sync,
{
    fn on_event(&self, event: TransferEvent) {
        (self.0)(event);
    }
}

/// Construct a [`FnObserver`] from a closure.
pub fn observer_fn<F>(f: F) -> FnObserver<F>
where
    F: Fn(TransferEvent) + Send + Sync,
{
    FnObserver(f)
}

/// Candidate CDN URL chosen by a [`UrlSelector`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedUrl {
    pub url: String,
    pub encrypted: bool,
}

/// Chooses and orders candidate download URLs from a [`LocateDownloadResponse`].
pub trait UrlSelector: Send + Sync {
    fn select_urls(&self, locate: &LocateDownloadResponse) -> Vec<SelectedUrl>;
}

/// Default [`UrlSelector`] sorting primary `urls` then `bakurls` by ascending `rank`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RankUrlSelector {
    /// When `true`, append `&antdown=ssl` to backup URLs that do not already specify it.
    pub prefer_ssl_backup: bool,
}

impl RankUrlSelector {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn prefer_ssl_backup(mut self, enabled: bool) -> Self {
        self.prefer_ssl_backup = enabled;
        self
    }
}

impl UrlSelector for RankUrlSelector {
    fn select_urls(&self, locate: &LocateDownloadResponse) -> Vec<SelectedUrl> {
        let mut primary = locate.urls.clone();
        primary.sort_by_key(|u| u.rank);
        let mut backup = locate.bakurls.clone();
        backup.sort_by_key(|u| u.rank);

        let mut out: Vec<SelectedUrl> = primary
            .into_iter()
            .map(|u| SelectedUrl {
                url: u.url,
                encrypted: u.encrypt == 1,
            })
            .collect();

        for u in backup {
            let mut url = u.url;
            if self.prefer_ssl_backup && !url.contains("antdown=") {
                let sep = if url.contains('?') { '&' } else { '?' };
                url = format!("{url}{sep}antdown=ssl");
            }
            out.push(SelectedUrl {
                url,
                encrypted: u.encrypt == 1,
            });
        }
        out
    }
}

/// Chooses and orders candidate PCS upload server origins from a [`LocateUploadResponse`].
pub trait ServerSelector: Send + Sync {
    fn select_servers(&self, locate: &LocateUploadResponse) -> Vec<String>;
}

/// Default [`ServerSelector`] yielding `servers[]`, then `host`, then `https://d.pcs.baidu.com`.
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultServerSelector;

impl ServerSelector for DefaultServerSelector {
    fn select_servers(&self, locate: &LocateUploadResponse) -> Vec<String> {
        let mut out = Vec::new();
        for s in &locate.servers {
            let origin = normalize_origin(&s.server);
            if !origin.is_empty() && !out.contains(&origin) {
                out.push(origin);
            }
        }
        if !locate.host.is_empty() {
            let origin = normalize_origin(&locate.host);
            if !out.contains(&origin) {
                out.push(origin);
            }
        }
        if out.is_empty() {
            out.push("https://d.pcs.baidu.com".to_owned());
        }
        out
    }
}

/// Look up the optional HTTP `Host` header override matching `server_origin` inside `locate`.
pub fn server_host_header(locate: &LocateUploadResponse, server_origin: &str) -> Option<String> {
    let target = normalize_origin(server_origin);
    locate.servers.iter().find_map(|s| {
        if normalize_origin(&s.server) == target {
            s.host.clone().filter(|h| !h.is_empty())
        } else {
            None
        }
    })
}

fn normalize_origin(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_owned()
    } else {
        format!("https://{trimmed}")
    }
}

/// Persisted state for resuming an interrupted chunked upload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadCheckpoint {
    pub remote_path: String,
    pub file_size: u64,
    pub chunk_size: u64,
    pub upload_id: String,
    pub block_list: Vec<String>,
    /// Map of `partseq -> server_md5` for already uploaded parts.
    pub completed_parts: BTreeMap<u32, String>,
}

/// Persisted state for resuming an interrupted ranged download.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadCheckpoint {
    pub remote_path: String,
    pub total_bytes: u64,
    pub chunk_size: u64,
    /// Completed range start offsets.
    pub completed_ranges: Vec<u64>,
}

/// Pluggable persistence for resumable upload and download checkpoints.
#[async_trait]
pub trait TransferCheckpointer: Send + Sync {
    async fn load_upload(&self, key: &str) -> Result<Option<UploadCheckpoint>>;
    async fn save_upload(&self, key: &str, cp: &UploadCheckpoint) -> Result<()>;
    async fn remove_upload(&self, key: &str) -> Result<()>;

    async fn load_download(&self, key: &str) -> Result<Option<DownloadCheckpoint>>;
    async fn save_download(&self, key: &str, cp: &DownloadCheckpoint) -> Result<()>;
    async fn remove_download(&self, key: &str) -> Result<()>;
}

/// No-op [`TransferCheckpointer`].
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopCheckpointer;

#[async_trait]
impl TransferCheckpointer for NoopCheckpointer {
    async fn load_upload(&self, _key: &str) -> Result<Option<UploadCheckpoint>> {
        Ok(None)
    }
    async fn save_upload(&self, _key: &str, _cp: &UploadCheckpoint) -> Result<()> {
        Ok(())
    }
    async fn remove_upload(&self, _key: &str) -> Result<()> {
        Ok(())
    }
    async fn load_download(&self, _key: &str) -> Result<Option<DownloadCheckpoint>> {
        Ok(None)
    }
    async fn save_download(&self, _key: &str, _cp: &DownloadCheckpoint) -> Result<()> {
        Ok(())
    }
    async fn remove_download(&self, _key: &str) -> Result<()> {
        Ok(())
    }
}

/// File-backed [`TransferCheckpointer`] storing JSON checkpoint files inside a directory.
#[derive(Debug, Clone)]
pub struct JsonFileCheckpointer {
    dir: PathBuf,
}

impl JsonFileCheckpointer {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path_for(&self, prefix: &str, key: &str) -> PathBuf {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for b in key.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        self.dir.join(format!("{prefix}-{h:016x}.json"))
    }
}

#[async_trait]
impl TransferCheckpointer for JsonFileCheckpointer {
    async fn load_upload(&self, key: &str) -> Result<Option<UploadCheckpoint>> {
        load_json(self.path_for("upload", key)).await
    }

    async fn save_upload(&self, key: &str, cp: &UploadCheckpoint) -> Result<()> {
        save_json(self.path_for("upload", key), cp).await
    }

    async fn remove_upload(&self, key: &str) -> Result<()> {
        remove_if_exists(self.path_for("upload", key)).await
    }

    async fn load_download(&self, key: &str) -> Result<Option<DownloadCheckpoint>> {
        load_json(self.path_for("download", key)).await
    }

    async fn save_download(&self, key: &str, cp: &DownloadCheckpoint) -> Result<()> {
        save_json(self.path_for("download", key), cp).await
    }

    async fn remove_download(&self, key: &str) -> Result<()> {
        remove_if_exists(self.path_for("download", key)).await
    }
}

async fn load_json<T: for<'de> Deserialize<'de>>(path: PathBuf) -> Result<Option<T>> {
    match tokio::fs::read(&path).await {
        Ok(bytes) => Ok(Some(
            serde_json::from_slice(&bytes).map_err(|e| Error::Transfer(e.to_string()))?,
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::Io(e)),
    }
}

async fn save_json<T: Serialize>(path: PathBuf, value: &T) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        tokio::fs::create_dir_all(parent).await?;
    }
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| Error::Transfer(e.to_string()))?;
    tokio::fs::write(&path, bytes).await?;
    Ok(())
}

async fn remove_if_exists(path: PathBuf) -> Result<()> {
    match tokio::fs::remove_file(&path).await {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Error::Io(e)),
    }
}
