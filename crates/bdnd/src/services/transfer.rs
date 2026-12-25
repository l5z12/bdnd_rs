//! Streaming multi-chunk upload and multi-range download pipelines (with transit decryption,
//! mirror failover, checkpoints, progress observers, bandwidth throttling, and cancellation).

use crate::client::Bdnd;
use crate::error::{Error, Result};
use crate::observer::{
    DownloadCheckpoint, NoopObserver, TransferEvent, TransferObserver, UploadCheckpoint,
    server_host_header,
};
use crate::policy::CancelToken;
use crate::services::check_errno;
use crate::services::fs::MetaOptions;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STD;
use bdnd_core::api::download::{LocateDownload, LocateDownloadResponse};
use bdnd_core::api::upload::{
    CreateCommit, GetPartList, LocateUpload, PartCommit, PartCommitEntry, Precreate, RapidUpload,
    Superfile2Upload, Superfile2UploadResponse,
};
use bdnd_core::crypto::{
    compute_rapid_checkout_offset, compute_slice_md5, compute_upload_chunk_size, decode_baidu_md5,
    md5_hex_lower,
};
use bdnd_core::transit::{TransitDecryptor, align_to_slice};
use bdnd_core::types::{AppId, HexMd5Lower, RemotePath, UploadRtype};
use md5::{Digest, Md5};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::sync::{Mutex, Semaphore};

/// Options controlling [`TransferService::upload_file`] and [`TransferService::upload_bytes`].
#[derive(Clone)]
pub struct UploadOptions {
    pub rtype: UploadRtype,
    pub rapid: bool,
    pub concurrency: Option<usize>,
    pub use_part_commit: Option<bool>,
    pub verify_part_md5: Option<bool>,
    pub resume: bool,
    pub app_id: AppId,
    pub observer: Arc<dyn TransferObserver>,
    pub cancel: Option<CancelToken>,
}

impl Default for UploadOptions {
    fn default() -> Self {
        Self {
            rtype: UploadRtype::Rename,
            rapid: true,
            concurrency: None,
            use_part_commit: None,
            verify_part_md5: None,
            resume: true,
            app_id: AppId::Personal,
            observer: Arc::new(NoopObserver),
            cancel: None,
        }
    }
}

impl std::fmt::Debug for UploadOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UploadOptions")
            .field("rtype", &self.rtype)
            .field("rapid", &self.rapid)
            .field("concurrency", &self.concurrency)
            .field("use_part_commit", &self.use_part_commit)
            .field("verify_part_md5", &self.verify_part_md5)
            .field("resume", &self.resume)
            .field("app_id", &self.app_id)
            .finish_non_exhaustive()
    }
}

/// Summary returned after a successful upload.
#[derive(Debug, Clone)]
pub struct UploadReport {
    pub fs_id: u64,
    pub path: String,
    pub size: u64,
    pub md5: String,
    pub rapid: bool,
    pub parts_uploaded: usize,
    pub parts_resumed: usize,
}

/// Options controlling [`TransferService::download_file`] and [`TransferService::download_bytes`].
#[derive(Clone)]
pub struct DownloadOptions {
    pub app_id: AppId,
    pub eck: Option<u8>,
    pub ehps: Option<u8>,
    pub concurrency: Option<usize>,
    pub chunk_size: Option<u64>,
    pub resume: bool,
    pub verify_md5: Option<bool>,
    pub expected_size: Option<u64>,
    pub expected_md5: Option<String>,
    pub observer: Arc<dyn TransferObserver>,
    pub cancel: Option<CancelToken>,
}

impl Default for DownloadOptions {
    fn default() -> Self {
        Self {
            app_id: AppId::Personal,
            eck: None,
            ehps: None,
            concurrency: None,
            chunk_size: None,
            resume: true,
            verify_md5: None,
            expected_size: None,
            expected_md5: None,
            observer: Arc::new(NoopObserver),
            cancel: None,
        }
    }
}

impl std::fmt::Debug for DownloadOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DownloadOptions")
            .field("app_id", &self.app_id)
            .field("eck", &self.eck)
            .field("ehps", &self.ehps)
            .field("concurrency", &self.concurrency)
            .field("chunk_size", &self.chunk_size)
            .field("resume", &self.resume)
            .field("verify_md5", &self.verify_md5)
            .finish_non_exhaustive()
    }
}

/// Summary returned after a successful file download.
#[derive(Debug, Clone)]
pub struct DownloadReport {
    pub remote_path: String,
    pub local_path: PathBuf,
    pub size: u64,
    pub encrypted: bool,
    pub md5_verified: bool,
}

struct ResolvedFileMeta {
    size: u64,
    md5: Option<String>,
    block_list: Option<Vec<String>>,
}

struct FileHashes {
    file_size: u64,
    chunk_size: u64,
    content_md5: HexMd5Lower,
    slice_md5: HexMd5Lower,
    block_list: Vec<HexMd5Lower>,
    local_ctime: Option<u64>,
    local_mtime: Option<u64>,
}

/// High-level upload and download pipeline service.
#[derive(Debug, Clone)]
pub struct TransferService {
    bdnd: Bdnd,
}

impl TransferService {
    pub(crate) fn new(bdnd: Bdnd) -> Self {
        Self { bdnd }
    }

    /// Locate ranked CDN download URLs and optional transit encryption metadata.
    pub async fn locate_download(
        &self,
        remote: &RemotePath,
        eck: Option<u8>,
        ehps: Option<u8>,
        app_id: AppId,
    ) -> Result<LocateDownloadResponse> {
        self.locate_download_with_size(remote, eck, ehps, app_id, None)
            .await
    }

    /// Locate ranked CDN download URLs, optionally supplying known file size (`dsize`).
    pub async fn locate_download_with_size(
        &self,
        remote: &RemotePath,
        eck: Option<u8>,
        ehps: Option<u8>,
        app_id: AppId,
        dsize: Option<u64>,
    ) -> Result<LocateDownloadResponse> {
        let cfg = self.bdnd.config().await;
        let sess = self.bdnd.require_session().await?;
        let resp = self
            .bdnd
            .execute(&LocateDownload {
                app_id,
                path: remote.clone(),
                eck: eck.unwrap_or(self.bdnd.transfer_defaults().eck),
                ehps: ehps.unwrap_or(cfg.ehps),
                vip: sess.vip,
                open_pflag: 0,
                dsize,
            })
            .await?;
        if let Some(code) = resp.error_code
            && code != 0
        {
            check_errno(
                "/rest/2.0/pcs/file?method=locatedownload",
                code,
                resp.error_msg
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("locatedownload failed"),
            )?;
        }
        if resp.urls.is_empty() && resp.bakurls.is_empty() {
            return Err(Error::Transfer(format!(
                "locatedownload returned no CDN URLs for {remote}"
            )));
        }
        Ok(resp)
    }

    /// Upload a local file to `remote` with rapid-upload, chunked resume, part commits, and
    /// edge server failover.
    pub async fn upload_file(
        &self,
        local_path: impl AsRef<Path>,
        remote: &RemotePath,
        opts: &UploadOptions,
    ) -> Result<UploadReport> {
        let local_path = local_path.as_ref();
        let meta = tokio::fs::metadata(local_path).await?;
        let file_size = meta.len();

        opts.observer.on_event(TransferEvent::UploadHashing {
            remote_path: remote.to_string(),
            total_bytes: file_size,
        });

        let hashes = hash_file_streaming(local_path, file_size, opts.cancel.as_ref()).await?;
        let local_ref = local_path.to_path_buf();
        self.run_upload(remote, hashes, opts, move |offset, len| {
            let path = local_ref.clone();
            async move {
                let mut f = tokio::fs::File::open(&path).await?;
                f.seek(SeekFrom::Start(offset)).await?;
                let mut buf = vec![0u8; len];
                f.read_exact(&mut buf).await?;
                Ok(buf)
            }
        })
        .await
    }

    /// Upload an in-memory byte slice to `remote`.
    pub async fn upload_bytes(
        &self,
        data: impl AsRef<[u8]>,
        remote: &RemotePath,
        opts: &UploadOptions,
    ) -> Result<UploadReport> {
        let bytes = Arc::<[u8]>::from(data.as_ref());
        let file_size = bytes.len() as u64;
        let chunk_size = compute_upload_chunk_size(file_size);
        let content_md5 = md5_hex_lower(&bytes);
        let slice_md5 = compute_slice_md5(&bytes);
        let mut block_list = Vec::new();
        if bytes.is_empty() {
            block_list.push(content_md5.clone());
        } else {
            let mut off = 0usize;
            while off < bytes.len() {
                let end = (off + chunk_size as usize).min(bytes.len());
                block_list.push(md5_hex_lower(&bytes[off..end]));
                off = end;
            }
        }
        let hashes = FileHashes {
            file_size,
            chunk_size,
            content_md5,
            slice_md5,
            block_list,
            local_ctime: None,
            local_mtime: None,
        };
        let shared = Arc::clone(&bytes);
        self.run_upload(remote, hashes, opts, move |offset, len| {
            let shared = Arc::clone(&shared);
            async move {
                let start = offset as usize;
                let end = (start + len).min(shared.len());
                Ok(shared[start..end].to_vec())
            }
        })
        .await
    }

    /// Recursively upload a local directory into `remote_dir`.
    pub async fn upload_dir(
        &self,
        local_dir: impl AsRef<Path>,
        remote_dir: &RemotePath,
        opts: &UploadOptions,
        filter: Option<&(dyn Fn(&Path) -> bool + Send + Sync)>,
    ) -> Result<Vec<UploadReport>> {
        let root = local_dir.as_ref().to_path_buf();
        let mut queue = VecDeque::new();
        queue.push_back(root.clone());
        let mut reports = Vec::new();

        while let Some(dir) = queue.pop_front() {
            let mut rd = tokio::fs::read_dir(&dir).await?;
            while let Some(entry) = rd.next_entry().await? {
                if opts.cancel.as_ref().is_some_and(CancelToken::is_cancelled) {
                    return Err(Error::Cancelled);
                }
                let path = entry.path();
                if filter.is_some_and(|f| !f(&path)) {
                    continue;
                }
                let ftype = entry.file_type().await?;
                if ftype.is_dir() {
                    queue.push_back(path);
                } else if ftype.is_file() {
                    let rel = path
                        .strip_prefix(&root)
                        .map_err(|e| Error::Transfer(e.to_string()))?;
                    let rel_str = rel
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy())
                        .collect::<Vec<_>>()
                        .join("/");
                    let base = remote_dir.as_str().trim_end_matches('/');
                    let dest = RemotePath::new(format!("{base}/{rel_str}"))?;
                    reports.push(self.upload_file(&path, &dest, opts).await?);
                }
            }
        }
        Ok(reports)
    }

    async fn run_upload<R, Fut>(
        &self,
        remote: &RemotePath,
        hashes: FileHashes,
        opts: &UploadOptions,
        read_chunk: R,
    ) -> Result<UploadReport>
    where
        R: Fn(u64, usize) -> Fut + Send + Sync + 'static,
        Fut: std::future::Future<Output = Result<Vec<u8>>> + Send + 'static,
    {
        if opts.cancel.as_ref().is_some_and(CancelToken::is_cancelled) {
            return Err(Error::Cancelled);
        }

        // 1. Optional rapid-upload shortcut with proof-of-possession checkout.
        if opts.rapid {
            let sess = self.bdnd.require_session().await?;
            let data_time = self.bdnd.clock().now_unix_secs();
            let (data_offset, data_length) = compute_rapid_checkout_offset(
                sess.uk,
                &hashes.content_md5,
                data_time,
                hashes.file_size,
            );
            let data_content = if data_length > 0 {
                let slice = read_chunk(data_offset, data_length).await?;
                Some(BASE64_STD.encode(&slice))
            } else {
                None
            };
            let rapid_resp = self
                .bdnd
                .execute(&RapidUpload {
                    path: remote.clone(),
                    target_path: None,
                    content_length: hashes.file_size,
                    content_md5: hashes.content_md5.clone(),
                    slice_md5: hashes.slice_md5.clone(),
                    rtype: opts.rtype,
                    block_list: Some(hashes.block_list.clone()),
                    data_time: Some(data_time),
                    data_offset: Some(data_offset),
                    data_length: Some(data_length),
                    data_content,
                    local_ctime: hashes.local_ctime,
                    local_mtime: hashes.local_mtime,
                })
                .await?;
            if rapid_resp.errno == 0 {
                let fs_id = rapid_resp
                    .info
                    .as_ref()
                    .and_then(|v| v.get("fs_id"))
                    .and_then(|v| {
                        v.as_u64()
                            .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
                    })
                    .unwrap_or(0);
                opts.observer.on_event(TransferEvent::UploadRapidHit {
                    remote_path: remote.to_string(),
                    fs_id,
                });
                opts.observer.on_event(TransferEvent::UploadCompleted {
                    remote_path: remote.to_string(),
                    fs_id,
                    total_bytes: hashes.file_size,
                    rapid: true,
                });
                return Ok(UploadReport {
                    fs_id,
                    path: remote.to_string(),
                    size: hashes.file_size,
                    md5: hashes.content_md5.to_string(),
                    rapid: true,
                    parts_uploaded: 0,
                    parts_resumed: 0,
                });
            }
        }

        let defaults = self.bdnd.transfer_defaults();
        let use_part_commit = opts.use_part_commit.unwrap_or(defaults.use_part_commit);

        let cp_key = format!("{}:{}", remote.as_str(), hashes.content_md5);
        let checkpointer = self.bdnd.checkpointer();
        let total_parts = hashes.block_list.len();
        let all_block_strs: Vec<String> =
            hashes.block_list.iter().map(ToString::to_string).collect();

        // 2. Load checkpoint or initialize session via Precreate.
        let mut completed_parts: BTreeMap<u32, String> = BTreeMap::new();
        let mut upload_id: Option<String> = None;

        if opts.resume
            && let Some(cp) = checkpointer.load_upload(&cp_key).await?
            && cp.file_size == hashes.file_size
            && cp.chunk_size == hashes.chunk_size
            && cp.block_list == all_block_strs
        {
            upload_id = Some(cp.upload_id);
            completed_parts = cp.completed_parts;
        }

        let missing_indices: Vec<u32>;
        if let Some(ref uid) = upload_id {
            // Query staged uncommitted chunks on the server and promote only full verified ones
            // via PartCommit (bnusdk.dll @ 0x180227a10, 0x180224fa0, 0x1802264a0).
            let remaining: Vec<u32> = (0..total_parts as u32)
                .filter(|idx| !completed_parts.contains_key(idx))
                .collect();
            if !remaining.is_empty()
                && use_part_commit
                && let Ok(parts_resp) = self
                    .bdnd
                    .execute(&GetPartList {
                        path: remote.clone(),
                        uploadid: uid.clone(),
                        part_list: remaining.clone(),
                    })
                    .await
                && parts_resp.errno == 0
            {
                let mut staged_to_commit = Vec::new();
                let remaining_set: BTreeSet<u32> = remaining.iter().copied().collect();
                for entry in &parts_resp.part_list {
                    let Some(pid_u64) = entry.get("part_id").and_then(json_as_u64) else {
                        continue;
                    };
                    let Ok(pid) = u32::try_from(pid_u64) else {
                        continue;
                    };
                    if !remaining_set.contains(&pid) || (pid as usize) >= total_parts {
                        continue;
                    }
                    let expected_len = part_len(pid, hashes.chunk_size, hashes.file_size);
                    let Some(part_size) = entry.get("part_size").and_then(json_as_u64) else {
                        continue;
                    };
                    if part_size != expected_len {
                        continue;
                    }
                    let Some(pmd5) = entry.get("part_md5").and_then(serde_json::Value::as_str)
                    else {
                        continue;
                    };
                    let expected_md5 = &hashes.block_list[pid as usize];
                    if !pmd5.eq_ignore_ascii_case(expected_md5.as_str()) {
                        continue;
                    }
                    let Ok(parsed_md5) = HexMd5Lower::new(pmd5) else {
                        continue;
                    };
                    let part_crc32 = entry.get("part_crc32").and_then(json_as_u64).unwrap_or(0);
                    staged_to_commit.push(PartCommitEntry {
                        part_id: pid,
                        part_size,
                        part_md5: parsed_md5,
                        part_crc32,
                    });
                }
                if !staged_to_commit.is_empty()
                    && let Ok(pc) = self
                        .bdnd
                        .execute(&PartCommit {
                            path: remote.clone(),
                            uploadid: uid.clone(),
                            part_info: staged_to_commit.clone(),
                        })
                        .await
                    && pc.errno == 0
                {
                    let committed_ids: Option<BTreeSet<u32>> = pc
                        .data
                        .as_ref()
                        .filter(|d| !d.part_list.is_empty())
                        .map(|d| d.part_list.iter().copied().collect());
                    for entry in staged_to_commit {
                        if committed_ids
                            .as_ref()
                            .is_none_or(|ids| ids.contains(&entry.part_id))
                        {
                            completed_parts
                                .insert(entry.part_id, entry.part_md5.as_str().to_owned());
                        }
                    }
                }
            }
            missing_indices = (0..total_parts as u32)
                .filter(|idx| !completed_parts.contains_key(idx))
                .collect();
        } else {
            let pre = self
                .bdnd
                .execute(&Precreate {
                    path: remote.clone(),
                    target_path: None,
                    size: hashes.file_size,
                    isdir: false,
                    rtype: opts.rtype,
                    block_list: hashes.block_list.clone(),
                    content_md5: Some(hashes.content_md5.clone()),
                    slice_md5: Some(hashes.slice_md5.clone()),
                    local_ctime: hashes.local_ctime,
                    local_mtime: hashes.local_mtime,
                })
                .await?;
            check_errno("/api/precreate", pre.errno, "precreate failed")?;
            if pre.return_type == 2 {
                // Server fulfilled via rapid upload shortcut during precreate.
                if let Some(info) = pre.info.as_ref() {
                    let fs_id = info
                        .get("fs_id")
                        .and_then(|v| {
                            v.as_u64()
                                .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
                        })
                        .unwrap_or(0);
                    let path = info
                        .get("path")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_else(|| remote.as_str())
                        .to_owned();
                    let md5 = info
                        .get("md5")
                        .and_then(serde_json::Value::as_str)
                        .filter(|s| !s.is_empty())
                        .map(decode_baidu_md5)
                        .unwrap_or_else(|| hashes.content_md5.to_string());
                    opts.observer.on_event(TransferEvent::UploadCompleted {
                        remote_path: path.clone(),
                        fs_id,
                        total_bytes: hashes.file_size,
                        rapid: true,
                    });
                    return Ok(UploadReport {
                        fs_id,
                        path,
                        size: hashes.file_size,
                        md5,
                        rapid: true,
                        parts_uploaded: 0,
                        parts_resumed: 0,
                    });
                }
                let commit = self
                    .bdnd
                    .execute(&CreateCommit {
                        path: remote.clone(),
                        target_path: None,
                        size: hashes.file_size,
                        isdir: false,
                        uploadid: if pre.uploadid.is_empty() {
                            None
                        } else {
                            Some(pre.uploadid)
                        },
                        block_list: hashes.block_list.clone(),
                        rtype: opts.rtype,
                        local_ctime: hashes.local_ctime,
                        local_mtime: hashes.local_mtime,
                    })
                    .await?;
                check_errno("/api/create", commit.errno, "rapid commit failed")?;
                opts.observer.on_event(TransferEvent::UploadCompleted {
                    remote_path: commit.path.clone(),
                    fs_id: commit.fs_id,
                    total_bytes: hashes.file_size,
                    rapid: true,
                });
                return Ok(UploadReport {
                    fs_id: commit.fs_id,
                    path: commit.path,
                    size: hashes.file_size,
                    md5: commit
                        .md5
                        .as_deref()
                        .map(decode_baidu_md5)
                        .unwrap_or_else(|| hashes.content_md5.to_string()),
                    rapid: true,
                    parts_uploaded: 0,
                    parts_resumed: 0,
                });
            }
            upload_id = Some(pre.uploadid);
            missing_indices = if pre.block_list.is_empty() {
                (0..total_parts as u32).collect()
            } else {
                pre.block_list
            };
        }

        let upload_id = upload_id.ok_or_else(|| Error::Transfer("missing uploadid".into()))?;
        let parts_resumed = completed_parts.len();
        opts.observer.on_event(TransferEvent::UploadPrecreated {
            remote_path: remote.to_string(),
            upload_id: upload_id.clone(),
            total_parts,
            missing_parts: missing_indices.len(),
        });

        // 3. Locate PCS upload edge servers.
        let cfg = self.bdnd.config().await;
        let loc_resp = self
            .bdnd
            .execute(&LocateUpload {
                app_id: opts.app_id,
                path: remote.clone(),
                uploadid: upload_id.clone(),
                ehps: cfg.ehps,
            })
            .await?;
        let servers = Arc::new(self.bdnd.server_selector().select_servers(&loc_resp));
        let loc_resp = Arc::new(loc_resp);

        // 4. Upload missing chunks concurrently.
        let concurrency = opts
            .concurrency
            .unwrap_or(defaults.upload_concurrency)
            .max(1);
        let verify_part_md5 = opts.verify_part_md5.unwrap_or(defaults.verify_part_md5);

        let sem = Arc::new(Semaphore::new(concurrency));
        let reader = Arc::new(read_chunk);
        let done_bytes = Arc::new(AtomicU64::new(
            completed_parts
                .keys()
                .map(|&idx| part_len(idx, hashes.chunk_size, hashes.file_size))
                .sum(),
        ));
        let state = Arc::new(Mutex::new(completed_parts));
        let mut handles = Vec::with_capacity(missing_indices.len());
        let uploaded_count = missing_indices.len();

        for part_seq in missing_indices {
            let permit = Arc::clone(&sem)
                .acquire_owned()
                .await
                .map_err(|_| Error::Cancelled)?;
            let bdnd = self.bdnd.clone();
            let remote = remote.clone();
            let upload_id = upload_id.clone();
            let servers = Arc::clone(&servers);
            let loc_resp = Arc::clone(&loc_resp);
            let reader = Arc::clone(&reader);
            let state = Arc::clone(&state);
            let done_bytes = Arc::clone(&done_bytes);
            let observer = Arc::clone(&opts.observer);
            let cancel = opts.cancel.clone();
            let app_id = opts.app_id;
            let expected_md5 = hashes.block_list[part_seq as usize].clone();
            let part_offset = (part_seq as u64) * hashes.chunk_size;
            let len = part_len(part_seq, hashes.chunk_size, hashes.file_size) as usize;
            let file_size = hashes.file_size;
            let chunk_size = hashes.chunk_size;
            let all_block_strs = all_block_strs.clone();
            let cp_key = cp_key.clone();
            let resume = opts.resume;

            handles.push(tokio::spawn(async move {
                let _permit = permit;
                if cancel.as_ref().is_some_and(CancelToken::is_cancelled) {
                    return Err(Error::Cancelled);
                }
                let chunk_bytes = reader(part_offset, len).await?;
                let part_size = chunk_bytes.len() as u64;

                let mut last_err = None;
                let mut uploaded_md5 = None;
                for server in servers.iter() {
                    if cancel.as_ref().is_some_and(CancelToken::is_cancelled) {
                        return Err(Error::Cancelled);
                    }
                    bdnd.inner.bandwidth_limiter.acquire(part_size).await;
                    let host_header = server_host_header(&loc_resp, server);
                    let raw_res = bdnd
                        .execute_raw(&Superfile2Upload {
                            server_origin: Some(server.clone()),
                            host_header,
                            app_id,
                            path: remote.clone(),
                            uploadid: upload_id.clone(),
                            partseq: part_seq,
                            partoffset: part_offset,
                            chunk_bytes: chunk_bytes.clone(),
                        })
                        .await;
                    match raw_res {
                        Ok(raw_resp) => {
                            let header_md5 = raw_resp
                                .header("content-md5")
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(ToOwned::to_owned);
                            let r: Superfile2UploadResponse = match raw_resp.json() {
                                Ok(parsed) => parsed,
                                Err(err) => {
                                    last_err = Some(err);
                                    continue;
                                }
                            };
                            if let Some(code) = r.error_code
                                && code != 0
                            {
                                last_err = Some(Error::Api {
                                    endpoint: "/rest/2.0/pcs/superfile2".to_owned(),
                                    code,
                                    message: r
                                        .error_msg
                                        .unwrap_or_else(|| "superfile2 upload failed".to_owned()),
                                });
                                continue;
                            }
                            let returned_md5 = if !r.md5.is_empty() {
                                r.md5
                            } else if let Some(hmd5) = header_md5 {
                                hmd5
                            } else {
                                last_err = Some(Error::Transfer(format!(
                                    "superfile2 upload missing md5 for part {part_seq}"
                                )));
                                continue;
                            };
                            if verify_part_md5
                                && !returned_md5.eq_ignore_ascii_case(expected_md5.as_str())
                            {
                                last_err = Some(Error::ChecksumMismatch {
                                    label: format!("upload part {part_seq}"),
                                    expected: expected_md5.to_string(),
                                    actual: returned_md5,
                                });
                                continue;
                            }
                            uploaded_md5 = Some(returned_md5);
                            break;
                        }
                        Err(err) => {
                            last_err = Some(err);
                        }
                    }
                }
                let part_md5_str = uploaded_md5.ok_or_else(|| {
                    last_err.unwrap_or_else(|| {
                        Error::Transfer(format!("all upload servers failed for part {part_seq}"))
                    })
                })?;

                let new_done = done_bytes.fetch_add(part_size, Ordering::Relaxed) + part_size;
                {
                    let mut st = state.lock().await;
                    st.insert(part_seq, part_md5_str);
                    if resume {
                        let cp = UploadCheckpoint {
                            remote_path: remote.to_string(),
                            file_size,
                            chunk_size,
                            upload_id: upload_id.clone(),
                            block_list: all_block_strs,
                            completed_parts: st.clone(),
                        };
                        bdnd.checkpointer().save_upload(&cp_key, &cp).await?;
                    }
                }
                observer.on_event(TransferEvent::UploadPartDone {
                    remote_path: remote.to_string(),
                    part_seq,
                    part_bytes: part_size,
                    bytes_done: new_done,
                    total_bytes: file_size,
                });
                Ok::<(), Error>(())
            }));
        }

        for h in handles {
            h.await
                .map_err(|e| Error::Transfer(format!("upload worker join error: {e}")))??;
        }

        // 5. Finalize file via CreateCommit.
        let final_block_list = {
            let st = state.lock().await;
            hashes
                .block_list
                .iter()
                .enumerate()
                .map(|(idx, fallback)| {
                    st.get(&(idx as u32))
                        .and_then(|s| HexMd5Lower::new(s).ok())
                        .unwrap_or_else(|| fallback.clone())
                })
                .collect::<Vec<_>>()
        };
        let commit = self
            .bdnd
            .execute(&CreateCommit {
                path: remote.clone(),
                target_path: None,
                size: hashes.file_size,
                isdir: false,
                uploadid: Some(upload_id),
                block_list: final_block_list,
                rtype: opts.rtype,
                local_ctime: hashes.local_ctime,
                local_mtime: hashes.local_mtime,
            })
            .await?;
        check_errno("/api/create", commit.errno, "create commit failed")?;
        if opts.resume {
            let _ = checkpointer.remove_upload(&cp_key).await;
        }

        let committed_path = if commit.path.is_empty() {
            remote.to_string()
        } else {
            commit.path
        };

        opts.observer.on_event(TransferEvent::UploadCompleted {
            remote_path: committed_path.clone(),
            fs_id: commit.fs_id,
            total_bytes: hashes.file_size,
            rapid: false,
        });

        Ok(UploadReport {
            fs_id: commit.fs_id,
            path: committed_path,
            size: hashes.file_size,
            md5: commit
                .md5
                .as_deref()
                .map(decode_baidu_md5)
                .unwrap_or_else(|| hashes.content_md5.to_string()),
            rapid: false,
            parts_uploaded: uploaded_count,
            parts_resumed,
        })
    }

    /// Download a remote file to `local_path` with concurrent range workers, mirror fallback,
    /// automatic transit AES decryption (`encrypt == 1`), checkpoint resume, atomic rename,
    /// and optional MD5 verification.
    pub async fn download_file(
        &self,
        remote: &RemotePath,
        local_path: impl AsRef<Path>,
        opts: &DownloadOptions,
    ) -> Result<DownloadReport> {
        let local_path = local_path.as_ref().to_path_buf();
        let file_meta = self.resolve_file_meta(remote, opts).await?;
        let total_bytes = file_meta.size;

        let locate = self
            .locate_download_with_size(
                remote,
                opts.eck,
                opts.ehps,
                opts.app_id,
                (total_bytes > 0).then_some(total_bytes),
            )
            .await?;
        let urls = Arc::new(self.bdnd.url_selector().select_urls(&locate));
        if urls.is_empty() {
            return Err(Error::Transfer(format!(
                "url selector returned no URLs for {remote}"
            )));
        }

        let any_encrypted = urls.iter().any(|u| u.encrypted);
        let decryptor = if any_encrypted {
            let key = locate.encrypt_key.as_ref().ok_or_else(|| {
                Error::Transfer("encrypted CDN URL returned without encrypt_key".into())
            })?;
            let slice_size = key.slice_size.or(locate.slice_size).unwrap_or(262_144);
            Some((
                Arc::new(TransitDecryptor::new(key, slice_size)?),
                slice_size as u64,
            ))
        } else {
            None
        };

        opts.observer.on_event(TransferEvent::DownloadLocated {
            remote_path: remote.to_string(),
            total_bytes,
            encrypted: any_encrypted,
            mirror_count: urls.len(),
        });

        if let Some(parent) = local_path.parent()
            && !parent.as_os_str().is_empty()
        {
            tokio::fs::create_dir_all(parent).await?;
        }
        let part_path = part_file_path(&local_path);
        if total_bytes == 0 {
            tokio::fs::write(&local_path, &[]).await?;
            opts.observer.on_event(TransferEvent::DownloadCompleted {
                remote_path: remote.to_string(),
                total_bytes: 0,
            });
            return Ok(DownloadReport {
                remote_path: remote.to_string(),
                local_path,
                size: 0,
                encrypted: any_encrypted,
                md5_verified: false,
            });
        }

        let defaults = self.bdnd.transfer_defaults();
        let mut chunk_size = opts
            .chunk_size
            .unwrap_or(defaults.download_chunk_size)
            .max(1);
        if let Some((_, slice_size)) = &decryptor {
            chunk_size = align_chunk_size(chunk_size, *slice_size);
        }

        let cp_key = format!("{}:{}", remote.as_str(), local_path.display());
        let checkpointer = self.bdnd.checkpointer();
        let mut completed: BTreeSet<u64> = BTreeSet::new();
        if opts.resume
            && part_path.exists()
            && let Some(cp) = checkpointer.load_download(&cp_key).await?
            && cp.total_bytes == total_bytes
            && cp.chunk_size == chunk_size
        {
            completed.extend(cp.completed_ranges);
        }

        let file = tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .read(true)
            .truncate(!opts.resume || completed.is_empty())
            .open(&part_path)
            .await?;
        file.set_len(total_bytes).await?;
        let file = Arc::new(Mutex::new(file));

        let mut ranges = Vec::new();
        let mut offset = 0u64;
        while offset < total_bytes {
            let end = offset.saturating_add(chunk_size - 1).min(total_bytes - 1);
            if !completed.contains(&offset) {
                ranges.push((offset, end));
            }
            offset = end + 1;
        }

        let initial_done: u64 = completed
            .iter()
            .map(|&start| {
                let end = start.saturating_add(chunk_size - 1).min(total_bytes - 1);
                end - start + 1
            })
            .sum();
        let done_bytes = Arc::new(AtomicU64::new(initial_done));
        let completed_state = Arc::new(Mutex::new(completed));
        let concurrency = opts
            .concurrency
            .unwrap_or(defaults.download_concurrency)
            .max(1);
        let sem = Arc::new(Semaphore::new(concurrency));
        let ua = Arc::new(self.bdnd.kernel_user_agent().await);

        let mut handles = Vec::with_capacity(ranges.len());
        for (start, end) in ranges {
            let permit = Arc::clone(&sem)
                .acquire_owned()
                .await
                .map_err(|_| Error::Cancelled)?;
            let bdnd = self.bdnd.clone();
            let urls = Arc::clone(&urls);
            let decryptor = decryptor.clone();
            let file = Arc::clone(&file);
            let ua = Arc::clone(&ua);
            let done_bytes = Arc::clone(&done_bytes);
            let completed_state = Arc::clone(&completed_state);
            let observer = Arc::clone(&opts.observer);
            let cancel = opts.cancel.clone();
            let remote_str = remote.to_string();
            let cp_key = cp_key.clone();
            let resume = opts.resume;

            handles.push(tokio::spawn(async move {
                let _permit = permit;
                if cancel.as_ref().is_some_and(CancelToken::is_cancelled) {
                    return Err(Error::Cancelled);
                }
                let mut last_err = None;
                let mut data = None;
                for (i, candidate) in urls.iter().enumerate() {
                    if cancel.as_ref().is_some_and(CancelToken::is_cancelled) {
                        return Err(Error::Cancelled);
                    }
                    match bdnd
                        .get_range_with_retry(&candidate.url, &ua, start, end, &[])
                        .await
                    {
                        Ok(resp) => {
                            let mut buf = resp.body.to_vec();
                            if candidate.encrypted
                                && let Some((ref dec, _)) = decryptor
                            {
                                dec.decrypt_in_place(start, &mut buf)?;
                            }
                            data = Some(buf);
                            break;
                        }
                        Err(err) => {
                            if let Some(next) = urls.get(i + 1) {
                                observer.on_event(TransferEvent::DownloadMirrorFallback {
                                    remote_path: remote_str.clone(),
                                    failed_url: candidate.url.clone(),
                                    next_url: next.url.clone(),
                                    reason: err.to_string(),
                                });
                            }
                            last_err = Some(err);
                        }
                    }
                }
                let buf = data.ok_or_else(|| {
                    last_err.unwrap_or_else(|| {
                        Error::Transfer(format!("all CDN mirrors failed for [{start}..={end}]"))
                    })
                })?;

                {
                    let mut f = file.lock().await;
                    f.seek(SeekFrom::Start(start)).await?;
                    f.write_all(&buf).await?;
                }
                let new_done =
                    done_bytes.fetch_add(buf.len() as u64, Ordering::Relaxed) + buf.len() as u64;
                if resume {
                    let mut st = completed_state.lock().await;
                    st.insert(start);
                    let cp = DownloadCheckpoint {
                        remote_path: remote_str.clone(),
                        total_bytes,
                        chunk_size,
                        completed_ranges: st.iter().copied().collect(),
                    };
                    bdnd.checkpointer().save_download(&cp_key, &cp).await?;
                }
                observer.on_event(TransferEvent::DownloadRangeDone {
                    remote_path: remote_str,
                    start,
                    end,
                    bytes_done: new_done,
                    total_bytes,
                });
                Ok::<(), Error>(())
            }));
        }

        for h in handles {
            h.await
                .map_err(|e| Error::Transfer(format!("download worker join error: {e}")))??;
        }
        {
            let mut f = file.lock().await;
            f.flush().await?;
        }
        drop(file);

        let verify_md5 = opts
            .verify_md5
            .unwrap_or(self.bdnd.transfer_defaults().verify_download_md5);
        let mut md5_verified = false;
        if verify_md5 && let Some(ref raw_expected) = file_meta.md5 {
            let expected = decode_baidu_md5(raw_expected);
            if expected.len() == 32 && expected.bytes().all(|b| b.is_ascii_hexdigit()) {
                opts.observer.on_event(TransferEvent::DownloadVerifying {
                    remote_path: remote.to_string(),
                });
                let actual = md5_file_streaming(&part_path).await?;
                if actual.eq_ignore_ascii_case(&expected) {
                    md5_verified = true;
                } else if opts.expected_md5.is_none()
                    && let Some(ref blocks) = file_meta.block_list
                    && blocks.len() > 1
                {
                    let concat = blocks
                        .iter()
                        .map(|b| decode_baidu_md5(b))
                        .collect::<String>();
                    let composite = md5_hex_lower(concat.as_bytes());
                    if expected.eq_ignore_ascii_case(composite.as_str()) {
                        let block_sz = compute_upload_chunk_size(total_bytes);
                        if total_bytes.div_ceil(block_sz) == blocks.len() as u64 {
                            verify_file_blocks_md5(&part_path, block_sz, blocks, remote.as_str())
                                .await?;
                            md5_verified = true;
                        }
                    } else {
                        return Err(Error::ChecksumMismatch {
                            label: remote.to_string(),
                            expected,
                            actual,
                        });
                    }
                } else {
                    return Err(Error::ChecksumMismatch {
                        label: remote.to_string(),
                        expected,
                        actual,
                    });
                }
            }
        }

        tokio::fs::rename(&part_path, &local_path).await?;
        if opts.resume {
            let _ = checkpointer.remove_download(&cp_key).await;
        }
        opts.observer.on_event(TransferEvent::DownloadCompleted {
            remote_path: remote.to_string(),
            total_bytes,
        });

        Ok(DownloadReport {
            remote_path: remote.to_string(),
            local_path,
            size: total_bytes,
            encrypted: any_encrypted,
            md5_verified,
        })
    }

    /// Download an entire remote file directly into memory.
    pub async fn download_bytes(
        &self,
        remote: &RemotePath,
        opts: &DownloadOptions,
    ) -> Result<Vec<u8>> {
        let total_bytes = self.resolve_file_meta(remote, opts).await?.size;
        if total_bytes == 0 {
            return Ok(Vec::new());
        }
        self.download_range(remote, 0, total_bytes, opts).await
    }

    /// Download an arbitrary unaligned byte slice `[offset, offset + len)` from `remote`,
    /// automatically handling slice alignment and transit AES decryption when `encrypt == 1`.
    pub async fn download_range(
        &self,
        remote: &RemotePath,
        offset: u64,
        len: u64,
        opts: &DownloadOptions,
    ) -> Result<Vec<u8>> {
        if len == 0 {
            return Ok(Vec::new());
        }
        let total_bytes = self.resolve_file_meta(remote, opts).await?.size;
        if total_bytes == 0 || offset >= total_bytes {
            return Ok(Vec::new());
        }
        let end = offset.saturating_add(len - 1).min(total_bytes - 1);
        let locate = self
            .locate_download_with_size(
                remote,
                opts.eck,
                opts.ehps,
                opts.app_id,
                (total_bytes > 0).then_some(total_bytes),
            )
            .await?;
        let urls = self.bdnd.url_selector().select_urls(&locate);
        if urls.is_empty() {
            return Err(Error::Transfer(format!(
                "url selector returned no URLs for {remote}"
            )));
        }
        let decryptor = if urls.iter().any(|u| u.encrypted) {
            let key = locate.encrypt_key.as_ref().ok_or_else(|| {
                Error::Transfer("encrypted CDN URL returned without encrypt_key".into())
            })?;
            let slice_size = key.slice_size.or(locate.slice_size).unwrap_or(262_144);
            Some((TransitDecryptor::new(key, slice_size)?, slice_size as u64))
        } else {
            None
        };
        let ua = self.bdnd.kernel_user_agent().await;
        let mut last_err = None;
        for candidate in &urls {
            let (fetch_start, discard) = if candidate.encrypted
                && let Some((_, slice_size)) = &decryptor
            {
                align_to_slice(offset, *slice_size)
            } else {
                (offset, 0)
            };
            match self
                .bdnd
                .get_range_with_retry(&candidate.url, &ua, fetch_start, end, &[])
                .await
            {
                Ok(resp) => {
                    let mut buf = resp.body.to_vec();
                    if candidate.encrypted
                        && let Some((ref dec, _)) = decryptor
                    {
                        dec.decrypt_in_place(fetch_start, &mut buf)?;
                    }
                    if discard >= buf.len() {
                        return Ok(Vec::new());
                    }
                    buf.drain(..discard);
                    return Ok(buf);
                }
                Err(err) => last_err = Some(err),
            }
        }
        Err(last_err
            .unwrap_or_else(|| Error::Transfer(format!("all CDN mirrors failed for {remote}"))))
    }

    async fn resolve_file_meta(
        &self,
        remote: &RemotePath,
        opts: &DownloadOptions,
    ) -> Result<ResolvedFileMeta> {
        if let Some(size) = opts.expected_size {
            return Ok(ResolvedFileMeta {
                size,
                md5: opts.expected_md5.clone(),
                block_list: None,
            });
        }
        let meta = self
            .bdnd
            .fs()
            .stat(
                remote,
                &MetaOptions {
                    blocks: true,
                    ..MetaOptions::default()
                },
            )
            .await?
            .ok_or_else(|| Error::Transfer(format!("remote file not found: {remote}")))?;
        Ok(ResolvedFileMeta {
            size: meta.size,
            md5: opts.expected_md5.clone().or(meta.md5),
            block_list: meta.block_list,
        })
    }
}

fn json_as_u64(v: &serde_json::Value) -> Option<u64> {
    v.as_u64()
        .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
}

fn part_len(part_seq: u32, chunk_size: u64, file_size: u64) -> u64 {
    let start = (part_seq as u64) * chunk_size;
    file_size.saturating_sub(start).min(chunk_size)
}

fn align_chunk_size(chunk_size: u64, slice_size: u64) -> u64 {
    if slice_size == 0 || chunk_size < slice_size {
        return slice_size.max(1);
    }
    (chunk_size / slice_size) * slice_size
}

fn part_file_path(local_path: &Path) -> PathBuf {
    let mut name = local_path
        .file_name()
        .map(|s| s.to_os_string())
        .unwrap_or_default();
    name.push(".bdnd.part");
    local_path.with_file_name(name)
}

async fn hash_file_streaming(
    path: &Path,
    file_size: u64,
    cancel: Option<&CancelToken>,
) -> Result<FileHashes> {
    let meta = tokio::fs::metadata(path).await?;
    let local_ctime = meta
        .created()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs());
    let local_mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs());

    let chunk_size = compute_upload_chunk_size(file_size);
    let mut file = tokio::fs::File::open(path).await?;
    let mut buf = vec![0u8; 256 * 1024];

    let mut full_hasher = Md5::new();
    let mut slice_hasher = Md5::new();
    let mut slice_remaining = 256 * 1024usize;
    let mut part_hasher = Md5::new();
    let mut part_written = 0u64;
    let mut block_list = Vec::new();

    loop {
        if cancel.is_some_and(CancelToken::is_cancelled) {
            return Err(Error::Cancelled);
        }
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        let data = &buf[..n];
        full_hasher.update(data);
        if slice_remaining > 0 {
            let take = slice_remaining.min(n);
            slice_hasher.update(&data[..take]);
            slice_remaining -= take;
        }

        let mut pos = 0usize;
        while pos < n {
            let room = (chunk_size - part_written) as usize;
            let take = room.min(n - pos);
            part_hasher.update(&data[pos..pos + take]);
            part_written += take as u64;
            pos += take;
            if part_written == chunk_size {
                let digest = part_hasher.finalize_reset();
                block_list.push(HexMd5Lower::new(hex::encode(digest))?);
                part_written = 0;
            }
        }
    }

    let content_md5 = HexMd5Lower::new(hex::encode(full_hasher.finalize()))?;
    let slice_md5 = HexMd5Lower::new(hex::encode(slice_hasher.finalize()))?;
    if part_written > 0 || block_list.is_empty() {
        block_list.push(HexMd5Lower::new(hex::encode(part_hasher.finalize()))?);
    }

    Ok(FileHashes {
        file_size,
        chunk_size,
        content_md5,
        slice_md5,
        block_list,
        local_ctime,
        local_mtime,
    })
}

async fn md5_file_streaming(path: &Path) -> Result<String> {
    let mut file = tokio::fs::File::open(path).await?;
    let mut hasher = Md5::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

async fn verify_file_blocks_md5(
    path: &Path,
    block_size: u64,
    blocks: &[String],
    label: &str,
) -> Result<()> {
    let mut file = tokio::fs::File::open(path).await?;
    let mut buf = vec![0u8; 256 * 1024];
    for (idx, raw_expected) in blocks.iter().enumerate() {
        let expected = decode_baidu_md5(raw_expected);
        let mut hasher = Md5::new();
        let mut remaining = block_size;
        while remaining > 0 {
            #[allow(clippy::cast_possible_truncation)]
            let to_read = buf.len().min(remaining as usize);
            let n = file.read(&mut buf[..to_read]).await?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            remaining -= n as u64;
        }
        let actual = hex::encode(hasher.finalize());
        if !actual.eq_ignore_ascii_case(&expected) {
            return Err(Error::ChecksumMismatch {
                label: format!("{label} (block {idx})"),
                expected,
                actual,
            });
        }
    }
    Ok(())
}
