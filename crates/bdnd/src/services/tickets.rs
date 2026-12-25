//! Download acceleration ticket and membership service.

use crate::client::Bdnd;
use crate::error::Result;
use crate::services::check_errno;
use bdnd_core::api::tickets::{
    ConsumeSpeedupTicket, ConsumeSpeedupTicketResponse, QuerySpeedupTickets,
    QuerySpeedupTicketsResponse,
};
use bdnd_core::types::{PrivilegeType, VipType};

/// High-level acceleration ticket and privilege service.
#[derive(Debug, Clone)]
pub struct TicketsService {
    bdnd: Bdnd,
}

impl TicketsService {
    pub(crate) fn new(bdnd: Bdnd) -> Self {
        Self { bdnd }
    }

    /// List available download speedup tickets (`type=16`).
    pub async fn list_speedup(
        &self,
        vip_type: Option<VipType>,
    ) -> Result<QuerySpeedupTicketsResponse> {
        let tier = match vip_type {
            Some(v) => v,
            None => self.bdnd.require_session().await?.vip,
        };
        let resp = self
            .bdnd
            .execute(&QuerySpeedupTickets { vip_type: tier })
            .await?;
        check_errno(
            "/rest/2.0/membership/priviledge",
            resp.error_code,
            "query speedup tickets failed",
        )?;
        Ok(resp)
    }

    /// Redeem a download speedup ticket `priviledge_id`.
    pub async fn consume_speedup(
        &self,
        priviledge_id: &str,
    ) -> Result<ConsumeSpeedupTicketResponse> {
        let resp = self
            .bdnd
            .execute(&ConsumeSpeedupTicket {
                privilege_type: PrivilegeType::DownloadSpeedup,
                priviledge_id: priviledge_id.to_owned(),
            })
            .await?;
        check_errno(
            "/rest/2.0/membership/priviledge",
            resp.error_code,
            resp.error_msg.clone().unwrap_or_default(),
        )?;
        Ok(resp)
    }
}
