//! Sharing, passcode verification, and share-to-drive transfer service.

use crate::client::Bdnd;
use crate::error::Result;
use crate::services::fs::poll_share_task;
use crate::services::{PollOptions, check_errno};
use bdnd_core::api::share::{
    ShareCancel, ShareCancelResponse, ShareList, ShareListResponse, ShareRecord,
    ShareRecordResponse, ShareSet, ShareSetResponse, ShareTransfer, ShareTransferResponse,
    ShareVerify, ShareVerifyResponse,
};
use bdnd_core::types::{AsyncMode, OnDup, RemotePath, SharePeriod};

/// High-level sharing service.
#[derive(Debug, Clone)]
pub struct ShareService {
    bdnd: Bdnd,
}

impl ShareService {
    pub(crate) fn new(bdnd: Bdnd) -> Self {
        Self { bdnd }
    }

    /// Create a share link for `fs_ids`.
    pub async fn create(
        &self,
        fs_ids: &[u64],
        pwd: &str,
        period: SharePeriod,
        public: bool,
    ) -> Result<ShareSetResponse> {
        let resp = self
            .bdnd
            .execute(&ShareSet {
                fid_list: fs_ids.to_vec(),
                pwd: pwd.to_owned(),
                period,
                public,
                view_cnt: None,
            })
            .await?;
        check_errno("/share/set", resp.errno, "share creation failed")?;
        Ok(resp)
    }

    /// Verify a share link passcode and return `randsk` (`sekey`).
    pub async fn verify(&self, surl: &str, pwd: &str) -> Result<ShareVerifyResponse> {
        let resp = self
            .bdnd
            .execute(&ShareVerify {
                surl: surl.to_owned(),
                pwd: pwd.to_owned(),
                vcode: None,
                vcode_str: None,
            })
            .await?;
        check_errno("/share/verify", resp.errno, "share verification failed")?;
        Ok(resp)
    }

    /// List entries inside a shared link.
    pub async fn list(
        &self,
        shareid: u64,
        uk: u64,
        dir: Option<&RemotePath>,
        sekey: Option<&str>,
        page: u32,
        num: u32,
    ) -> Result<ShareListResponse> {
        let resp = self
            .bdnd
            .execute(&ShareList {
                shareid,
                uk,
                dir: dir.cloned(),
                page,
                num,
                sekey: sekey.map(ToOwned::to_owned),
            })
            .await?;
        check_errno("/share/list", resp.errno, "share listing failed")?;
        Ok(resp)
    }

    /// Save selected `fs_ids` from a share link into `dest_path`, optionally polling until done.
    #[allow(clippy::too_many_arguments)]
    pub async fn save(
        &self,
        shareid: u64,
        from_uk: u64,
        fs_ids: &[u64],
        dest_path: &RemotePath,
        sekey: Option<&str>,
        ondup: OnDup,
        wait: bool,
        poll: &PollOptions,
    ) -> Result<ShareTransferResponse> {
        let resp = self
            .bdnd
            .execute(&ShareTransfer {
                shareid,
                from_uk,
                force: false,
                sekey: sekey.map(ToOwned::to_owned),
                fsidlist: fs_ids.to_vec(),
                dest_path: dest_path.clone(),
                ondup,
                async_mode: AsyncMode::Adaptive,
            })
            .await?;
        check_errno("/share/transfer", resp.errno, "share transfer failed")?;
        if wait
            && let Some(task_id) = resp.taskid
            && task_id > 0
        {
            poll_share_task(&self.bdnd, task_id, poll).await?;
        }
        Ok(resp)
    }

    /// List active shares created by the current account.
    pub async fn records(&self, page: u32, num: u32) -> Result<ShareRecordResponse> {
        let resp = self.bdnd.execute(&ShareRecord { page, num }).await?;
        check_errno("/share/record", resp.errno, "share records failed")?;
        Ok(resp)
    }

    /// Cancel one or more active shares.
    pub async fn cancel(&self, share_ids: &[u64]) -> Result<ShareCancelResponse> {
        let resp = self
            .bdnd
            .execute(&ShareCancel {
                shareid_list: share_ids.to_vec(),
            })
            .await?;
        check_errno("/share/cancel", resp.errno, "share cancel failed")?;
        Ok(resp)
    }
}
