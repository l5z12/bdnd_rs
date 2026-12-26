//! File system, directory walking, search, quota, and incremental diff service.

use crate::client::Bdnd;
use crate::error::{Error, Result};
use crate::services::{PollOptions, check_errno};
use bdnd_core::api::fs::{
    FileDiff, FileDiffResponse, FileManager, FileManagerItem, FileManagerOpera,
    FileManagerResponse, FileMeta, FileMetas, FileMetasSelector, ListDir, Quota, QuotaResponse,
    SearchFiles, TaskQuery,
};
use bdnd_core::api::share::ShareTaskQuery;
use bdnd_core::api::upload::CreateCommit;
use bdnd_core::types::{AppId, AsyncMode, FileCategory, OnDup, RemotePath, SortOrder, UploadRtype};
use std::time::Instant;

/// Options for [`FsService::list`].
#[derive(Debug, Clone)]
pub struct ListOptions {
    pub order: SortOrder,
    pub desc: bool,
    pub start: u32,
    pub limit: u32,
    pub show_empty: bool,
}

impl Default for ListOptions {
    fn default() -> Self {
        Self {
            order: SortOrder::Name,
            desc: false,
            start: 0,
            limit: 1000,
            show_empty: true,
        }
    }
}

/// Options for [`FsService::search`].
#[derive(Debug, Clone)]
pub struct SearchOptions {
    pub dir: Option<RemotePath>,
    pub recursion: bool,
    pub page: u32,
    pub num: u32,
    pub category: Option<FileCategory>,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            dir: None,
            recursion: true,
            page: 1,
            num: 100,
            category: None,
        }
    }
}

/// Options for [`FsService::metas_by_paths`] / [`FsService::metas_by_ids`].
#[derive(Debug, Clone, Default)]
pub struct MetaOptions {
    pub dlink: bool,
    pub thumb: bool,
    pub extra: bool,
    pub blocks: bool,
}

/// Options for copy, move, rename, and delete batch operations.
#[derive(Debug, Clone)]
pub struct FileOpOptions {
    pub async_mode: AsyncMode,
    pub ondup: OnDup,
    pub wait: bool,
    pub poll: PollOptions,
}

impl Default for FileOpOptions {
    fn default() -> Self {
        Self {
            async_mode: AsyncMode::Async,
            ondup: OnDup::Fail,
            wait: true,
            poll: PollOptions::default(),
        }
    }
}

/// Options for recursive directory walking ([`FsService::walk`]).
#[derive(Debug, Clone, Default)]
pub struct WalkOptions {
    /// Maximum recursion depth (`None` for unlimited).
    pub max_depth: Option<usize>,
    /// Listing sort/page options per directory.
    pub list: ListOptions,
}

/// Entry yielded by [`FsService::walk`].
#[derive(Debug, Clone)]
pub struct WalkEntry {
    pub depth: usize,
    pub meta: FileMeta,
}

/// High-level personal Netdisk file system service.
#[derive(Debug, Clone)]
pub struct FsService {
    bdnd: Bdnd,
}

impl FsService {
    pub(crate) fn new(bdnd: Bdnd) -> Self {
        Self { bdnd }
    }

    /// List a single page of a remote directory.
    pub async fn list(&self, path: &RemotePath, opts: &ListOptions) -> Result<Vec<FileMeta>> {
        let resp = self
            .bdnd
            .execute(&ListDir {
                dir: path.clone(),
                order: opts.order,
                desc: opts.desc,
                start: opts.start,
                limit: opts.limit,
                show_empty: opts.show_empty,
            })
            .await?;
        check_errno("/api/list", resp.errno, format!("list failed for {path}"))?;
        Ok(resp.list)
    }

    /// List all entries in a remote directory, automatically paginating until exhausted.
    pub async fn list_all(&self, path: &RemotePath, opts: &ListOptions) -> Result<Vec<FileMeta>> {
        let page_size = opts.limit.max(1);
        let mut all = Vec::new();
        let mut start = opts.start;
        loop {
            let mut page_opts = opts.clone();
            page_opts.start = start;
            page_opts.limit = page_size;
            let page = self.list(path, &page_opts).await?;
            let count = page.len() as u32;
            all.extend(page);
            if count < page_size {
                break;
            }
            start = start.saturating_add(count);
        }
        Ok(all)
    }

    /// Depth-first pre-order recursive walk starting at `root`.
    pub async fn walk(&self, root: &RemotePath, opts: &WalkOptions) -> Result<Vec<WalkEntry>> {
        enum Pending {
            Expand { dir: RemotePath, depth: usize },
            Emit(Box<WalkEntry>),
        }

        let mut out = Vec::new();
        let mut stack = vec![Pending::Expand {
            dir: root.clone(),
            depth: 0,
        }];

        while let Some(item) = stack.pop() {
            match item {
                Pending::Emit(entry) => out.push(*entry),
                Pending::Expand { dir, depth } => {
                    let entries = self.list_all(&dir, &opts.list).await?;
                    for meta in entries.into_iter().rev() {
                        let is_dir = meta.isdir == 1;
                        let can_descend = is_dir && opts.max_depth.is_none_or(|max| depth < max);
                        if can_descend && let Ok(sub) = RemotePath::new(&meta.path) {
                            stack.push(Pending::Expand {
                                dir: sub,
                                depth: depth + 1,
                            });
                        }
                        stack.push(Pending::Emit(Box::new(WalkEntry { depth, meta })));
                    }
                }
            }
        }
        Ok(out)
    }

    /// Fetch metadata for a single remote path, returning `Ok(None)` if not found.
    pub async fn stat(&self, path: &RemotePath, opts: &MetaOptions) -> Result<Option<FileMeta>> {
        let list = self
            .metas_by_paths(std::slice::from_ref(path), opts)
            .await?;
        Ok(list.into_iter().next())
    }

    /// Fetch metadata for multiple remote paths.
    pub async fn metas_by_paths(
        &self,
        paths: &[RemotePath],
        opts: &MetaOptions,
    ) -> Result<Vec<FileMeta>> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let resp = self
            .bdnd
            .execute(&FileMetas {
                selector: FileMetasSelector::Paths(paths.to_vec()),
                dlink: opts.dlink,
                thumb: opts.thumb,
                extra: opts.extra,
                blocks: opts.blocks,
            })
            .await?;
        check_errno("/api/filemetas", resp.errno, "filemetas lookup failed")?;
        Ok(resp.info)
    }

    /// Fetch metadata for multiple 64-bit `fs_id` values.
    pub async fn metas_by_ids(&self, ids: &[u64], opts: &MetaOptions) -> Result<Vec<FileMeta>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let resp = self
            .bdnd
            .execute(&FileMetas {
                selector: FileMetasSelector::FsIds(ids.to_vec()),
                dlink: opts.dlink,
                thumb: opts.thumb,
                extra: opts.extra,
                blocks: opts.blocks,
            })
            .await?;
        check_errno("/api/filemetas", resp.errno, "filemetas lookup failed")?;
        Ok(resp.info)
    }

    /// Search a single page of files matching `keyword`.
    pub async fn search(
        &self,
        keyword: &str,
        opts: &SearchOptions,
    ) -> Result<(Vec<FileMeta>, bool)> {
        let resp = self
            .bdnd
            .execute(&SearchFiles {
                keyword: keyword.to_owned(),
                dir: opts.dir.clone(),
                recursion: opts.recursion,
                page: opts.page,
                num: opts.num,
                category: opts.category,
            })
            .await?;
        check_errno("/api/search", resp.errno, "search failed")?;
        Ok((resp.list, resp.has_more != 0))
    }

    /// Search across all pages until `has_more == 0`.
    pub async fn search_all(&self, keyword: &str, opts: &SearchOptions) -> Result<Vec<FileMeta>> {
        let mut all = Vec::new();
        let mut page = opts.page.max(1);
        loop {
            let mut page_opts = opts.clone();
            page_opts.page = page;
            let (items, has_more) = self.search(keyword, &page_opts).await?;
            all.extend(items);
            if !has_more {
                break;
            }
            page += 1;
        }
        Ok(all)
    }

    /// Create a single remote directory (returns `fs_id`).
    pub async fn mkdir(&self, path: &RemotePath) -> Result<u64> {
        let resp = self
            .bdnd
            .execute(&CreateCommit {
                path: path.clone(),
                target_path: None,
                size: 0,
                isdir: true,
                uploadid: None,
                block_list: Vec::new(),
                rtype: UploadRtype::Fail,
                local_ctime: None,
                local_mtime: None,
            })
            .await?;
        // -8 means already exists; treat as error only on non-zero other codes in mkdir
        check_errno(
            "/api/create",
            resp.errno,
            format!("mkdir failed for {path}"),
        )?;
        Ok(resp.fs_id)
    }

    /// Ensure `path` and every ancestor directory exists (ignoring already-exists `-8`).
    pub async fn mkdir_all(&self, path: &RemotePath) -> Result<()> {
        let raw = path.as_str();
        if raw == "/" {
            return Ok(());
        }
        let mut current = String::new();
        for seg in raw.split('/').filter(|s| !s.is_empty()) {
            current.push('/');
            current.push_str(seg);
            let sub = RemotePath::new(&current)?;
            match self.mkdir(&sub).await {
                Ok(_) => {}
                Err(Error::Api { code: -8, .. }) => {}
                Err(err) => return Err(err),
            }
        }
        Ok(())
    }

    /// Copy one or more items to `dest` directory.
    pub async fn copy(
        &self,
        sources: &[RemotePath],
        dest: &RemotePath,
        opts: &FileOpOptions,
    ) -> Result<FileManagerResponse> {
        let items = sources
            .iter()
            .map(|src| FileManagerItem::CopyOrMove {
                path: src.clone(),
                dest: dest.clone(),
                newname: basename(src),
                ondup: Some(opts.ondup),
            })
            .collect();
        self.exec_filemanager(FileManagerOpera::Copy, items, opts)
            .await
    }

    /// Move one or more items to `dest` directory.
    pub async fn move_items(
        &self,
        sources: &[RemotePath],
        dest: &RemotePath,
        opts: &FileOpOptions,
    ) -> Result<FileManagerResponse> {
        let items = sources
            .iter()
            .map(|src| FileManagerItem::CopyOrMove {
                path: src.clone(),
                dest: dest.clone(),
                newname: basename(src),
                ondup: Some(opts.ondup),
            })
            .collect();
        self.exec_filemanager(FileManagerOpera::Move, items, opts)
            .await
    }

    /// Rename a single file or directory in place.
    pub async fn rename(
        &self,
        path: &RemotePath,
        new_name: &str,
        opts: &FileOpOptions,
    ) -> Result<FileManagerResponse> {
        let items = vec![FileManagerItem::Rename {
            path: path.clone(),
            newname: new_name.to_owned(),
        }];
        self.exec_filemanager(FileManagerOpera::Rename, items, opts)
            .await
    }

    /// Move one or more items to the recycle bin.
    pub async fn delete(
        &self,
        paths: &[RemotePath],
        opts: &FileOpOptions,
    ) -> Result<FileManagerResponse> {
        let items = paths
            .iter()
            .cloned()
            .map(FileManagerItem::DeletePath)
            .collect();
        self.exec_filemanager(FileManagerOpera::Delete, items, opts)
            .await
    }

    /// Query storage quota.
    pub async fn quota(&self) -> Result<QuotaResponse> {
        let resp = self.bdnd.execute(&Quota::default()).await?;
        check_errno("/api/quota", resp.errno, "quota query failed")?;
        Ok(resp)
    }

    /// Fetch a single incremental file-tree diff page.
    pub async fn diff(&self, cursor: Option<&str>, block_list: bool) -> Result<FileDiffResponse> {
        let resp = self
            .bdnd
            .execute(&FileDiff {
                cursor: cursor.unwrap_or("null").to_owned(),
                block_list,
            })
            .await?;
        check_errno("/api/filediff", resp.errno, "filediff failed")?;
        Ok(resp)
    }

    /// Drain all available incremental diff pages starting from `cursor`.
    pub async fn diff_all(
        &self,
        cursor: Option<&str>,
        block_list: bool,
    ) -> Result<(String, Vec<serde_json::Value>, bool)> {
        let mut cur = cursor.map(ToOwned::to_owned);
        let mut entries = Vec::new();
        let mut reset_seen = false;
        loop {
            let page = self.diff(cur.as_deref(), block_list).await?;
            if page.reset {
                reset_seen = true;
            }
            entries.extend(page.entries);
            cur = Some(page.cursor);
            if !page.has_more {
                break;
            }
        }
        Ok((
            cur.unwrap_or_else(|| "null".to_owned()),
            entries,
            reset_seen,
        ))
    }

    async fn exec_filemanager(
        &self,
        opera: FileManagerOpera,
        filelist: Vec<FileManagerItem>,
        opts: &FileOpOptions,
    ) -> Result<FileManagerResponse> {
        let onnest = match opera {
            FileManagerOpera::Copy | FileManagerOpera::Move => Some(opts.ondup),
            FileManagerOpera::Rename | FileManagerOpera::Delete => None,
        };
        let resp = self
            .bdnd
            .execute(&FileManager {
                opera,
                async_mode: opts.async_mode,
                onnest,
                filelist,
            })
            .await?;
        check_errno("/api/filemanager", resp.errno, format!("{opera} failed"))?;
        if opts.wait
            && let Some(task_id) = resp.taskid
            && task_id > 0
        {
            poll_api_task(&self.bdnd, task_id, &opts.poll).await?;
        }
        Ok(resp)
    }
}

fn check_task_status(
    endpoint: &str,
    task_id: u64,
    resp: &bdnd_core::api::share::ShareTaskQueryResponse,
) -> Result<bool> {
    check_errno(endpoint, resp.errno, "task query failed")?;
    if let Some(code) = resp.task_errno
        && code != 0
    {
        return Err(Error::TaskFailed {
            task_id,
            code,
            message: format!("server task failed (task_errno={code})"),
        });
    }
    match resp.status.as_str() {
        "success" => Ok(true),
        "pending" | "running" | "" => Ok(false),
        "failed" => Err(Error::TaskFailed {
            task_id,
            code: resp.task_errno.unwrap_or(-1),
            message: "server task reported failed".to_owned(),
        }),
        other => Err(Error::TaskFailed {
            task_id,
            code: resp.task_errno.unwrap_or(-1),
            message: format!("unexpected server task status: {other}"),
        }),
    }
}

pub(crate) async fn poll_api_task(bdnd: &Bdnd, task_id: u64, opts: &PollOptions) -> Result<()> {
    let start = Instant::now();
    loop {
        if opts
            .cancel
            .as_ref()
            .is_some_and(crate::CancelToken::is_cancelled)
        {
            return Err(Error::Cancelled);
        }
        if let Some(timeout) = opts.timeout
            && start.elapsed() >= timeout
        {
            return Err(Error::TaskTimeout {
                task_id,
                elapsed_ms: start.elapsed().as_millis() as u64,
            });
        }
        let st = bdnd
            .execute(&TaskQuery {
                taskid: task_id,
                app_id: Some(AppId::Personal),
            })
            .await?;
        if check_task_status("/api/taskquery", task_id, &st)? {
            return Ok(());
        }
        tokio::time::sleep(opts.interval).await;
    }
}

pub(crate) async fn poll_share_task(bdnd: &Bdnd, task_id: u64, opts: &PollOptions) -> Result<()> {
    let start = Instant::now();
    loop {
        if opts
            .cancel
            .as_ref()
            .is_some_and(crate::CancelToken::is_cancelled)
        {
            return Err(Error::Cancelled);
        }
        if let Some(timeout) = opts.timeout
            && start.elapsed() >= timeout
        {
            return Err(Error::TaskTimeout {
                task_id,
                elapsed_ms: start.elapsed().as_millis() as u64,
            });
        }
        let st = bdnd.execute(&ShareTaskQuery { taskid: task_id }).await?;
        if check_task_status("/share/taskquery", task_id, &st)? {
            return Ok(());
        }
        tokio::time::sleep(opts.interval).await;
    }
}

fn basename(path: &RemotePath) -> String {
    path.as_str()
        .rsplit('/')
        .find(|s| !s.is_empty())
        .unwrap_or("")
        .to_owned()
}
