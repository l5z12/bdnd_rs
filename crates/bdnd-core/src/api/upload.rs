//! Upload pipeline endpoints (`rapidupload` → `precreate` → `locateupload` → `superfile2` →
//! `create?a=commit`, with `getpartlist` → `partcommit` strictly for resume recovery).
//!
//! Use [`crate::crypto::compute_upload_chunk_size`] and [`crate::crypto::compute_slice_md5`] to
//! prepare chunk hashes for uploads.
//!
//! # Workflow: File Upload Pipeline (Rapid -> Chunked)
//!
//! Deduplicated `rapidupload` attempt followed by chunked `precreate` → `locateupload` → `superfile2` → `commit`.
//!
//! 1. **Compute Hashes & Block Size**: Compute `upload_chunk_size(file_size)`, `content-md5`, `256 KiB` `slice-md5`, and per-chunk MD5 `block_list`. Produces: `block_list`, `slice-md5`.
//! 2. **Attempt Rapid Upload** ([`RapidUpload`]): If `errno == 0`, file is instantly deduplicated and upload is done. Produces: `fs_id`.
//! 3. **Initialize Session (Precreate)** ([`Precreate`]): Obtain `uploadid` and list of missing chunk indices. Produces: `uploadid`.
//! 4. **Resolve Edge Upload Servers** ([`LocateUpload`]): Fetch nearest PCS upload server origin. Produces: `server_origin`.
//! 5. **Upload Chunks** ([`Superfile2Upload`]): POST each chunk with `partseq` + `partoffset` to `superfile2` (HTTP `200` returns the committed chunk `md5`; do not call `partcommit` after a normal `superfile2` upload). Produces: `part_md5`.
//! 6. **Finalize File** ([`CreateCommit`]): POST `/api/create?a=commit` with `uploadid` and full `block_list`. Produces: `fs_id`.
//!
//! When resuming an interrupted `x-enable-resume=1` upload session, [`GetPartList`] can inspect
//! staged uncommitted chunks on the server; only full staged chunks (`part_size == chunk_size`
//! and `part_md5 == expected_md5`) are promoted via [`PartCommit`] using the server-returned
//! `part_crc32`. [`PartCommit`] failures are non-fatal; fall back to re-uploading the chunk via
//! [`Superfile2Upload`].

use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::TransportProfile;
use crate::types::{
    AppId, HexMd5Lower, RemotePath, UploadRtype, deserialize_i64_or_string,
    deserialize_opt_i64_or_string, deserialize_opt_u64_or_string, deserialize_string_or_null,
    deserialize_u8_or_string_or_null, deserialize_u32_vec_or_null,
    deserialize_u64_or_string_or_null, deserialize_vec_or_null,
};
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Attempts instant server-side deduplication using full file MD5 and first-256 KiB `slice-md5`.
///
/// If `errno == 0`, the file is instantly created with zero chunk uploads. Otherwise fall back
/// to [`Precreate`]. Enterprise uploads use `/mid_enterprise_v2/api/rapidupload`.
///
/// Ref: `bnusdk.dll @ 0x180223ce0, 0x18028f250`.
///
/// # Responses
///
/// - `0`: Deduplication hit - file created immediately.
/// - `404`: File not found on server; proceed with chunked upload.
///
/// # Example
/// ```ignore
/// let r = client.execute(&upload::RapidUpload {
///     path,
///     content_length,
///     content_md5,
///     slice_md5,
///     rtype: UploadRtype::Rename,
///     local_ctime: None,
///     local_mtime: None,
/// }).await?;
/// ```
///
/// # See also
/// - [`Precreate`]
/// - [`crate::crypto::compute_upload_chunk_size`]
#[derive(Debug, Clone)]
pub struct RapidUpload {
    /// Target remote path.
    pub path: RemotePath,
    /// Optional target directory/path alias sent when specified (`target_path`).
    pub target_path: Option<RemotePath>,
    /// Exact file size in bytes.
    pub content_length: u64,
    /// MD5 of complete file.
    pub content_md5: HexMd5Lower,
    /// MD5 of first `min(size, 256 KiB)` bytes (`compute_slice_md5`).
    pub slice_md5: HexMd5Lower,
    /// Duplicate policy: `0`=fail, `1`=rename, `2`=rename-on-diff, `3`=overwrite.
    pub rtype: UploadRtype,
    /// Optional ordered chunk MD5 array serialized as JSON (`block_list`).
    pub block_list: Option<Vec<HexMd5Lower>>,
    /// Optional proof-of-possession checkout Unix timestamp (`data_time`).
    pub data_time: Option<u64>,
    /// Optional proof-of-possession byte offset (`data_offset`, from `compute_rapid_checkout_offset`).
    pub data_offset: Option<u64>,
    /// Optional proof-of-possession slice length in bytes (`data_length`, up to `4096`).
    pub data_length: Option<usize>,
    /// Optional Base64-encoded proof-of-possession file slice (`data_content`).
    pub data_content: Option<String>,
    /// Optional local creation Unix timestamp.
    pub local_ctime: Option<u64>,
    /// Optional local modification Unix timestamp.
    pub local_mtime: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RapidUploadResponse {
    /// API status code (`0` = instant rapid-upload hit; `404` = miss, proceed to [`Precreate`]).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Created file metadata (`fs_id`, `path`, `size`, `md5`) when `errno == 0`.
    #[serde(default)]
    pub info: Option<serde_json::Value>,
}

impl Endpoint for RapidUpload {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPan;
    const PATH: &'static str = "/api/rapidupload";
    type Response = RapidUploadResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push_opt("target_path", self.target_path.as_ref())
            .push("content-length", self.content_length)
            .push("autoinit", 1)
            .push("method", "post")
            .push("rtype", self.rtype)
            .push("content-md5", &self.content_md5)
            .push("slice-md5", &self.slice_md5)
            .push_opt("data_time", self.data_time)
            .push_opt("data_offset", self.data_offset)
            .push_opt("data_length", self.data_length)
            .push_opt("data_content", self.data_content.as_deref())
            .push_opt("local_ctime", self.local_ctime)
            .push_opt("local_mtime", self.local_mtime);
        if let Some(ref bl) = self.block_list {
            form.push_json("block_list", bl)?;
        }
        Ok(form.into_form())
    }
}

/// Initializes a chunked upload session and returns `uploadid` + missing block indices.
///
/// Enterprise uploads use `/mid_enterprise_v2/api/precreate`; OSTP shared-space uploads use
/// `/api/ostp/file/upload/precreate` with `app_id=118511220`.
///
/// Ref: `bnusdk.dll @ 0x180221570`.
///
/// # Responses
///
/// - `0`: Session created - check `return_type` (`1`=chunked upload, `2`=rapid upload hit).
///
/// # Example
/// ```ignore
/// let pre = client.execute(&upload::Precreate {
///     path,
///     size,
///     isdir: false,
///     rtype: UploadRtype::Rename,
///     block_list,
///     content_md5: None,
///     slice_md5: None,
///     local_ctime: None,
///     local_mtime: None,
/// }).await?;
/// ```
///
/// # See also
/// - [`LocateUpload`]
/// - [`Superfile2Upload`]
#[derive(Debug, Clone)]
pub struct Precreate {
    /// Target remote file path.
    pub path: RemotePath,
    /// Optional destination path alias (`target_path`).
    pub target_path: Option<RemotePath>,
    /// File size in bytes.
    pub size: u64,
    /// `0`=file, `1`=directory.
    pub isdir: bool,
    /// Duplicate resolution policy (`UploadRtype`).
    pub rtype: UploadRtype,
    /// JSON array of lowercase hex MD5 per chunk (sized via `upload_chunk_size`).
    pub block_list: Vec<HexMd5Lower>,
    /// Optional full file MD5 for rapid-upload shortcut.
    pub content_md5: Option<HexMd5Lower>,
    /// Optional first-256 KiB slice MD5.
    pub slice_md5: Option<HexMd5Lower>,
    /// Optional local file creation Unix timestamp in seconds.
    pub local_ctime: Option<u64>,
    /// Optional local file modification Unix timestamp in seconds.
    pub local_mtime: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PrecreateResponse {
    /// API status code (`0` = upload session allocated).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Per-file multipart upload session identifier.
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub uploadid: String,
    /// `1` = chunked upload required, `2` = rapid upload succeeded directly.
    #[serde(default, deserialize_with = "deserialize_u8_or_string_or_null")]
    pub return_type: u8,
    /// Zero-based indices of chunks the server still needs uploaded.
    #[serde(default, deserialize_with = "deserialize_u32_vec_or_null")]
    pub block_list: Vec<u32>,
    /// Created file metadata returned directly when `return_type == 2`.
    #[serde(default)]
    pub info: Option<serde_json::Value>,
}

impl Endpoint for Precreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPan;
    const PATH: &'static str = "/api/precreate";
    type Response = PrecreateResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push_opt("target_path", self.target_path.as_ref())
            .push("size", self.size)
            .push_bool("isdir", self.isdir)
            .push("autoinit", 1)
            .push("method", "post")
            .push("rtype", self.rtype)
            .push_json("block_list", &self.block_list)?
            .push_opt("content-md5", self.content_md5.as_ref())
            .push_opt("slice-md5", self.slice_md5.as_ref())
            .push_opt("local_ctime", self.local_ctime)
            .push_opt("local_mtime", self.local_mtime);
        Ok(form.into_form())
    }
}

/// Resolves edge PCS upload servers for `superfile2` chunk uploads.
///
/// Defaults to `esl=1`, `ehps=0`, `upload_version=2.0`, and `x-enable-resume=1`; workspace uploads
/// also pass `product_type=workspace`.
///
/// Ref: `bnusdk.dll @ 0x18028ce30, 0x180198d10`.
///
/// # Responses
///
/// - `0`: HTTP `200` / `errno: 0`: returns `host` and ranked `servers[]` origins.
/// - `31023/31024`: Invalid `uploadid` or parameter error.
///
/// # Example
/// ```ignore
/// let loc = client.execute(&upload::LocateUpload {
///     app_id: AppId::Personal,
///     path,
///     uploadid: pre.uploadid,
///     ehps: 0,
/// }).await?;
/// ```
///
/// # See also
/// - [`Superfile2Upload`]
#[derive(Debug, Clone)]
pub struct LocateUpload {
    /// Personal/Enterprise/OSTP `app_id`.
    pub app_id: AppId,
    /// Target remote path.
    pub path: RemotePath,
    /// Session ID from [`Precreate`].
    pub uploadid: String,
    /// HTTPS flag (`0` default).
    pub ehps: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocateUploadServer {
    /// PCS edge server origin URL (e.g. `https://c3.pcs.baidu.com`).
    pub server: String,
    /// Optional HTTP `Host` header override paired with IP-based `server` origins.
    #[serde(default)]
    pub host: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LocateUploadResponse {
    /// Optional PCS error code (`0` or absent on success).
    #[serde(
        default,
        alias = "errno",
        deserialize_with = "deserialize_opt_i64_or_string"
    )]
    pub error_code: Option<i64>,
    /// Primary recommended PCS upload hostname.
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub host: String,
    /// Caller's public IP address observed by the PCS edge server.
    #[serde(default)]
    pub client_ip: Option<String>,
    /// Unix timestamp when this server list expires.
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub expire: Option<u64>,
    /// Server-assigned upload rate hint in bytes/sec.
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub sl: Option<u64>,
    /// Ranked list of candidate PCS upload edge servers (`servers[]`).
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub servers: Vec<LocateUploadServer>,
}

impl Endpoint for LocateUpload {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPcs;
    const PATH: &'static str = "/rest/2.0/pcs/file";
    type Response = LocateUploadResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "locateupload")
            .push("esl", 1)
            .push("ehps", self.ehps)
            .push("upload_version", "2.0")
            .push("app_id", self.app_id)
            .push("uploadid", &self.uploadid)
            .push("path", &self.path)
            .push("x-enable-resume", 1);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::RawBytes {
            content_type: "application/x-www-form-urlencoded",
            bytes: b" ".to_vec(),
        })
    }
}

/// Uploads a single chunk to PCS `superfile2` (`method=upload`).
///
/// Accepts either `multipart/form-data` (`name="filename"`, `filename="name"`, part
/// `Content-Type: application/octet-stream`) or a raw `application/octet-stream` body. Enterprise
/// uploads append `product_type=enterprise`; resumable uploads pass `x-enable-resume=1`. When
/// `superfile2` succeeds with HTTP `200`, PCS has already committed the chunk; record the returned
/// `md5` into the final `block_list` passed to [`CreateCommit`], and do not call [`PartCommit`]
/// after a normal upload. [`PartCommit`] is only for promoting full staged chunks reported by
/// [`GetPartList`] during resume recovery.
///
/// Ref: `bnusdk.dll @ 0x18028f970, 0x1800852e0`.
///
/// # Responses
///
/// - `200`: Chunk stored - returns server-verified `md5` and `request_id`.
/// - `31299/31363`: Invalid `uploadid` or chunk offset mismatch.
///
/// # Example
/// ```ignore
/// let part = client.execute(&upload::Superfile2Upload {
///     server_origin: None,
///     app_id: AppId::Personal,
///     path,
///     uploadid,
///     partseq: 0,
///     partoffset: 0,
///     chunk_bytes,
/// }).await?;
/// ```
///
/// # See also
/// - [`CreateCommit`]
/// - [`GetPartList`]
/// - [`PartCommit`]
#[derive(Debug, Clone)]
pub struct Superfile2Upload {
    /// Edge server origin from [`LocateUpload`] (e.g. `"https://c3.pcs.baidu.com"`), or `None`
    /// for `d.pcs.baidu.com`.
    pub server_origin: Option<String>,
    /// Optional HTTP `Host` header override supplied by [`LocateUploadServer::host`].
    pub host_header: Option<String>,
    /// Personal/Enterprise/OSTP `app_id`.
    pub app_id: AppId,
    /// Target remote path.
    pub path: RemotePath,
    /// Session ID from [`Precreate`].
    pub uploadid: String,
    /// 0-based chunk index.
    pub partseq: u32,
    /// Byte offset of this chunk within the source file (`partseq * block_size`).
    pub partoffset: u64,
    /// Raw file chunk bytes uploaded as `multipart/form-data` (`name="filename"; filename="name"`).
    pub chunk_bytes: Vec<u8>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Superfile2UploadResponse {
    /// Server-verified 32-char lowercase hex MD5 of the uploaded chunk (collect into `block_list` for [`CreateCommit`]).
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub md5: String,
    /// Optional PCS error code on chunk upload failure.
    #[serde(
        default,
        alias = "errno",
        deserialize_with = "deserialize_opt_i64_or_string"
    )]
    pub error_code: Option<i64>,
    /// Optional PCS error message on chunk upload failure.
    #[serde(default, alias = "errmsg")]
    pub error_msg: Option<String>,
    /// Server-assigned trace/request identifier.
    #[serde(default)]
    pub request_id: Option<serde_json::Value>,
}

impl Endpoint for Superfile2Upload {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPcs;
    const PATH: &'static str = "/rest/2.0/pcs/superfile2";
    type Response = Superfile2UploadResponse;

    fn host_override(&self) -> Option<&str> {
        self.server_origin.as_deref()
    }

    fn extra_headers(&self) -> Vec<(String, String)> {
        match &self.host_header {
            Some(h) if !h.is_empty() => vec![("Host".to_owned(), h.clone())],
            _ => Vec::new(),
        }
    }

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "upload")
            .push("path", &self.path)
            .push("uploadid", &self.uploadid)
            .push("partseq", self.partseq)
            .push("partoffset", self.partoffset)
            .push("x-enable-resume", 1)
            .push("app_id", self.app_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::MultipartFile {
            field_name: "filename",
            file_name: "name",
            content_type: "application/octet-stream",
            bytes: self.chunk_bytes.clone(),
        })
    }
}

/// Single staged chunk entry submitted inside `part_info` for [`PartCommit`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartCommitEntry {
    /// 0-based chunk index (`part_id`).
    pub part_id: u32,
    /// Exact chunk byte length (`part_size`).
    pub part_size: u64,
    /// 32-char lowercase hex MD5 reported by [`GetPartList`] (`part_md5`).
    pub part_md5: HexMd5Lower,
    /// 64-bit `part_crc32` integer passed through verbatim from [`GetPartList`].
    pub part_crc32: u64,
}

#[derive(Serialize)]
struct PartInfoEnvelope<'a> {
    part_info: &'a [PartCommitEntry],
}

/// Promotes one or more complete staged resume chunks (reported by [`GetPartList`]) into the
/// upload session without re-uploading them via [`Superfile2Upload`].
///
/// Do **not** call this endpoint after a normal HTTP `200` [`Superfile2Upload`] - PCS already
/// commits chunks uploaded through `superfile2`. Use this strictly during resume recovery when
/// [`GetPartList`] returns an uncommitted entry whose `part_size` equals the full expected chunk
/// length and whose `part_md5` matches the local chunk MD5, forwarding the server-supplied
/// `part_crc32`. Errors (including `31359`) are non-fatal: fall back to re-uploading the chunk
/// via [`Superfile2Upload`].
///
/// Serializes `part_info={"part_info":[{"part_id":...,"part_size":...,"part_md5":"...","part_crc32":...}]}`.
/// Enterprise uploads use `/mid_enterprise_v2/api/partcommit`.
///
/// Ref: `bnusdk.dll @ 0x18028d430, 0x18021fd20, 0x1802284d0, 0x1802264a0`.
///
/// # Responses
/// - `0`: Success - check `data.part_list[]` for promoted part IDs.
/// - `!= 0`: Non-fatal (e.g. `31359`, checksum mismatch, or expired staged buffer); re-upload via [`Superfile2Upload`].
///
/// # Example
/// ```ignore
/// client.execute(&upload::PartCommit {
///     path,
///     uploadid,
///     part_info: vec![upload::PartCommitEntry {
///         part_id: 0,
///         part_size: 4_194_304,
///         part_md5,
///         part_crc32,
///     }],
/// }).await?;
/// ```
///
/// # See also
/// - [`GetPartList`]
/// - [`Superfile2Upload`]
/// - [`CreateCommit`]
#[derive(Debug, Clone)]
pub struct PartCommit {
    /// Target remote path (`path` query parameter).
    pub path: RemotePath,
    /// Upload session ID from [`Precreate`] (`uploadid` query parameter).
    pub uploadid: String,
    /// Batch of staged chunk descriptors (`part_id`, `part_size`, `part_md5`, `part_crc32`) serialized inside `{"part_info":[...]}`.
    pub part_info: Vec<PartCommitEntry>,
}

/// Committed part IDs returned inside [`PartCommitResponse::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PartCommitData {
    /// Zero-based indices of staged parts successfully finalized on the server (`part_list`).
    #[serde(default, deserialize_with = "deserialize_u32_vec_or_null")]
    pub part_list: Vec<u32>,
}

/// Response returned by [`PartCommit`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PartCommitResponse {
    /// API status code (`0` = success; non-zero is non-fatal - fall back to [`Superfile2Upload`]).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Promoted part list returned by the server (`data.part_list`).
    #[serde(default)]
    pub data: Option<PartCommitData>,
    /// Server-assigned trace/request identifier.
    #[serde(default)]
    pub request_id: Option<serde_json::Value>,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

impl Endpoint for PartCommit {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPan;
    const PATH: &'static str = "/api/batch/partcommit";
    type Response = PartCommitResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("uploadid", &self.uploadid)
            .push("path", &self.path)
            .push("x-enable-resume", 1);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push_json(
            "part_info",
            &PartInfoEnvelope {
                part_info: &self.part_info,
            },
        )?;
        Ok(form.into_form())
    }
}

/// Queries staged/uncommitted chunk descriptors (`part_id`, `part_md5`, `part_crc32`, `part_size`)
/// for resuming an interrupted `x-enable-resume=1` upload.
///
/// Enterprise uploads use `/mid_enterprise_v2/api/getpartlist`. Only entries where `part_size`
/// equals the full expected chunk length and `part_md5` matches the local chunk MD5 can be
/// promoted via [`PartCommit`] (passing the server-returned `part_crc32` verbatim); partial
/// entries must be re-uploaded via [`Superfile2Upload`].
///
/// Ref: `bnusdk.dll @ 0x18028d9a0, 0x180220940, 0x180227a10, 0x180229430`.
///
/// # Responses
/// - `0`: Success - returns committed `part_list[]` entries (`part_id`, `part_md5`, `part_crc32`, `part_size`).
/// - `!= 0`: Upload session not found or expired.
///
/// # Example
/// ```ignore
/// let parts = client.execute(&upload::GetPartList { path, uploadid, part_list: vec![0, 1] }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct GetPartList {
    /// Target remote path.
    pub path: RemotePath,
    /// Session ID from [`Precreate`].
    pub uploadid: String,
    /// 0-based chunk indices to check (`part_list=[0,1,...]`).
    pub part_list: Vec<u32>,
}

/// Response returned by [`GetPartList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GetPartListResponse {
    /// API status code (`0` = success).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Committed chunk descriptors (`part_id`, `part_size`, `part_md5`, `part_crc32`) for resume.
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    pub part_list: Vec<serde_json::Value>,
    /// Server-assigned trace/request identifier.
    #[serde(default)]
    pub request_id: Option<serde_json::Value>,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

impl Endpoint for GetPartList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPan;
    const PATH: &'static str = "/api/batch/getpartlist";
    type Response = GetPartListResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push_json("part_list", &self.part_list)?
            .push("uploadid", &self.uploadid)
            .push("method", "post");
        Ok(form.into_form())
    }
}

/// Finalizes all uploaded chunks into a permanent Netdisk file (or creates a folder when
/// `isdir=true`).
///
/// Omit `uploadid` when `isdir=true`. Enterprise uploads use
/// `/mid_enterprise_v2/api/create?a=commit`; OSTP shared-space uploads use
/// `/api/ostp/file/upload/create?a=commit` with `app_id=118511220`. Incremental/diff uploads may
/// also include `dst_size`, `diff_md5`, `dst_md5`, and `dst_block_list`.
///
/// Ref: `bnusdk.dll @ 0x18021df70, 0x18028bd30`.
///
/// # Responses
///
/// - `0`: Success - returns committed `fs_id`, `path`, `size`, and `md5`.
/// - `-7`: Invalid filename or illegal characters in `path`.
/// - `-8`: Target file/directory already exists (`rtype=0`).
/// - `10`: Target parent directory does not exist or quota exceeded.
/// - `31079`: Chunk MD5 `block_list` mismatch against uploaded parts.
///
/// # Example
/// ```ignore
/// let file = client.execute(&upload::CreateCommit {
///     path,
///     size,
///     isdir: false,
///     uploadid: Some(uploadid),
///     block_list,
///     rtype: UploadRtype::Rename,
///     local_ctime: None,
///     local_mtime: None,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct CreateCommit {
    /// Target remote path.
    pub path: RemotePath,
    /// Optional destination path alias (`target_path`).
    pub target_path: Option<RemotePath>,
    /// Total file size in bytes.
    pub size: u64,
    /// `0`=file, `1`=create directory.
    pub isdir: bool,
    /// Upload session ID from [`Precreate`] (omit when creating a directory).
    pub uploadid: Option<String>,
    /// Ordered chunk MD5 list serialized as JSON array.
    pub block_list: Vec<HexMd5Lower>,
    /// Duplicate filename policy (`UploadRtype`).
    pub rtype: UploadRtype,
    /// Optional local file creation Unix timestamp in seconds.
    pub local_ctime: Option<u64>,
    /// Optional local file modification Unix timestamp in seconds.
    pub local_mtime: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreateCommitResponse {
    /// API status code (`0` = file or directory committed).
    #[serde(default, deserialize_with = "deserialize_i64_or_string")]
    pub errno: i64,
    /// Newly assigned 64-bit unique file or directory ID (`fs_id`).
    #[serde(default, deserialize_with = "deserialize_u64_or_string_or_null")]
    pub fs_id: u64,
    /// Committed remote POSIX path (may differ from requested path if renamed by `rtype`).
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub path: String,
    /// Final committed file size in bytes (`0` for directories).
    #[serde(default, deserialize_with = "deserialize_u64_or_string_or_null")]
    pub size: u64,
    /// Final file MD5 digest (`None` for directories).
    #[serde(default)]
    pub md5: Option<String>,
    /// Server creation Unix timestamp in seconds.
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub ctime: Option<u64>,
    /// Server modification Unix timestamp in seconds.
    #[serde(default, deserialize_with = "deserialize_opt_u64_or_string")]
    pub mtime: Option<u64>,
}

impl Endpoint for CreateCommit {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPan;
    const PATH: &'static str = "/api/create";
    type Response = CreateCommitResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("a", "commit");
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("path", &self.path)
            .push_opt("target_path", self.target_path.as_ref())
            .push("size", self.size)
            .push_bool("isdir", self.isdir)
            .push("method", "post")
            .push("rtype", self.rtype)
            .push_json("block_list", &self.block_list)?
            .push_opt("uploadid", self.uploadid.as_deref())
            .push_opt("local_ctime", self.local_ctime)
            .push_opt("local_mtime", self.local_mtime);
        Ok(form.into_form())
    }
}

/// Response for batch precreate / file-list / commit operations.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BatchUploadResponse {
    /// API status code (`0` = success).
    #[serde(
        default,
        alias = "error_code",
        deserialize_with = "deserialize_i64_or_string"
    )]
    pub errno: i64,
    /// Per-file batch result entries (`file_res`, containing `hit` and `info`; keyed by task ID object map or array).
    #[serde(default)]
    pub file_res: serde_json::Value,
    /// Batch upload session ID (`uploadid`).
    #[serde(default)]
    pub uploadid: Option<String>,
    /// Additional batch upload metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Batch precreate for small-file uploads (`/api/batchprecreate`).
///
/// Form field `param` carries a JSON object containing `file_info` as a task-ID-keyed JSON map
/// (not an array), with each entry holding `path`, `target_path`, `size`, `isdir`, `block_list`,
/// `content-md5`, `slice-md5`, `local_ctime`, `local_mtime`, and optional `rtype`. Enterprise
/// uploads use `/mid_enterprise_v2/api/batchprecreate`.
///
/// Ref: `bnusdk.dll @ 0x18028a160, 0x1801e55a0`.
///
/// # Responses
///
/// - `0`: Success - returns `uploadid` and per-file `file_res`.
///
/// # Example
/// ```ignore
/// let resp = client.execute(&upload::BatchPrecreate {
///     param: serde_json::json!({ "file_info": [] }).to_string(),
/// }).await?;
/// ```
///
/// # See also
/// - [`BatchGetFileList`]
/// - [`Superfile2BatchUpload`]
/// - [`BatchCreateCommit`]
#[derive(Debug, Clone)]
pub struct BatchPrecreate {
    /// JSON-serialized batch file descriptors (`param`).
    pub param: String,
}

impl Endpoint for BatchPrecreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPan;
    const PATH: &'static str = "/api/batchprecreate";
    type Response = BatchUploadResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("param", &self.param);
        Ok(form.into_form())
    }
}

/// Queries per-file rapid-upload hits during a batch upload (`/api/batch/getfilelist`).
///
/// Form field `param` carries `uploadid` and `file_info` as a task-ID-keyed JSON map (not an
/// array), with each entry containing `path`, `size`, `md5`, and `slice_md5`. Enterprise uploads
/// use `/mid_enterprise_v2/api/getfilelist`.
///
/// Ref: `bnusdk.dll @ 0x18028c8c0, 0x1801e4b60, 0x1801f0110`.
///
/// # Responses
///
/// - `0`: HTTP `200` / `errno: 0`: success - returns task-ID-keyed `file_res` entries containing `hit` and `info`.
///
/// # Example
/// ```ignore
/// let resp = client.execute(&upload::BatchGetFileList {
///     param: serde_json::json!({ "file_info": [] }).to_string(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct BatchGetFileList {
    /// JSON-serialized batch lookup payload (`param`).
    pub param: String,
}

impl Endpoint for BatchGetFileList {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPan;
    const PATH: &'static str = "/api/batch/getfilelist";
    type Response = BatchUploadResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("param", &self.param);
        Ok(form.into_form())
    }
}

/// Uploads a batched small-file blob part to `superfile2` (`method=batchupload`).
///
/// Default max batch block size is `6 MiB` (`batch_upload_max_block_size`). Enterprise uploads
/// append `product_type=enterprise`; retries append `wp_retry_num`.
///
/// Ref: `bnusdk.dll @ 0x18028a6d0, 0x1801df650`.
///
/// # Responses
///
/// - `0`: HTTP `200` / `errno: 0`: success - returns uploaded batch part `md5` and `request_id`.
///
/// # Example
/// ```ignore
/// let resp = client.execute(&upload::Superfile2BatchUpload {
///     uploadid: "<uploadid>".into(),
///     partseq: 0,
///     enterprise: false,
///     wp_retry_num: None,
///     chunk: bytes,
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct Superfile2BatchUpload {
    /// Upload session ID (`uploadid`) from [`BatchPrecreate`].
    pub uploadid: String,
    /// 0-based batch part sequence number (`partseq`).
    pub partseq: u32,
    /// Appends `product_type=enterprise` when `true`.
    pub enterprise: bool,
    /// Optional retry counter (`wp_retry_num`).
    pub wp_retry_num: Option<u32>,
    /// Raw concatenated small-file batch payload bytes.
    pub chunk: Vec<u8>,
}

impl Endpoint for Superfile2BatchUpload {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPcs;
    const PATH: &'static str = "/rest/2.0/pcs/superfile2";
    type Response = Superfile2UploadResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("method", "batchupload")
            .push("uploadid", &self.uploadid)
            .push("partseq", self.partseq);
        if self.enterprise {
            query.push("product_type", "enterprise");
        }
        query.push_opt("wp_retry_num", self.wp_retry_num);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::MultipartFile {
            field_name: "filename",
            file_name: "name",
            content_type: "application/octet-stream",
            bytes: self.chunk.clone(),
        })
    }
}

/// Finalizes a small-file batch upload session (`/api/batchcreate?a=commit`).
///
/// Form field `param` carries `uploadid` and `file_info` as a task-ID-keyed JSON map (not an
/// array), with each entry containing `path`, `target_path`, `size`, `isdir`, `block_list`,
/// `content-md5`, `local_ctime`, `local_mtime`, and optional `rtype`. Enterprise uploads use
/// `/mid_enterprise_v2/api/batchcreate` (omitting `?a=commit`).
///
/// Ref: `bnusdk.dll @ 0x180289ba0, 0x1801e3640`.
///
/// # Responses
///
/// - `0`: Success - returns created file metadata inside `file_res`.
///
/// # Example
/// ```ignore
/// let resp = client.execute(&upload::BatchCreateCommit {
///     param: serde_json::json!({ "file_info": [] }).to_string(),
/// }).await?;
/// ```
#[derive(Debug, Clone)]
pub struct BatchCreateCommit {
    /// JSON-serialized batch commit payload (`param`).
    pub param: String,
}

impl Endpoint for BatchCreateCommit {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::BnusdkPan;
    const PATH: &'static str = "/api/batchcreate";
    type Response = BatchUploadResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("a", "commit");
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("param", &self.param);
        Ok(form.into_form())
    }
}
