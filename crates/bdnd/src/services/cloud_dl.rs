//! Offline download (`cloud_dl`) service.

use crate::client::Bdnd;
use crate::error::Result;
use crate::services::check_errno;
use bdnd_core::api::cloud_dl::{
    CloudDlAddTask, CloudDlAddTaskResponse, CloudDlListTask, CloudDlListTaskResponse,
    CloudDlManageAction, CloudDlManageTask, CloudDlManageTaskResponse, CloudDlQueryOpType,
    CloudDlQueryTask, CloudDlQueryTaskResponse, CloudDlTaskStatus,
};
use bdnd_core::types::RemotePath;

fn extract_error_code(
    extra: &std::collections::BTreeMap<String, serde_json::Value>,
) -> Option<i64> {
    extra
        .get("error_code")
        .or_else(|| extra.get("errno"))
        .and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
        })
}

/// High-level offline download (`cloud_dl`) service.
#[derive(Debug, Clone)]
pub struct CloudDlService {
    bdnd: Bdnd,
}

impl CloudDlService {
    pub(crate) fn new(bdnd: Bdnd) -> Self {
        Self { bdnd }
    }

    /// Submit a magnet/HTTP/FTP/ed2k URL for server-side offline download.
    pub async fn add(
        &self,
        source_url: &str,
        save_path: &RemotePath,
    ) -> Result<CloudDlAddTaskResponse> {
        let resp = self
            .bdnd
            .execute(&CloudDlAddTask {
                source_url: source_url.to_owned(),
                save_path: save_path.clone(),
                selected_idx: None,
                file_sha1: None,
            })
            .await?;
        if let Some(code) = extract_error_code(&resp.extra) {
            check_errno("/rest/2.0/services/cloud_dl", code, "add_task failed")?;
        }
        Ok(resp)
    }

    /// List offline download tasks.
    pub async fn list(
        &self,
        start: u32,
        limit: u32,
        status: Option<CloudDlTaskStatus>,
    ) -> Result<CloudDlListTaskResponse> {
        let resp = self
            .bdnd
            .execute(&CloudDlListTask {
                start,
                limit,
                status,
                need_task_info: true,
            })
            .await?;
        if let Some(code) = extract_error_code(&resp.extra) {
            check_errno("/rest/2.0/services/cloud_dl", code, "list_task failed")?;
        }
        Ok(resp)
    }

    /// Query detailed progress for one or more offline download `task_ids`.
    pub async fn query(&self, task_ids: &[u64]) -> Result<CloudDlQueryTaskResponse> {
        let resp = self
            .bdnd
            .execute(&CloudDlQueryTask {
                task_ids: task_ids.to_vec(),
                op_type: CloudDlQueryOpType::Full,
            })
            .await?;
        if let Some(code) = extract_error_code(&resp.extra) {
            check_errno("/rest/2.0/services/cloud_dl", code, "query_task failed")?;
        }
        Ok(resp)
    }

    /// Cancel an active offline download task.
    pub async fn cancel(&self, task_id: u64) -> Result<CloudDlManageTaskResponse> {
        self.manage(CloudDlManageAction::CancelTask, Some(task_id))
            .await
    }

    /// Delete an offline download task.
    pub async fn delete(&self, task_id: u64) -> Result<CloudDlManageTaskResponse> {
        self.manage(CloudDlManageAction::DeleteTask, Some(task_id))
            .await
    }

    /// Clear completed/failed offline download tasks.
    pub async fn clear(&self) -> Result<CloudDlManageTaskResponse> {
        self.manage(CloudDlManageAction::ClearTask, None).await
    }

    async fn manage(
        &self,
        action: CloudDlManageAction,
        task_id: Option<u64>,
    ) -> Result<CloudDlManageTaskResponse> {
        let resp = self
            .bdnd
            .execute(&CloudDlManageTask { action, task_id })
            .await?;
        check_errno(
            "/rest/2.0/services/cloud_dl",
            resp.error_code.unwrap_or(0),
            format!("{action} failed"),
        )?;
        Ok(resp)
    }
}
