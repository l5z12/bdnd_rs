//! Recycle bin service.

use crate::client::Bdnd;
use crate::error::Result;
use crate::services::check_errno;
use bdnd_core::api::recycle::{
    RecycleClear, RecycleDelete, RecycleList, RecycleListResponse, RecycleRestore,
    RecycleTaskResponse,
};
use bdnd_core::types::{AsyncMode, RemotePath};
use std::collections::BTreeMap;

/// High-level recycle bin service.
#[derive(Debug, Clone)]
pub struct RecycleService {
    bdnd: Bdnd,
}

impl RecycleService {
    pub(crate) fn new(bdnd: Bdnd) -> Self {
        Self { bdnd }
    }

    /// List deleted items in the recycle bin.
    pub async fn list(&self, dir: &RemotePath, page: u32, num: u32) -> Result<RecycleListResponse> {
        let resp = self
            .bdnd
            .execute(&RecycleList {
                dir: dir.clone(),
                page,
                num,
            })
            .await?;
        check_errno("/api/recycle/list", resp.errno, "recycle list failed")?;
        Ok(resp)
    }

    /// Search deleted items in the personal recycle bin by keyword (client-side filter over
    /// `/api/recycle/list`, since personal Netdisk does not expose `/api/recycle/search`).
    pub async fn search(&self, keyword: &str, page: u32, num: u32) -> Result<RecycleListResponse> {
        const FETCH_PAGE_SIZE: u32 = 100;
        const MAX_PAGES: u32 = 50;

        let needle = keyword.to_lowercase();
        let root = RemotePath::root();
        let mut matched = Vec::new();
        for p in 1..=MAX_PAGES {
            let resp = self.list(&root, p, FETCH_PAGE_SIZE).await?;
            let count = resp.list.len() as u32;
            for item in resp.list {
                let filename = item
                    .get("server_filename")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("");
                let path = item
                    .get("path")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("");
                if filename.to_lowercase().contains(&needle)
                    || path.to_lowercase().contains(&needle)
                {
                    matched.push(item);
                }
            }
            if count < FETCH_PAGE_SIZE {
                break;
            }
        }

        let page_num = page.max(1);
        let page_size = num as usize;
        let start = (page_num as usize - 1).saturating_mul(page_size);
        let list = if page_size == 0 || start >= matched.len() {
            Vec::new()
        } else {
            let end = start.saturating_add(page_size).min(matched.len());
            matched.drain(start..end).collect()
        };
        Ok(RecycleListResponse {
            errno: 0,
            list,
            extra: BTreeMap::new(),
        })
    }

    /// Restore deleted items by `fs_id`.
    pub async fn restore(&self, fs_ids: &[u64]) -> Result<RecycleTaskResponse> {
        let resp = self
            .bdnd
            .execute(&RecycleRestore {
                fidlist: fs_ids.to_vec(),
                async_mode: AsyncMode::Adaptive,
            })
            .await?;
        check_errno("/api/recycle/restore", resp.errno, "recycle restore failed")?;
        Ok(resp)
    }

    /// Permanently delete selected items from the recycle bin.
    pub async fn delete(&self, fs_ids: &[u64]) -> Result<RecycleTaskResponse> {
        let resp = self
            .bdnd
            .execute(&RecycleDelete {
                fidlist: fs_ids.to_vec(),
                async_mode: AsyncMode::Adaptive,
            })
            .await?;
        check_errno("/api/recycle/delete", resp.errno, "recycle delete failed")?;
        Ok(resp)
    }

    /// Empty the entire recycle bin.
    pub async fn clear(&self) -> Result<RecycleTaskResponse> {
        let resp = self.bdnd.execute(&RecycleClear).await?;
        check_errno("/api/recycle/clear", resp.errno, "recycle clear failed")?;
        Ok(resp)
    }
}
