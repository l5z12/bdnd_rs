//! Sharing, passcode verification, and share-to-drive transfer service.

use crate::client::Bdnd;
use crate::error::Result;
use crate::services::fs::poll_share_task;
use crate::services::{PollOptions, check_errno};
use bdnd_core::api::share::{
    ShareCancel, ShareCancelResponse, ShareList, ShareListResponse, ShareRecord,
    ShareRecordResponse, ShareSet, ShareSetResponse, ShareTransfer, ShareTransferResponse,
    ShareVerify, ShareVerifyResponse, ShortUrlInfo, ShortUrlInfoResponse,
};
use bdnd_core::types::{AsyncMode, OnDup, RemotePath, SharePeriod};

/// Parsed Baidu Netdisk share URL or slug.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedShareLink {
    /// Short URL slug beginning with `'1'` (expected by `/api/shorturlinfo`).
    pub shorturl: String,
    /// Slug without the leading `'1'` (expected by `/share/verify?surl=`).
    pub surl: String,
    /// Extraction passcode extracted from `?pwd=` when present.
    pub pwd: Option<String>,
}

/// Parse a Baidu Netdisk share URL or bare slug into normalized `shorturl`, `surl`, and optional
/// extraction passcode.
///
/// Handles:
/// - `https://pan.baidu.com/s/1AbCdEfG?pwd=wxyz`
/// - `https://pan.baidu.com/share/init?surl=AbCdEfG&pwd=wxyz`
/// - `1AbCdEfG`
/// - `AbCdEfG`
pub fn parse_share_link(input: &str) -> ParsedShareLink {
    let trimmed = input.trim();
    let mut slug: Option<String> = None;
    let mut pwd: Option<String> = None;

    if let Ok(parsed) = url::Url::parse(trimmed) {
        for (k, v) in parsed.query_pairs() {
            match k.as_ref() {
                "pwd" if !v.is_empty() => pwd = Some(v.into_owned()),
                "surl" if !v.is_empty() => slug = Some(v.into_owned()),
                _ => {}
            }
        }
        if slug.is_none() {
            let mut segments = parsed.path_segments().into_iter().flatten();
            while let Some(seg) = segments.next() {
                if seg == "s"
                    && let Some(next) = segments.next()
                    && !next.is_empty()
                {
                    slug = Some(next.to_owned());
                    break;
                }
            }
            if slug.is_none() {
                slug = parsed
                    .path_segments()
                    .and_then(|mut s| s.next_back())
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned);
            }
        }
    } else if let Some((left, right)) = trimmed.split_once('?') {
        slug = Some(left.trim_matches('/').to_owned());
        for pair in right.split('&') {
            if let Some((k, v)) = pair.split_once('=')
                && k == "pwd"
                && !v.is_empty()
            {
                pwd = Some(v.to_owned());
            }
        }
    }

    let raw_slug = slug.unwrap_or_else(|| trimmed.to_owned());
    let clean = raw_slug.trim_matches('/');
    let (shorturl, surl) = if let Some(stripped) = clean.strip_prefix('1') {
        (clean.to_owned(), stripped.to_owned())
    } else {
        (format!("1{clean}"), clean.to_owned())
    };
    ParsedShareLink {
        shorturl,
        surl,
        pwd,
    }
}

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
        check_errno("/share/pset", resp.errno, "share creation failed")?;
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

    /// Inspect share metadata (`shareid`, owner `uk`, top-level `list[]`) for a short URL slug.
    pub async fn short_url_info(&self, shorturl: &str) -> Result<ShortUrlInfoResponse> {
        let resp = self
            .bdnd
            .execute(&ShortUrlInfo {
                shorturl: shorturl.to_owned(),
            })
            .await?;
        check_errno("/api/shorturlinfo", resp.errno, "shorturlinfo failed")?;
        Ok(resp)
    }
}

#[cfg(test)]
mod tests {
    use super::parse_share_link;

    #[test]
    fn test_parse_share_link_variants() {
        let a = parse_share_link("https://pan.baidu.com/s/1AbCdEfG?pwd=wxyz");
        assert_eq!(a.shorturl, "1AbCdEfG");
        assert_eq!(a.surl, "AbCdEfG");
        assert_eq!(a.pwd.as_deref(), Some("wxyz"));

        let b = parse_share_link("https://pan.baidu.com/share/init?surl=AbCdEfG&pwd=1234");
        assert_eq!(b.shorturl, "1AbCdEfG");
        assert_eq!(b.surl, "AbCdEfG");
        assert_eq!(b.pwd.as_deref(), Some("1234"));

        let c = parse_share_link("1XyZ");
        assert_eq!(c.shorturl, "1XyZ");
        assert_eq!(c.surl, "XyZ");
        assert_eq!(c.pwd, None);

        let d = parse_share_link("XyZ");
        assert_eq!(d.shorturl, "1XyZ");
        assert_eq!(d.surl, "XyZ");
        assert_eq!(d.pwd, None);
    }
}
