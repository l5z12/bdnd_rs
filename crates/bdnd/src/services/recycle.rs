//! Recycle bin service.

use crate::client::Bdnd;
use crate::error::Result;
use crate::services::check_errno;
use bdnd_core::api::recycle::{
    RecycleClear, RecycleDelete, RecycleList, RecycleListResponse, RecycleRestore, RecycleSearch,
    RecycleTaskResponse,
};
use bdnd_core::types::{AsyncMode, RemotePath};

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

    /// Search deleted items by keyword.
    pub async fn search(&self, keyword: &str, page: u32, num: u32) -> Result<RecycleListResponse> {
        let resp = self
            .bdnd
            .execute(&RecycleSearch {
                keyword: keyword.to_owned(),
                page,
                num,
            })
            .await?;
        check_errno("/api/recycle/search", resp.errno, "recycle search failed")?;
        Ok(resp)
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
