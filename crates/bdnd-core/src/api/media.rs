//! Video/audio streaming, media metadata, and VideoWall management endpoints.

use crate::crypto::compute_videowall_sign;
use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::TransportProfile;
use crate::types::{AppId, GenericPanResponse, RemotePath};
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Media streaming / probe profile (`type`) for `/api/streaming`, `/api/mediainfo`, and OSTP/Enterprise variants.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MediaStreamProfile {
    /// Adaptive 480p HLS video stream (`"M3U8_AUTO_480"`).
    #[serde(rename = "M3U8_AUTO_480")]
    M3u8Auto480,
    /// Adaptive 720p HD HLS video stream (`"M3U8_AUTO_720"`).
    #[default]
    #[serde(rename = "M3U8_AUTO_720")]
    M3u8Auto720,
    /// Adaptive 1080p Full HD HLS video stream (`"M3U8_AUTO_1080"`).
    #[serde(rename = "M3U8_AUTO_1080")]
    M3u8Auto1080,
    /// H.265/HEVC 480p MP4-segmented HLS stream (`"M3U8_MP4_265_480"`).
    #[serde(rename = "M3U8_MP4_265_480")]
    M3u8Mp4265_480,
    /// 160px JPEG thumbnail sprite preview playlist (`"M3U8_THUMB_JPEG_160"`).
    #[serde(rename = "M3U8_THUMB_JPEG_160")]
    M3u8ThumbJpeg160,
    /// SRT subtitle stream (`"M3U8_SUBTITLE_SRT"`).
    #[serde(rename = "M3U8_SUBTITLE_SRT")]
    M3u8SubtitleSrt,
}

impl MediaStreamProfile {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::M3u8Auto480 => "M3U8_AUTO_480",
            Self::M3u8Auto720 => "M3U8_AUTO_720",
            Self::M3u8Auto1080 => "M3U8_AUTO_1080",
            Self::M3u8Mp4265_480 => "M3U8_MP4_265_480",
            Self::M3u8ThumbJpeg160 => "M3U8_THUMB_JPEG_160",
            Self::M3u8SubtitleSrt => "M3U8_SUBTITLE_SRT",
        }
    }
}

impl std::fmt::Display for MediaStreamProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Response from `/api/streaming`, `/mid_enterprise_v2/api/streaming`, and `/mid_mucw/api/ostp/file/streaming`.
///
/// On HTTP `200`, the server returns an HLS M3U8 playlist (`application/x-mpegURL`) on success,
/// or a JSON error envelope containing `errno` (or `error_code`) and optionally `adToken` when
/// ad verification applies.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StreamingResponse {
    /// Server status code (`0` = success; non-zero on error).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional ad verification token (`adToken`) returned when ad verification applies.
    #[serde(default, rename = "adToken")]
    pub ad_token: Option<String>,
    /// Additional streaming error or playlist metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Fetches an HLS or thumbnail streaming playlist for a personal Netdisk video (`/api/streaming`).
///
/// Ref: `browserengine.dll @ 0x180acbd70, 0x180acd000`.
///
/// # Responses
///
/// - `200`: Playlist body - Success - returns the HLS M3U8 playlist.
/// - `!= 0`: JSON error envelope returned by the server (may include `adToken` when ad verification applies).
#[derive(Debug, Clone)]
pub struct Streaming {
    /// Application ID (`250528` personal).
    pub app_id: AppId,
    /// Stream profile.
    pub stream_type: MediaStreamProfile,
    /// Remote video path (sent in the POST form body).
    pub path: RemotePath,
    /// Optional pre-roll ad completion token (`adToken`).
    pub ad_token: Option<String>,
}

impl Endpoint for Streaming {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/streaming";
    type Response = StreamingResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", self.app_id)
            .push("type", self.stream_type)
            .push("ehps", 0)
            .push("isplayer", 1)
            .push("check_blue", 1)
            .push_opt("adToken", self.ad_token.as_deref());
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path);
        Ok(form.into_form())
    }
}

/// Fetches an HLS or thumbnail streaming playlist for a video in an OSTP shared space (`/mid_mucw/api/ostp/file/streaming`).
///
/// Ref: `browserengine.dll @ 0x180acbd70, 0x180acd000`.
///
/// # Responses
///
/// - `200`: Playlist body - Success - returns the HLS M3U8 playlist.
/// - `!= 0`: JSON error envelope returned by the server (may include `adToken` when ad verification applies).
#[derive(Debug, Clone)]
pub struct OstpStreaming {
    /// OSTP shared space application ID (`118511220`).
    pub app_id: AppId,
    /// Target OSTP `sharedSpaceId`.
    pub shared_space_id: String,
    /// Stream profile.
    pub stream_type: MediaStreamProfile,
    /// Remote video path (sent in POST form body).
    pub path: RemotePath,
    /// Optional pre-roll ad token (`adToken`).
    pub ad_token: Option<String>,
}

impl Endpoint for OstpStreaming {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_mucw/api/ostp/file/streaming";
    type Response = StreamingResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", self.app_id)
            .push("type", self.stream_type)
            .push("ehps", 0)
            .push("sharedSpaceId", &self.shared_space_id)
            .push("isplayer", 1)
            .push("check_blue", 1)
            .push_opt("adToken", self.ad_token.as_deref());
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path);
        Ok(form.into_form())
    }
}

/// Fetches an HLS streaming playlist for an Enterprise Netdisk video (`/mid_enterprise_v2/api/streaming`).
///
/// Ref: `browserengine.dll @ 0x1805ecb50, 0x1818442b0`.
///
/// # Responses
///
/// - `200`: Playlist body - Success - returns the HLS M3U8 playlist.
/// - `!= 0`: JSON error envelope returned by the server (may include `adToken` when ad verification applies).
#[derive(Debug, Clone)]
pub struct EnterpriseStreaming {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Stream profile (`type`).
    pub stream_type: MediaStreamProfile,
    /// Remote video path (`path`).
    pub path: RemotePath,
}

impl Endpoint for EnterpriseStreaming {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/streaming";
    type Response = StreamingResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("type", self.stream_type)
            .push("path", &self.path)
            .push("ehps", 0)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

/// Queries codec, resolution, and duration media metadata for a personal video (`/api/mediainfo`).
///
/// Ref: `browserengine.dll @ 0x181844190`.
///
/// # Responses
///
/// - `0`: Success - returns media metadata in `info`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct MediaInfo {
    /// Application ID (`250528` personal).
    pub app_id: AppId,
    /// Media query profile (`type`).
    pub media_type: MediaStreamProfile,
    /// Remote media path (`path`).
    pub path: RemotePath,
}

/// Media metadata returned by [`MediaInfo`] and [`EnterpriseMediaInfo`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MediaInfoResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Media technical metadata (`duration`, `resolution`, `bitrate`, `codec`, `frame_rate`, `audio_streams`).
    #[serde(default)]
    pub info: Option<serde_json::Value>,
    /// Additional media probe fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for MediaInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/mediainfo";
    type Response = MediaInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", self.app_id)
            .push("type", self.media_type)
            .push("path", &self.path)
            .push("ehps", 0);
        Ok(query.into_vec())
    }
}

/// Queries media metadata for an Enterprise Netdisk video (`/mid_enterprise_v2/api/mediainfo`).
///
/// Ref: `browserengine.dll @ 0x181844110`.
///
/// # Responses
///
/// - `0`: Success - returns media metadata in `info`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct EnterpriseMediaInfo {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Media query profile (`type`).
    pub media_type: MediaStreamProfile,
    /// Remote media path (`path`).
    pub path: RemotePath,
}

impl Endpoint for EnterpriseMediaInfo {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/mediainfo";
    type Response = MediaInfoResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("type", self.media_type)
            .push("path", &self.path)
            .push("ehps", 0)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

// === VideoWall (`/videowall/*`) ===

/// Single video descriptor submitted to [`VideoWallManageStart`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoWallFileInfo {
    /// Remote POSIX path of the video file.
    pub path: RemotePath,
    /// Video playback duration in rounded minutes, clamped to a minimum of `1`, as an ASCII decimal string.
    pub duration: String,
    /// 64-bit file ID formatted as an ASCII decimal string (empty string if unavailable).
    pub fsid: String,
}

/// Submits video files for VideoWall metadata scraping, signed with [`compute_videowall_sign`].
///
/// Ref: `browserengine.dll @ 0x180ecf600, 0x180ecf9c0, 0x180ed0360`.
///
/// # Responses
///
/// - `0`: Success.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallManageStart {
    /// Source type (`1` or `2`).
    pub source_type: u32,
    /// Unix timestamp in seconds (hashed with `VIDEOWALL_SIGN_SALT` to produce `sign`).
    pub timestamp: u64,
    /// JSON array of `{ path, duration, fsid }` descriptors (`fileinfolist`).
    pub fileinfolist: Vec<VideoWallFileInfo>,
}

impl Endpoint for VideoWallManageStart {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/manage/start";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let sign = compute_videowall_sign(self.timestamp);
        let mut query = Params::new();
        query
            .push("type", 2)
            .push("source_type", self.source_type)
            .push("timestamp", self.timestamp)
            .push("sign", sign);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("fileinfolist", &self.fileinfolist)?;
        Ok(form.into_form())
    }
}

/// Adds scraped media resources to the user's VideoWall collection (`/videowall/manage/collectadd`).
///
/// Ref: `browserengine.dll @ 0x180ed1240, 0x180ed1b00`.
///
/// # Responses
///
/// - `0`: Success.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallCollectAdd {
    /// Source type (`source_type`).
    pub source_type: u32,
    /// JSON array of resource IDs (`resource_list`).
    pub resource_list: Vec<String>,
}

impl Endpoint for VideoWallCollectAdd {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/manage/collectadd";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("type", 2).push("source_type", self.source_type);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("resource_list", &self.resource_list)?;
        Ok(form.into_form())
    }
}

/// Removes scraped media resources from the user's VideoWall collection, or clears all via `delall` (`/videowall/manage/collectdel`).
///
/// Ref: `browserengine.dll @ 0x180ed2700, 0x180ed2fd0`.
///
/// # Responses
///
/// - `0`: Success.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallCollectDel {
    /// Source type (`source_type`).
    pub source_type: u32,
    /// Delete all collected resources (`delall=1`).
    pub delall: bool,
    /// JSON array of resource IDs (`resource_list`).
    pub resource_list: Vec<String>,
}

impl Endpoint for VideoWallCollectDel {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/manage/collectdel";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("type", 2)
            .push("source_type", self.source_type)
            .push_bool("delall", self.delall);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("resource_list", &self.resource_list)?;
        Ok(form.into_form())
    }
}

/// Lists collected VideoWall media items with pagination (`/videowall/list/collection`).
///
/// Ref: `browserengine.dll @ 0x1805ee390, 0x180ed3d10`.
///
/// # Responses
///
/// - `0`: Success.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallListCollection {
    /// 1-based page number (`page`).
    pub page: u32,
    /// Items per page (`limit`).
    pub limit: u32,
}

impl Endpoint for VideoWallListCollection {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/list/collection";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("page", self.page).push("limit", self.limit);
        Ok(query.into_vec())
    }
}

/// Re-associates a video file `fsid` from `origin_resource_id` to `target_resource_id` (`/videowall/manage/edit`).
///
/// Ref: `browserengine.dll @ 0x180ed4af0, 0x180ed4ec0`.
///
/// # Responses
///
/// - `0`: Success.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallManageEdit {
    /// Target video `fs_id`.
    pub fsid: u64,
    /// Previous scraped resource ID.
    pub origin_resource_id: String,
    /// New scraped resource ID.
    pub target_resource_id: String,
}

impl Endpoint for VideoWallManageEdit {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/manage/edit";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("fsid", self.fsid)
            .push("origin_resource_id", &self.origin_resource_id)
            .push("target_resource_id", &self.target_resource_id);
        Ok(form.into_form())
    }
}

/// Moves VideoWall entries (`pathlist`) under a given `resource_id` (`/videowall/manage/move`).
///
/// Ref: `browserengine.dll @ 0x180ed5c40, 0x180ed6030`.
///
/// # Responses
///
/// - `0`: Success.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallManageMove {
    /// Target VideoWall `resource_id` (sent in query).
    pub resource_id: String,
    /// JSON array of remote video paths (`pathlist`, sent in form body).
    pub pathlist: Vec<RemotePath>,
}

impl Endpoint for VideoWallManageMove {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/manage/move";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("resource_id", &self.resource_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("pathlist", &self.pathlist)?;
        Ok(form.into_form())
    }
}

/// Triggers a VideoWall metadata refresh for `pathlist` (`/videowall/manage/refresh`).
///
/// Ref: `browserengine.dll @ 0x180ed5c40, 0x180ed6030`.
///
/// # Responses
///
/// - `0`: Success.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallManageRefresh {
    /// JSON array of remote paths to refresh (`pathlist`).
    pub pathlist: Vec<RemotePath>,
}

impl Endpoint for VideoWallManageRefresh {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/manage/refresh";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("pathlist", &self.pathlist)?;
        Ok(form.into_form())
    }
}

/// Queries progress of a VideoWall refresh job for `pathlist` (`/videowall/manage/refreshprogress`).
///
/// Ref: `browserengine.dll @ 0x180ed5c40, 0x180ed6030`.
///
/// # Responses
///
/// - `0`: Success.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallManageRefreshProgress {
    /// JSON array of remote paths being refreshed (`pathlist`).
    pub pathlist: Vec<RemotePath>,
}

impl Endpoint for VideoWallManageRefreshProgress {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/manage/refreshprogress";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json("pathlist", &self.pathlist)?;
        Ok(form.into_form())
    }
}

/// Batch streaming endpoint (`/api/batch/streaming`).
///
/// Signed with the lowercase hex digest of `{path}{timestamp}30c0d9cbabc05b57674034e585cd903b`,
/// using a Unix timestamp with a `-28800s` clock offset.
///
/// Ref: `kernel.dll @ 0x1804b87c0`.
///
/// # Responses
///
/// - `0`: Success - returns batch streaming manifest or segment entries.
/// - `!= 0`: Error envelope returned by the server.
///
/// # Example
/// ```ignore
/// let resp = client.execute(&media::BatchStreaming {
///     timestamp: 1_700_000_000,
///     sign: "<batch_sign>".into(),
/// }).await?;
/// ```
///
/// # See also
/// - [`crate::api::im::BaseMboxBatchStreaming`]
#[derive(Debug, Clone)]
pub struct BatchStreaming {
    /// Request Unix timestamp in seconds with a `-28800s` clock offset (`timestamp`).
    pub timestamp: u64,
    /// Batch streaming request signature (`sign`, lowercase hex 16-byte digest of `{path}{timestamp}30c0d9cbabc05b57674034e585cd903b`).
    pub sign: String,
}

/// Response from [`BatchStreaming`] (`/api/batch/streaming`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BatchStreamingResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Returned streaming entries (`list[]` or `data`).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    /// Additional batch streaming metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for BatchStreaming {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/batch/streaming";
    type Response = BatchStreamingResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("timestamp", self.timestamp)
            .push("sign", &self.sign);
        Ok(query.into_vec())
    }
}

/// Fetches a batch of HLS streaming manifests for a star-shared collection (`/star/batch/streaming`).
///
/// Built in `kernel.dll` (`sub_1804AD250`, `"star"` branch), which appends common request parameters
/// and signing via `sub_1807E3A80` before dispatching the HTTP request via `sub_1804B9E80`.
///
/// Ref: `kernel.dll @ sub_1804AD250 (star branch)`.
///
/// # Responses
///
/// - `0`: Success - returns batch streaming manifest entries.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct StarBatchStreaming {
    /// Stream profile (`type`).
    pub stream_type: MediaStreamProfile,
    /// Star/collection key ID (`dk`).
    pub dk: u64,
    /// Owner user ID (`uk`).
    pub uk: u64,
    /// Target file IDs serialized as a JSON array string (`fs_ids`, e.g. `[123,456]`).
    pub fs_ids: Vec<u64>,
}

impl Endpoint for StarBatchStreaming {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/star/batch/streaming";
    type Response = BatchStreamingResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("type", self.stream_type)
            .push("dk", self.dk)
            .push("uk", self.uk)
            .push_json("fs_ids", &self.fs_ids)?;
        Ok(query.into_vec())
    }
}

// === Subtitles & In-Video Search ===

/// Queries resource subtitle metadata (`/api/resource/subtitle`).
///
/// The wrapper `mod 229601` (`fFn`) forwards a form-encoded object via `$fetch.post`
/// without `nodecodeURIComponent`, with no active call site in the bundled ASARs.
///
/// Ref: `core.asar:renderer.js (mod 229601 fFn / H9)`.
///
/// # Responses
///
/// - `0`: Success.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct GetResourceSubtitle {
    /// Form-encoded request parameters forwarded to `/api/resource/subtitle`.
    pub params: BTreeMap<String, String>,
}

impl Endpoint for GetResourceSubtitle {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/resource/subtitle";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.extend_map(&self.params);
        Ok(form.into_form())
    }
}

/// Searches subtitle lines within a personal video (`/search/subtitle/list`).
///
/// Ref: `core.asar:renderer.js (mod 229601 r3G / h$), core.asar:8642.js`.
///
/// # Responses
///
/// - `0`: Success - returns matching subtitle lines in `data.res_list`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct SearchSubtitleList {
    /// Target video file ID (`fsid`).
    pub fsid: u64,
    /// Video content MD5 digest (`md5`).
    pub md5: String,
    /// Keyword query string (`query`).
    pub query: String,
    /// Caller source identifier (`from`; `"5"` in `core.asar:8642.js`).
    pub from: Option<String>,
}

/// Inner payload of [`SubtitleSearchListResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SubtitleSearchListData {
    /// Matching subtitle result entries (`res_list`).
    #[serde(default)]
    pub res_list: Vec<serde_json::Value>,
    /// Additional subtitle search payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response from [`SearchSubtitleList`] (`/search/subtitle/list`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SubtitleSearchListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Subtitle search result payload.
    #[serde(default)]
    pub data: Option<SubtitleSearchListData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for SearchSubtitleList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/search/subtitle/list";
    type Response = SubtitleSearchListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("fsid", self.fsid)
            .push("md5", &self.md5)
            .push("query", &self.query)
            .push_opt("from", self.from.as_deref());
        Ok(query.into_vec())
    }
}

/// Checks subtitle indexing status for enterprise videos (`/search/status/subtitle`).
///
/// Uses `nodecodeURIComponent: true` in `core.asar` (`mod 22005` `XC`), so the body is sent as JSON.
///
/// Ref: `core.asar:renderer.js (mod 926982 YV), core.asar:1857.js/3393.js/5239.js (mod 22005 XC)`.
///
/// # Responses
///
/// - `0`: Success - returns per-file indexing statuses in `data.file_index_status`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct SubtitleIndexStatus {
    /// Query scene (`scene`; defaults to `"enterprise_video_subtitle"` in client wrapper).
    pub scene: String,
    /// Application ID (`appid`; defaults to `250528` in client wrapper).
    pub appid: u64,
    /// User type (`user_type`; defaults to `3` in client wrapper).
    pub user_type: u32,
    /// Enterprise organization ID (`uid`, set to `cid` by caller).
    pub uid: String,
    /// Video file IDs to check (`file_fsids`, sent in JSON body).
    pub file_fsids: Vec<u64>,
}

/// Per-file subtitle index entry inside [`SubtitleIndexStatusData`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SubtitleFileIndexStatus {
    /// Video file ID (`fsid`).
    #[serde(default)]
    pub fsid: Option<serde_json::Value>,
    /// Indexing status (`0` indicates no index).
    #[serde(default)]
    pub status: Option<i64>,
    /// Additional index entry fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Inner payload of [`SubtitleIndexStatusResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SubtitleIndexStatusData {
    /// Index statuses for each queried video file (`file_index_status`).
    #[serde(default)]
    pub file_index_status: Vec<SubtitleFileIndexStatus>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response from [`SubtitleIndexStatus`] (`/search/status/subtitle`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SubtitleIndexStatusResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Subtitle index status payload.
    #[serde(default)]
    pub data: Option<SubtitleIndexStatusData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for SubtitleIndexStatus {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/search/status/subtitle";
    type Response = SubtitleIndexStatusResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("scene", &self.scene)
            .push("appid", self.appid)
            .push("user_type", self.user_type)
            .push("uid", &self.uid);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "file_fsids": self.file_fsids,
        })))
    }
}

// === Video Intro/Outro Skip Counter (`/api/videobe/skip/*`) ===

/// Inner payload of [`VideoBeSkipResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoBeSkipData {
    /// Skip count / counter value for the directory (`num`).
    #[serde(default)]
    pub num: i64,
    /// Additional skip payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response from [`VideoBeSkipAdd`] and [`VideoBeSkipGet`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoBeSkipResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Skip counter payload (`data`).
    #[serde(default)]
    pub data: Option<VideoBeSkipData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Increments the intro/outro skip counter for a video directory key (`/api/videobe/skip/add`).
///
/// Ref: `core.asar:renderer.js (mod 229601 go9 / zr), core.asar:9231.js`.
///
/// # Responses
///
/// - `0`: Success - returns updated counter in `data.num`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoBeSkipAdd {
    /// Directory key sent as `path` (lowercase MD5 hex of parent directory path in `core.asar:9231.js`).
    pub path: String,
}

impl Endpoint for VideoBeSkipAdd {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/videobe/skip/add";
    type Response = VideoBeSkipResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("path", &self.path);
        Ok(query.into_vec())
    }
}

/// Fetches the intro/outro skip counter for a video directory key (`/api/videobe/skip/get`).
///
/// Ref: `core.asar:renderer.js (mod 229601 Pbb / E9), core.asar:9231.js`.
///
/// # Responses
///
/// - `0`: Success - returns current counter in `data.num`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoBeSkipGet {
    /// Directory key sent as `path` (lowercase MD5 hex of parent directory path in `core.asar:9231.js`).
    pub path: String,
}

impl Endpoint for VideoBeSkipGet {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/videobe/skip/get";
    type Response = VideoBeSkipResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("path", &self.path);
        Ok(query.into_vec())
    }
}

// === Video Marks & AI Note (`/api/videomark/*`) ===

/// Single timestamped bookmark item returned by [`VideoMarkList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoMarkItem {
    /// Bookmark offset in seconds (`markseconds`).
    #[serde(default)]
    pub markseconds: Option<i64>,
    /// Bookmark description text (`desc`).
    #[serde(default)]
    pub desc: Option<String>,
    /// Optional uploaded thumbnail identifier (`thumb_id`).
    #[serde(default)]
    pub thumb_id: Option<serde_json::Value>,
    /// Additional bookmark fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response from [`VideoMarkList`] (`/api/videomark/list`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoMarkListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional user-facing message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Returned video bookmark items (`list`).
    #[serde(default)]
    pub list: Vec<VideoMarkItem>,
    /// Whether additional pages exist (`has_more`).
    #[serde(default)]
    pub has_more: Option<serde_json::Value>,
    /// Next pagination cursor (`cursor`).
    #[serde(default)]
    pub cursor: Option<serde_json::Value>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Lists timestamped bookmarks for a video file (`/api/videomark/list`).
///
/// Ref: `core.asar:renderer.js (mod 854780 PK / Bo3, mod 229369)`.
///
/// # Responses
///
/// - `0`: Success - returns bookmarks in `list` with `has_more` and `cursor`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoMarkList {
    /// Target video file ID (`fsid`).
    pub fsid: String,
    /// Pagination cursor (`cursor`; starts at `"1"` in `core.asar` `mod 229369`).
    pub cursor: String,
}

impl Endpoint for VideoMarkList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/videomark/list";
    type Response = VideoMarkListResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("fsid", &self.fsid).push("cursor", &self.cursor);
        Ok(form.into_form())
    }
}

/// Adds a timestamped bookmark to a video file (`/api/videomark/add`).
///
/// Ref: `core.asar:renderer.js (mod 854780 c6 / ecn, mod 229369, mod 448146)`.
///
/// # Responses
///
/// - `0`: Success.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoMarkAdd {
    /// Target video file ID (`fsid`).
    pub fsid: String,
    /// Bookmark timestamp in whole seconds as a string (`marktime`).
    pub marktime: String,
    /// Bookmark label/description (`desc`).
    pub desc: String,
    /// Optional thumbnail ID returned by [`VideoMarkImageTrans`] (`img_id`).
    pub img_id: Option<String>,
}

impl Endpoint for VideoMarkAdd {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/videomark/add";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("fsid", &self.fsid)
            .push("marktime", &self.marktime)
            .push("desc", &self.desc)
            .push_opt("img_id", self.img_id.as_deref());
        Ok(form.into_form())
    }
}

/// Modifies an existing timestamped bookmark description (`/api/videomark/modify`).
///
/// Ref: `core.asar:renderer.js (mod 854780 RZ / pbN, mod 229369, mod 448146)`.
///
/// # Responses
///
/// - `0`: Success.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoMarkModify {
    /// Target video file ID (`fsid`).
    pub fsid: String,
    /// Bookmark timestamp in whole seconds as a string (`marktime`).
    pub marktime: String,
    /// Updated bookmark label/description (`desc`).
    pub desc: String,
}

impl Endpoint for VideoMarkModify {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/videomark/modify";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("fsid", &self.fsid)
            .push("marktime", &self.marktime)
            .push("desc", &self.desc);
        Ok(form.into_form())
    }
}

/// Deletes a timestamped bookmark from a video file (`/api/videomark/del`).
///
/// Ref: `core.asar:renderer.js (mod 854780 m / apW, mod 229369)`.
///
/// # Responses
///
/// - `0`: Success.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoMarkDel {
    /// Target video file ID (`fsid`).
    pub fsid: String,
    /// Bookmark timestamp in whole seconds as a string (`marktime`).
    pub marktime: String,
}

impl Endpoint for VideoMarkDel {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/videomark/del";
    type Response = GenericPanResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("fsid", &self.fsid)
            .push("marktime", &self.marktime);
        Ok(form.into_form())
    }
}

/// Inner payload of [`VideoMarkImageTransResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoMarkImageTransData {
    /// Uploaded bookmark thumbnail identifier (`thumb_id`).
    #[serde(default)]
    pub thumb_id: Option<serde_json::Value>,
    /// Additional image upload payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response from [`VideoMarkImageTrans`] (`/api/videomark/imageTrans`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoMarkImageTransResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional user-facing message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Uploaded thumbnail descriptor (`data`).
    #[serde(default)]
    pub data: Option<VideoMarkImageTransData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Uploads a bookmark screenshot image and returns its `thumb_id` (`/api/videomark/imageTrans`).
///
/// Ref: `core.asar:renderer.js (mod 854780 yV / dNz), core.asar:8642.js`.
///
/// # Responses
///
/// - `0`: Success - returns `data.thumb_id`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoMarkImageTrans {
    /// Screenshot image data string (`image`, base64/data URL from `captureMarkScreenshot`).
    pub image: String,
}

impl Endpoint for VideoMarkImageTrans {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/videomark/imageTrans";
    type Response = VideoMarkImageTransResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("image", &self.image);
        Ok(form.into_form())
    }
}

/// Inner payload of [`VideoMarkDownloadResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoMarkDownloadData {
    /// Base64 or data-URI encoded bookmark thumbnail (`thumb`).
    #[serde(default)]
    pub thumb: Option<String>,
    /// Additional download payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response from [`VideoMarkDownload`] (`/api/videomark/download`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoMarkDownloadResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional user-facing message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Downloaded bookmark thumbnail data (`data`).
    #[serde(default)]
    pub data: Option<VideoMarkDownloadData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Downloads a bookmark thumbnail image by `thumb_id` (`/api/videomark/download`).
///
/// The client sends `type=fs&path=/{thumb_id}` as query parameters.
///
/// Ref: `core.asar:renderer.js (mod 854780 HF / VqS), core.asar:8642.js, core.asar:9231.js`.
///
/// # Responses
///
/// - `0`: Success - returns thumbnail image string in `data.thumb`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoMarkDownload {
    /// Thumbnail ID returned by [`VideoMarkImageTrans`] (formatted as `path=/{thumb_id}`).
    pub thumb_id: u64,
}

impl Endpoint for VideoMarkDownload {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/videomark/download";
    type Response = VideoMarkDownloadResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("type", "fs")
            .push("path", format!("/{}", self.thumb_id));
        Ok(query.into_vec())
    }
}

/// AI Note metadata inside [`VideoMarkNoteResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoMarkNoteInfo {
    /// Whether AI Note is enabled (`ai_switch`).
    #[serde(default)]
    pub ai_switch: Option<i64>,
    /// Video file ID (`fsid`).
    #[serde(default)]
    pub fsid: Option<u64>,
    /// Video content MD5 digest (`md5`).
    #[serde(default)]
    pub md5: Option<String>,
    /// Remote video path (`path`).
    #[serde(default)]
    pub path: Option<String>,
    /// File name (`server_filename`).
    #[serde(default)]
    pub server_filename: Option<String>,
    /// Whether the AI Note tab is enabled (`tab_switch`).
    #[serde(default)]
    pub tab_switch: Option<i64>,
    /// Note type identifier (`type`).
    #[serde(default, rename = "type")]
    pub note_type: Option<i64>,
    /// Additional AI Note metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response from [`VideoMarkNote`] (`/api/videomark/note`).
///
/// The desktop client treats both `errno == 0` and `errno == 3072` as carrying valid `Info`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoMarkNoteResponse {
    /// API status code (`0` or `3072` handled as valid by client).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// AI Note metadata object (`Info`).
    #[serde(default, rename = "Info")]
    pub info: Option<VideoMarkNoteInfo>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Queries AI Note status and metadata for a video file (`/api/videomark/note`).
///
/// Ref: `core.asar:renderer.js (xV$), video_player.asar:renderer.js (xV$)`.
///
/// # Responses
///
/// - `0` / `3072`: Success - returns AI Note info in `Info`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoMarkNote {
    /// Target video file ID (`vfsid`).
    pub vfsid: u64,
}

impl Endpoint for VideoMarkNote {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/api/videomark/note";
    type Response = VideoMarkNoteResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "query")
            .push("vfsid", self.vfsid)
            .push("need_tab", 1);
        Ok(query.into_vec())
    }
}

// === Video Recommendations ===

/// Inner payload of [`RecommendVideoListResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecommendVideoListData {
    /// Recommended video or collection entries (`list`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional recommendation payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response from [`RecommendVideoList`] (`/recommend/video/list`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecommendVideoListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Recommendation list payload (`data`).
    #[serde(default)]
    pub data: Option<RecommendVideoListData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Fetches related/recommended videos for the currently playing video (`/recommend/video/list`).
///
/// Ref: `core.asar:renderer.js (mod 229601 SlM / Hy), core.asar:8642.js`.
///
/// # Responses
///
/// - `0`: Success - returns recommended items in `data.list`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct RecommendVideoList {
    /// Current video file ID (`fsid`).
    pub fsid: u64,
    /// Share owner user ID (`share_uk`; set to current user's `uk` for personal playback).
    pub share_uk: u64,
    /// Optional playback source identifier (`play_source`; `2` in `core.asar:8642.js`).
    pub play_source: Option<u32>,
}

impl Endpoint for RecommendVideoList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/recommend/video/list";
    type Response = RecommendVideoListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("fsid", self.fsid)
            .push("share_uk", self.share_uk)
            .push_opt("play_source", self.play_source);
        Ok(query.into_vec())
    }
}

// === Additional VideoWall Endpoints (`/videowall/*`) ===

/// Inner payload of [`VideoWallResourceFileListResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallResourceFileListData {
    /// Scraped media metadata object (`resourceinfo`).
    #[serde(default)]
    pub resourceinfo: Option<serde_json::Value>,
    /// Associated episode/video file entries (`filelist`).
    #[serde(default)]
    pub filelist: Vec<serde_json::Value>,
    /// Whether additional pages exist (`has_more`).
    #[serde(default)]
    pub has_more: Option<serde_json::Value>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response from [`VideoWallResourceFileList`] (`/videowall/info/resourcefilelist`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallResourceFileListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Resource detail and file list payload (`data`).
    #[serde(default)]
    pub data: Option<VideoWallResourceFileListData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Fetches VideoWall resource metadata and its associated file list (`/videowall/info/resourcefilelist`).
///
/// When `ignorefile == Some(1)`, `video_player.asar` signs the request with MD5(`timestamp + videowall_scrape_sign_salt`).
///
/// Ref: `core.asar:renderer.js (mod 811713 Hz / _Qg), video_player.asar:renderer.js (mod 27183 te / _Qg)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.resourceinfo`, `data.filelist`, and `data.has_more`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallResourceFileList {
    /// Target VideoWall resource ID (`resourceid`).
    pub resourceid: String,
    /// Items per page (`limit`).
    pub limit: u32,
    /// 1-based page number (`page`).
    pub page: u32,
    /// Optional scene identifier (`fromscene`; `"wangpan"` in `core.asar`).
    pub fromscene: Option<String>,
    /// Optional ignore-file flag (`ignorefile`).
    pub ignorefile: Option<u32>,
    /// Optional MD5 signature (`sign`, used by `video_player.asar` when `ignorefile == 1`).
    pub sign: Option<String>,
    /// Optional Unix timestamp in seconds (`timestamp`, paired with `sign`).
    pub timestamp: Option<u64>,
}

impl Endpoint for VideoWallResourceFileList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/info/resourcefilelist";
    type Response = VideoWallResourceFileListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("resourceid", &self.resourceid)
            .push("limit", self.limit)
            .push("page", self.page)
            .push_opt("fromscene", self.fromscene.as_deref())
            .push_opt("ignorefile", self.ignorefile)
            .push_opt("sign", self.sign.as_deref())
            .push_opt("timestamp", self.timestamp);
        Ok(query.into_vec())
    }
}

/// Tag descriptor returned by [`VideoWallListAllKind`] and [`VideoWallListTag`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallTagItem {
    /// Numeric tag identifier (`tagid`).
    #[serde(default)]
    pub tagid: Option<i64>,
    /// Display name of the tag (`tagname`).
    #[serde(default)]
    pub tagname: Option<String>,
    /// Number of items associated with the tag (`count`).
    #[serde(default)]
    pub count: Option<i64>,
    /// Additional tag fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Inner payload of [`VideoWallTagListResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallTagListData {
    /// Tag descriptors (`taglist`).
    #[serde(default)]
    pub taglist: Vec<VideoWallTagItem>,
    /// Whether additional pages exist (`has_more`).
    #[serde(default)]
    pub has_more: Option<serde_json::Value>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response from [`VideoWallListAllKind`] and [`VideoWallListTag`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallTagListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Tag list payload (`data`).
    #[serde(default)]
    pub data: Option<VideoWallTagListData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Lists all VideoWall category/kind tags (`/videowall/list/allkind`).
///
/// Ref: `core.asar:renderer.js (mod 811713 im / $w9), core.asar:1441.js`.
///
/// # Responses
///
/// - `0`: Success - returns tag items in `data.taglist`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallListAllKind {
    /// Optional scene identifier (`fromscene`; `"wangpan"` in `core.asar`).
    pub fromscene: Option<String>,
}

impl Endpoint for VideoWallListAllKind {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/list/allkind";
    type Response = VideoWallTagListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push_opt("fromscene", self.fromscene.as_deref());
        Ok(query.into_vec())
    }
}

/// Lists VideoWall tags with pagination (`/videowall/list/tag`).
///
/// Ref: `video_player.asar:renderer.js (mod 27183 oM / g4O)`.
///
/// # Responses
///
/// - `0`: Success - returns tag items in `data.taglist` and `data.has_more`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallListTag {
    /// Items per page (`limit`).
    pub limit: u32,
    /// 1-based page number (`page`).
    pub page: u32,
}

impl Endpoint for VideoWallListTag {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/list/tag";
    type Response = VideoWallTagListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("limit", self.limit).push("page", self.page);
        Ok(query.into_vec())
    }
}

/// Inner payload of [`VideoWallFilePageResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallFilePageData {
    /// Returned video file items (`list`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Whether additional pages exist (`has_more`).
    #[serde(default)]
    pub has_more: Option<serde_json::Value>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response from [`VideoWallListImportFile`] and [`VideoWallListVideoFile`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallFilePageResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional user-facing message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Paginated file list payload (`data`).
    #[serde(default)]
    pub data: Option<VideoWallFilePageData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Lists imported files for VideoWall (`/videowall/list/importfile`).
///
/// Ref: `video_player.asar:renderer.js (mod 67750 eC / Rqu)`.
///
/// # Responses
///
/// - `0`: Success - returns items in `data.list` and `data.has_more`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallListImportFile {
    /// Items per page (`limit`).
    pub limit: u32,
    /// 1-based page number (`page`).
    pub page: u32,
}

impl Endpoint for VideoWallListImportFile {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/list/importfile";
    type Response = VideoWallFilePageResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("limit", self.limit).push("page", self.page);
        Ok(query.into_vec())
    }
}

/// Lists video files under a directory path for VideoWall import (`/videowall/list/videofile`).
///
/// Ref: `video_player.asar:renderer.js (mod 67750 W4 / Vbk)`.
///
/// # Responses
///
/// - `0`: Success - returns items in `data.list` and `data.has_more`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallListVideoFile {
    /// Items per page (`limit`).
    pub limit: u32,
    /// 1-based page number (`page`).
    pub page: u32,
    /// Remote directory path to browse (`path`).
    pub path: RemotePath,
}

impl Endpoint for VideoWallListVideoFile {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/list/videofile";
    type Response = VideoWallFilePageResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("limit", self.limit)
            .push("page", self.page)
            .push("path", &self.path);
        Ok(query.into_vec())
    }
}

/// Category summary entry inside [`VideoWallMainPageData`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallMainPageCategory {
    /// Media category identifier (`mtype`).
    #[serde(default)]
    pub mtype: Option<String>,
    /// Preview scraped items for the category (`scrapedlist`).
    #[serde(default)]
    pub scrapedlist: Vec<serde_json::Value>,
    /// Total count of items in the category (`count`).
    #[serde(default)]
    pub count: Option<i64>,
    /// Additional category fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Inner payload of [`VideoWallMainPageResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallMainPageData {
    /// Category preview sections (`list`).
    #[serde(default)]
    pub list: Vec<VideoWallMainPageCategory>,
    /// Total collected item count (`collection_count`).
    #[serde(default)]
    pub collection_count: Option<i64>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response from [`VideoWallListMainPage`] (`/videowall/list/mainpage`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallMainPageResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Main page overview payload (`data`).
    #[serde(default)]
    pub data: Option<VideoWallMainPageData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Fetches the VideoWall main page overview grouped by category (`/videowall/list/mainpage`).
///
/// Ref: `core.asar:renderer.js (mod 811713 TZ / e4m), video_player.asar:renderer.js (e4m)`.
///
/// # Responses
///
/// - `0`: Success - returns category previews in `data.list` and `data.collection_count`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallListMainPage {
    /// Optional scene identifier (`fromscene`; `"wangpan"` in `core.asar`).
    pub fromscene: Option<String>,
}

impl Endpoint for VideoWallListMainPage {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/list/mainpage";
    type Response = VideoWallMainPageResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push_opt("fromscene", self.fromscene.as_deref());
        Ok(query.into_vec())
    }
}

/// Inner payload of [`VideoWallResourceSearchResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallResourceSearchData {
    /// Total matched resource count (`total`).
    #[serde(default)]
    pub total: Option<i64>,
    /// Matched media resources (`resourcelist`).
    #[serde(default)]
    pub resourcelist: Vec<serde_json::Value>,
    /// Fallback matched media resources (`list`).
    #[serde(default)]
    pub list: Vec<serde_json::Value>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response from [`VideoWallResourceSearch`] (`/videowall/list/resourceSearch`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallResourceSearchResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Search result payload (`data`).
    #[serde(default)]
    pub data: Option<VideoWallResourceSearchData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Searches media catalog resources for manual VideoWall matching (`/videowall/list/resourceSearch`).
///
/// Sends form-encoded parameters (`application/x-www-form-urlencoded`). When unauthenticated
/// (no `uk`), clients include MD5(`timestamp + videowall_scrape_sign_salt`) as `sign` and `timestamp`.
///
/// Ref: `core.asar:1441.js (w6U), video_player.asar:mediaHome.js (w6U)`.
///
/// # Responses
///
/// - `0`: Success - returns matches in `data.resourcelist` (or `data.list`).
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallResourceSearch {
    /// Optional scene identifier (`fromscene`; `"wangpan"` in `core.asar:1441.js`).
    pub fromscene: Option<String>,
    /// Search keyword (`key`).
    pub key: String,
    /// Items per page (`limit`).
    pub limit: u32,
    /// 1-based page number (`page`).
    pub page: u32,
    /// Optional MD5 signature (`sign`, included when no user `uk` is present).
    pub sign: Option<String>,
    /// Optional Unix timestamp in seconds (`timestamp`, paired with `sign`).
    pub timestamp: Option<u64>,
}

impl Endpoint for VideoWallResourceSearch {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/list/resourceSearch";
    type Response = VideoWallResourceSearchResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push_opt("fromscene", self.fromscene.as_deref());
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("key", &self.key)
            .push("limit", self.limit)
            .push("page", self.page)
            .push_opt("sign", self.sign.as_deref())
            .push_opt("timestamp", self.timestamp);
        Ok(form.into_form())
    }
}

/// Inner payload of [`VideoWallScrapedListResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallScrapedListData {
    /// Scraped media entries (`scrapedlist`).
    #[serde(default)]
    pub scrapedlist: Vec<serde_json::Value>,
    /// Whether additional pages exist (`has_more`).
    #[serde(default)]
    pub has_more: Option<serde_json::Value>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response from [`VideoWallListScraped`] and [`VideoWallListSearch`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallScrapedListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Scraped list payload (`data`).
    #[serde(default)]
    pub data: Option<VideoWallScrapedListData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Lists scraped VideoWall items with sorting and category filtering (`/videowall/list/scraped`).
///
/// Ref: `core.asar:renderer.js (mod 811713 Tp / wLQ), video_player.asar:renderer.js (wLQ)`.
///
/// # Responses
///
/// - `0`: Success - returns items in `data.scrapedlist` and `data.has_more`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallListScraped {
    /// 1-based page number (`page`).
    pub page: u32,
    /// Items per page (`limit`).
    pub limit: u32,
    /// Source type string (`sourcetype`; defaults to `"1"` in client).
    pub sourcetype: String,
    /// Sort field (`order`; defaults to `"time"` in client).
    pub order: String,
    /// Sort direction flag (`desc`; defaults to `"1"` in client).
    pub desc: String,
    /// Optional scene identifier (`fromscene`; `"wangpan"` in `core.asar`).
    pub fromscene: Option<String>,
    /// Optional media type filter (`mtype`).
    pub mtype: Option<String>,
}

impl Endpoint for VideoWallListScraped {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/list/scraped";
    type Response = VideoWallScrapedListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("page", self.page)
            .push("limit", self.limit)
            .push("sourcetype", &self.sourcetype)
            .push("order", &self.order)
            .push("desc", &self.desc)
            .push_opt("fromscene", self.fromscene.as_deref())
            .push_opt("mtype", self.mtype.as_deref());
        Ok(query.into_vec())
    }
}

/// Searches and filters scraped VideoWall items (`/videowall/list/search`).
///
/// Sends `searchfield` (JSON-encoded string) and `orderby` in an `application/x-www-form-urlencoded` body.
///
/// Ref: `core.asar:renderer.js (mod 811713 m8 / d0h), video_player.asar:renderer.js (mod 27183 m8 / d0h)`.
///
/// # Responses
///
/// - `0`: Success - returns items in `data.scrapedlist` and `data.has_more`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallListSearch {
    /// Items per page (`limit`).
    pub limit: u32,
    /// 1-based page number (`page`).
    pub page: u32,
    /// Optional scene identifier (`fromscene`; `"wangpan"` in `core.asar`).
    pub fromscene: Option<String>,
    /// Optional search keyword (`key`).
    pub key: Option<String>,
    /// Optional filter map serialized as a JSON string (`searchfield`, sent in form body).
    pub searchfield: Option<serde_json::Value>,
    /// Optional sort key (`orderby`, sent in form body).
    pub orderby: Option<String>,
}

impl Endpoint for VideoWallListSearch {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/list/search";
    type Response = VideoWallScrapedListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("limit", self.limit)
            .push("page", self.page)
            .push_opt("fromscene", self.fromscene.as_deref())
            .push_opt("key", self.key.as_deref());
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        if let Some(sf) = &self.searchfield {
            form.push_json("searchfield", sf)?;
        }
        form.push_opt("orderby", self.orderby.as_deref());
        let pairs = form.into_vec();
        if pairs.is_empty() {
            Ok(RequestBody::None)
        } else {
            Ok(RequestBody::Form(pairs))
        }
    }
}

/// Inner payload of [`VideoWallTagFileResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallTagFileData {
    /// Files belonging to the tag (`filelist`).
    #[serde(default)]
    pub filelist: Vec<serde_json::Value>,
    /// Whether additional pages exist (`has_more`).
    #[serde(default)]
    pub has_more: Option<serde_json::Value>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response from [`VideoWallListTagFile`] (`/videowall/list/tagfile`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallTagFileResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Tag file list payload (`data`).
    #[serde(default)]
    pub data: Option<VideoWallTagFileData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Lists video files belonging to a specific VideoWall tag (`/videowall/list/tagfile`).
///
/// Ref: `core.asar:renderer.js (mod 811713 d$ / aAy), video_player.asar:renderer.js (mod 27183 oH / aAy)`.
///
/// # Responses
///
/// - `0`: Success - returns items in `data.filelist` and `data.has_more`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallListTagFile {
    /// Target tag ID (`tagid`, sent in form body).
    pub tagid: i64,
    /// Items per page (`limit`).
    pub limit: u32,
    /// 1-based page number (`page`).
    pub page: u32,
    /// Optional scene identifier (`fromscene`; `"wangpan"` in `core.asar`).
    pub fromscene: Option<String>,
}

impl Endpoint for VideoWallListTagFile {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/list/tagfile";
    type Response = VideoWallTagFileResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("limit", self.limit)
            .push("page", self.page)
            .push_opt("fromscene", self.fromscene.as_deref());
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("tagid", self.tagid);
        Ok(form.into_form())
    }
}

/// Inner payload of [`VideoWallUnscrapedTaskResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallUnscrapedTaskData {
    /// Asynchronous unscrape task identifier (`task_id`).
    #[serde(default)]
    pub task_id: Option<serde_json::Value>,
    /// Task status (`0` = all success, `1` = in progress, `2` = cancelling, `4` = cancel done).
    #[serde(default)]
    pub status: Option<i64>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response from [`VideoWallManageAsyncUnscraped`] and [`VideoWallManageQueryUnscraped`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallUnscrapedTaskResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional user-facing message (`show_msg`).
    #[serde(default)]
    pub show_msg: Option<String>,
    /// Async unscrape task payload (`data`).
    #[serde(default)]
    pub data: Option<VideoWallUnscrapedTaskData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Starts or cancels an asynchronous VideoWall unscrape task (`/videowall/manage/asyncunscraped`).
///
/// Use `task_type = "1"` with `fidlist` and `resourcelist` to submit an unscrape task,
/// or `task_type = "3"` with `task_id` to cancel an in-flight task.
///
/// Ref: `video_player.asar:renderer.js (mod 67750 zs / t8 / Ij2)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.task_id` (submit) or `data.status` (cancel).
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallManageAsyncUnscraped {
    /// Operation type (`type`; `"1"` submit, `"3"` cancel).
    pub task_type: String,
    /// Task ID to cancel (`task_id`, used when `task_type == "3"`).
    pub task_id: Option<String>,
    /// File IDs to unscrape (`fidlist`, JSON-serialized in form body).
    pub fidlist: Option<Vec<u64>>,
    /// Resource IDs to unscrape (`resourcelist`, JSON-serialized in form body).
    pub resourcelist: Option<Vec<String>>,
}

impl Endpoint for VideoWallManageAsyncUnscraped {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/manage/asyncunscraped";
    type Response = VideoWallUnscrapedTaskResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("type", &self.task_type)
            .push_opt("task_id", self.task_id.as_deref());
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        if self.fidlist.is_none() && self.resourcelist.is_none() {
            return Ok(RequestBody::None);
        }
        let mut form = Params::new();
        if let Some(fids) = &self.fidlist {
            form.push_json("fidlist", fids)?;
        }
        if let Some(resources) = &self.resourcelist {
            form.push_json("resourcelist", resources)?;
        }
        Ok(form.into_form())
    }
}

/// Polls the status of an asynchronous VideoWall unscrape task (`/videowall/manage/queryunscraped`).
///
/// Ref: `video_player.asar:renderer.js (mod 67750 cK / iTW)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.status`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallManageQueryUnscraped {
    /// Async unscrape task ID (`task_id`).
    pub task_id: String,
}

impl Endpoint for VideoWallManageQueryUnscraped {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/manage/queryunscraped";
    type Response = VideoWallUnscrapedTaskResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("task_id", &self.task_id);
        Ok(query.into_vec())
    }
}

/// Inner payload of [`VideoWallCheckAuthResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallCheckAuthData {
    /// Authorization flag (`1` = authorized).
    #[serde(default)]
    pub authorized: Option<i64>,
    /// Additional payload fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response from [`VideoWallManageCheckAuth`] (`/videowall/manage/checkauth`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoWallCheckAuthResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Authorization payload (`data`).
    #[serde(default)]
    pub data: Option<VideoWallCheckAuthData>,
    /// Additional response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Checks whether the user has authorized VideoWall scraping (`/videowall/manage/checkauth`).
///
/// Ref: `core.asar:renderer.js (mod 811713 Ml / jkg)`.
///
/// # Responses
///
/// - `0`: Success - returns `data.authorized`.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallManageCheckAuth {
    /// Optional scene identifier (`fromscene`; `"wangpan"` in `core.asar`).
    pub fromscene: Option<String>,
}

impl Endpoint for VideoWallManageCheckAuth {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/manage/checkauth";
    type Response = VideoWallCheckAuthResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push_opt("fromscene", self.fromscene.as_deref());
        Ok(query.into_vec())
    }
}

/// Grants authorization for VideoWall scraping (`/videowall/manage/grantauth`).
///
/// Ref: `core.asar:renderer.js (mod 811713 Od / nx)`.
///
/// # Responses
///
/// - `0`: Success.
/// - `!= 0`: Error envelope returned by the server.
#[derive(Debug, Clone)]
pub struct VideoWallManageGrantAuth {
    /// Optional scene identifier (`fromscene`; `"wangpan"` in `core.asar`).
    pub fromscene: Option<String>,
}

impl Endpoint for VideoWallManageGrantAuth {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/videowall/manage/grantauth";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push_opt("fromscene", self.fromscene.as_deref());
        Ok(query.into_vec())
    }
}
