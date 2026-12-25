//! Knowledge base and enterprise wiki endpoints (`/knowledge/*`, `/mid_enterprise_v2/api/knowledge/*`, `/klgbase/path_wiki/wiki/*`).

use crate::endpoint::{Endpoint, Params, RequestBody};
use crate::error::Result;
use crate::profile::TransportProfile;
use crate::types::{AppId, GenericPanResponse};
use http::Method;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Checks knowledge base directory availability (`/knowledge/checkdir`).
///
/// Ref: `browserengine.dll @ 0x1804ae2e0`.
///
/// # Responses
///
/// - `0`: Success (`errno = 0`).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct KnowledgeCheckDir;

impl Endpoint for KnowledgeCheckDir {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/knowledge/checkdir";
    type Response = GenericPanResponse;
}

/// Lists subscribed knowledge base items with cursor pagination (`/knowledge/sublist`).
///
/// Ref: `browserengine.dll @ 0x18054e830`.
///
/// # Responses
///
/// - `0`: Success (`errno = 0`).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct KnowledgeSubList {
    /// Maximum records to return (`size`).
    pub size: u32,
    /// Pagination cursor (`cursor`).
    pub cursor: String,
}

/// Inner payload wrapper for [`KnowledgeSubListResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnowledgeSubListData {
    /// Subscribed knowledge base record entries (each typically contains `fsid`, `server_filename`, `filepath`, and `is_update`).
    #[serde(default)]
    pub records: Vec<serde_json::Value>,
    /// Additional fields within `data`.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`KnowledgeSubList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnowledgeSubListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Subscription list payload containing `records`.
    #[serde(default)]
    pub data: Option<KnowledgeSubListData>,
    /// Additional server fields (e.g. `cursor`, `has_more`).
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for KnowledgeSubList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/knowledge/sublist";
    type Response = KnowledgeSubListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("size", self.size).push("cursor", &self.cursor);
        Ok(query.into_vec())
    }
}

/// Checks whether a shared knowledge base link (`surl`, `share_uk`) is already subscribed.
///
/// Ref: `browserengine.dll @ 0x180e49f80`.
///
/// # Responses
///
/// - `0`: Success (`errno = 0`).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct KnowledgeSubExist {
    /// Subscription check type (`query_type`).
    pub query_type: u32,
    /// Owner's 64-bit Baidu user ID (`share_uk`).
    pub share_uk: u64,
    /// Share short URL slug (`surl`).
    pub surl: String,
}

impl Endpoint for KnowledgeSubExist {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/knowledge/sub/exist";
    type Response = GenericPanResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("query_type", self.query_type)
            .push("share_uk", self.share_uk)
            .push("surl", &self.surl);
        Ok(query.into_vec())
    }
}

/// Subscription action (`op`) for [`KnowledgeSubAct`] (`/knowledge/sub/act`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u32)]
pub enum KnowledgeSubOp {
    /// Unsubscribe from the shared knowledge base (`0`).
    Unsubscribe = 0,
    /// Subscribe to the shared knowledge base (`1`).
    #[default]
    Subscribe = 1,
}

impl KnowledgeSubOp {
    pub const fn as_u32(self) -> u32 {
        self as u32
    }
}

impl std::fmt::Display for KnowledgeSubOp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_u32())
    }
}

/// Subscribes to or unsubscribes from a shared knowledge base (`op`).
///
/// Ref: `browserengine.dll @ 0x180e4a8b0, 0x180e4b420`.
///
/// # Responses
///
/// - `0`: Success (`errno = 0`).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct KnowledgeSubAct {
    /// Share short URL slug (`surl`).
    pub surl: String,
    /// Owner's 64-bit Baidu user ID (`share_uk`).
    pub share_uk: u64,
    /// Subscription action.
    pub op: KnowledgeSubOp,
}

/// Response payload for [`KnowledgeSubAct`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnowledgeSubActResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for KnowledgeSubAct {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/knowledge/sub/act";
    type Response = KnowledgeSubActResponse;

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("surl", &self.surl)
            .push("share_uk", self.share_uk)
            .push("op", self.op);
        Ok(form.into_form())
    }
}

/// Polls knowledge base subscription update notifications (`/knowledge/subnotice`).
///
/// Ref: `browserengine.dll @ 0x180e4beb0`.
///
/// # Responses
///
/// - `0`: Success (`errno = 0`).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone, Default)]
pub struct KnowledgeSubNotice;

impl Endpoint for KnowledgeSubNotice {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/knowledge/subnotice";
    type Response = GenericPanResponse;
}

// ============================================================================
// Enterprise Knowledge Base Import APIs (`/mid_enterprise_v2/api/knowledge/*`)
// ============================================================================

/// Summary entry for an enterprise wiki/knowledge base repository.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnowledgeRepoItem {
    /// Repository GUID (`repositoryGuid`).
    #[serde(rename = "repositoryGuid", default)]
    pub repository_guid: Option<String>,
    /// Parent space GUID (`spaceGuid`).
    #[serde(rename = "spaceGuid", default)]
    pub space_guid: Option<String>,
    /// Parent group/department GUID (`groupGuid`).
    #[serde(rename = "groupGuid", default)]
    pub group_guid: Option<String>,
    /// Optional root document GUID (`docGuid`).
    #[serde(rename = "docGuid", default)]
    pub doc_guid: Option<String>,
    /// Display name of the repository (`name`).
    #[serde(default)]
    pub name: Option<String>,
    /// Additional repository metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Lists enterprise knowledge base repositories with edit permissions (`/mid_enterprise_v2/api/knowledge/repositories`).
///
/// Cataloged under `/api/knowledge/repositories`; in `core.asar` module `926982` it is prefixed
/// with `apiPathPrefix = "/mid_enterprise_v2"` and `main.js` automatically appends `app_id=24029990` and `cid`.
///
/// Ref: `core.asar/renderer.js @ 8406185 (mod 926982.s2), 8404627 (mod 173242.Bd), 7849312`.
///
/// # Responses
///
/// - `0`: Success (`errno = 0`), returning `data.total`, optional `data.personRepo`, and `data.otherRepos`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct KnowledgeRepositories {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// 1-based page number (`page`; desktop default is `1`).
    pub page: u32,
    /// Entries per page (`pageSize`; desktop default is `30`).
    pub page_size: u32,
    /// Optional keyword filter (`q`).
    pub query: Option<String>,
}

/// Inner `data` payload for [`KnowledgeRepositoriesResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnowledgeRepositoriesData {
    /// Total number of matching repositories (`total`).
    #[serde(default)]
    pub total: Option<u64>,
    /// User's personal repository inside the organization (`personRepo`), if present.
    #[serde(rename = "personRepo", default)]
    pub person_repo: Option<KnowledgeRepoItem>,
    /// Shared/team repositories (`otherRepos`).
    #[serde(rename = "otherRepos", default)]
    pub other_repos: Vec<KnowledgeRepoItem>,
    /// Additional fields within `data`.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`KnowledgeRepositories`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnowledgeRepositoriesResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Paginated repository listing payload (`data`).
    #[serde(default)]
    pub data: Option<KnowledgeRepositoriesData>,
    /// Additional top-level server fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for KnowledgeRepositories {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/knowledge/repositories";
    type Response = KnowledgeRepositoriesResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid)
            .push("page", self.page)
            .push("pageSize", self.page_size)
            .push_opt("q", self.query.as_deref());
        Ok(query.into_vec())
    }
}

/// Tree node representing a document or folder inside an enterprise knowledge base repository.
///
/// Field names and integer enum values are confirmed by
/// `app.asar/node_modules/@baidu/disk-ee/components/knowledge/{fileTree.vue,utils/constants.js,utils/icon.js}`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnowledgeDocNode {
    /// Document/node GUID (`docGuid`).
    #[serde(rename = "docGuid", default)]
    pub doc_guid: Option<String>,
    /// Document or directory display name (`name`).
    #[serde(default)]
    pub name: Option<String>,
    /// Node type (`type`: `1` = Document, `2` = Directory/Book, `4` = Sheet, `6` = PPT, `7` = Datasheet).
    #[serde(rename = "type", default)]
    pub doc_type: Option<u32>,
    /// Sharing scope (`scope`: `5` = PagePublic, `6` = PagePublicEdit, `20` = pageClosed).
    #[serde(default)]
    pub scope: Option<u32>,
    /// Whether a directory inherits repository permissions (`inheritRepo`: `1` = Inherit, `2` = NotInherit).
    #[serde(rename = "inheritRepo", default)]
    pub inherit_repo: Option<u32>,
    /// Number of direct child nodes (`childCount`).
    #[serde(rename = "childCount", default)]
    pub child_count: Option<u64>,
    /// Optional nested child directory/document nodes (`dirs`).
    #[serde(default)]
    pub dirs: Vec<KnowledgeDocNode>,
    /// Additional node metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Lists child documents/directories inside an enterprise knowledge base repository (`/mid_enterprise_v2/api/knowledge/doclist`).
///
/// Cataloged under `/api/knowledge/doclist`; in `core.asar` module `926982` it is prefixed
/// with `apiPathPrefix = "/mid_enterprise_v2"` and `main.js` automatically appends `app_id=24029990` and `cid`.
///
/// Ref: `core.asar/renderer.js @ 8406235 (mod 926982.Mo), 8404693 (mod 173242.h); core.asar/9899.js @ 1011710`.
///
/// # Responses
///
/// - `0`: Success (`errno = 0`), returning `data.dirs`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct KnowledgeDocList {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Target repository GUID (`repo_id`).
    pub repo_id: String,
    /// Optional parent document GUID (`page_id`; omit for the repository root).
    pub page_id: Option<String>,
}

/// Inner `data` payload for [`KnowledgeDocListResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnowledgeDocListData {
    /// Child document and directory nodes (`dirs`).
    #[serde(default)]
    pub dirs: Vec<KnowledgeDocNode>,
    /// Additional fields within `data`.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`KnowledgeDocList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnowledgeDocListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Document listing payload (`data`).
    #[serde(default)]
    pub data: Option<KnowledgeDocListData>,
    /// Additional top-level server fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for KnowledgeDocList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/knowledge/doclist";
    type Response = KnowledgeDocListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid)
            .push("repo_id", &self.repo_id)
            .push_opt("page_id", self.page_id.as_deref());
        Ok(query.into_vec())
    }
}

/// Imports an Enterprise Netdisk file into an enterprise knowledge base repository (`/mid_enterprise_v2/api/knowledge/import`).
///
/// Note the parameter placement in `core.asar` module `173242.hB`: the wrapper swaps `data` and
/// `params`, sending `fs_id` in the **query string** (alongside `app_id=24029990` and `cid`) and
/// `to_space_id`, `to_group_id`, `to_repo_id`, `to_page_id` in the **form-encoded POST body**.
///
/// Ref: `core.asar/renderer.js @ 8406280 (mod 926982.wi), 8404380 (mod 173242.hB); core.asar/9899.js @ 1012547`.
///
/// # Responses
///
/// - `0`: Success (`errno = 0`), returning `data.page_url`.
/// - `50571`: New document quota limit reached (`新建文档数已达上限`).
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct KnowledgeImport {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Source enterprise file ID (`fs_id`, sent as a query parameter).
    pub fs_id: u64,
    /// Destination space GUID (`to_space_id`, sent in form body).
    pub to_space_id: String,
    /// Destination group GUID (`to_group_id`, sent in form body).
    pub to_group_id: String,
    /// Destination repository GUID (`to_repo_id`, sent in form body).
    pub to_repo_id: String,
    /// Optional destination parent document GUID (`to_page_id`, sent in form body).
    pub to_page_id: Option<String>,
}

/// Inner `data` payload for [`KnowledgeImportResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnowledgeImportData {
    /// URL of the newly imported wiki document (`page_url`).
    #[serde(default)]
    pub page_url: Option<String>,
    /// Additional fields within `data`.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`KnowledgeImport`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnowledgeImportResponse {
    /// API status code (`0` = success; `50571` = document limit reached).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Import result payload (`data`).
    #[serde(default)]
    pub data: Option<KnowledgeImportData>,
    /// Additional top-level server fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for KnowledgeImport {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/mid_enterprise_v2/api/knowledge/import";
    type Response = KnowledgeImportResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("app_id", AppId::Enterprise)
            .push("cid", &self.cid)
            .push("fs_id", self.fs_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        let mut form = Params::new();
        form.push("to_space_id", &self.to_space_id)
            .push("to_group_id", &self.to_group_id)
            .push("to_repo_id", &self.to_repo_id)
            .push_opt("to_page_id", self.to_page_id.as_deref());
        Ok(form.into_form())
    }
}

// ============================================================================
// Enterprise Wiki Service APIs (`/klgbase/path_wiki/wiki/*`)
// ============================================================================

/// Repository identifiers returned by [`WikiOpenCheck`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiRepositoryRef {
    /// Space GUID (`spaceGuid`).
    #[serde(rename = "spaceGuid", default)]
    pub space_guid: Option<String>,
    /// Group GUID (`groupGuid`).
    #[serde(rename = "groupGuid", default)]
    pub group_guid: Option<String>,
    /// Repository GUID (`repositoryGuid`).
    #[serde(rename = "repositoryGuid", default)]
    pub repository_guid: Option<String>,
    /// Additional repository fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Wiki user identifier returned by [`WikiOpenCheck`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiUserRef {
    /// Wiki user GUID (`userGuid`), appended to `front_traceId` in subsequent wiki calls.
    #[serde(rename = "userGuid", default)]
    pub user_guid: Option<String>,
    /// Additional user fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Checks whether the enterprise wiki/knowledge base service is enabled for an organization (`/klgbase/path_wiki/wiki/as/open/check`).
///
/// Ref: `core.asar/renderer.js @ 8408758 (mod 926982.pc), 8395966 (mod 775034.FI); core.asar/9899.js @ 965647`.
///
/// # Responses
///
/// - `200`: Success (`returnCode = 200`), returning default `result.repository` and `result.user`.
/// - `!= 200`: Service unavailable or request failed.
#[derive(Debug, Clone)]
pub struct WikiOpenCheck {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Client trace identifier (`front_traceId`, formatted as `{ms}_{rand4}_{YYYY-MM-DD-HHmm}-`).
    pub front_trace_id: String,
}

/// Inner `result` payload for [`WikiOpenCheckResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiOpenCheckResult {
    /// Default wiki repository reference (`repository`).
    #[serde(default)]
    pub repository: Option<WikiRepositoryRef>,
    /// Current wiki user reference (`user`).
    #[serde(default)]
    pub user: Option<WikiUserRef>,
    /// Additional fields within `result`.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`WikiOpenCheck`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiOpenCheckResponse {
    /// Wiki service status code (`200` = success).
    #[serde(rename = "returnCode", default)]
    pub return_code: Option<i64>,
    /// Wiki open-check payload (`result`).
    #[serde(default)]
    pub result: Option<WikiOpenCheckResult>,
    /// Additional top-level server fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for WikiOpenCheck {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/klgbase/path_wiki/wiki/as/open/check";
    type Response = WikiOpenCheckResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("cid", &self.cid)
            .push("front_traceId", &self.front_trace_id);
        Ok(query.into_vec())
    }
}

/// Queries wiki repository index metadata and obtains the `accessToken` used for `x-wiki-access` (`/klgbase/path_wiki/wiki/ku/index/info/query`).
///
/// Ref: `core.asar/renderer.js @ 8407572 (mod 926982.T3), 8396044 (mod 775034.DB); core.asar/9899.js @ 965844`.
///
/// # Responses
///
/// - `200`: Success (`returnCode = 200`), returning `result.accessToken`.
/// - `!= 200`: Request failed.
#[derive(Debug, Clone)]
pub struct WikiIndexInfoQuery {
    /// Enterprise organization ID (`cid`, query parameter).
    pub cid: String,
    /// Client trace identifier (`front_traceId`, query parameter).
    pub front_trace_id: String,
    /// Group GUID (`groupGuid`, JSON body).
    pub group_guid: String,
    /// Repository GUID (`repositoryGuid`, JSON body).
    pub repository_guid: String,
    /// Space GUID (`spaceGuid`, JSON body).
    pub space_guid: String,
    /// Query type (`type`, JSON body; desktop caller passes `2`).
    pub query_type: u32,
}

/// Inner `result` payload for [`WikiIndexInfoQueryResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiIndexInfoResult {
    /// Repository access token (`accessToken`), passed as the `x-wiki-access` header to [`WikiDocsDir`] and [`WikiDocsCreate`].
    #[serde(rename = "accessToken", default)]
    pub access_token: Option<String>,
    /// Additional fields within `result`.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`WikiIndexInfoQuery`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiIndexInfoQueryResponse {
    /// Wiki service status code (`200` = success).
    #[serde(rename = "returnCode", default)]
    pub return_code: Option<i64>,
    /// Index query result payload (`result`).
    #[serde(default)]
    pub result: Option<WikiIndexInfoResult>,
    /// Additional top-level server fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for WikiIndexInfoQuery {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/klgbase/path_wiki/wiki/ku/index/info/query";
    type Response = WikiIndexInfoQueryResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("cid", &self.cid)
            .push("front_traceId", &self.front_trace_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "groupGuid": self.group_guid,
            "repositoryGuid": self.repository_guid,
            "spaceGuid": self.space_guid,
            "type": self.query_type,
        })))
    }
}

/// Entry returned in `result[]` of [`WikiDocsDirResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiDocEntry {
    /// Document or directory GUID (`docGuid`).
    #[serde(rename = "docGuid", default)]
    pub doc_guid: Option<String>,
    /// Display name (`name`).
    #[serde(default)]
    pub name: Option<String>,
    /// Entry type (`type`: `1` = Document, `2` = Directory/Book, `4` = Sheet, `6` = PPT, `7` = Datasheet).
    #[serde(rename = "type", default)]
    pub doc_type: Option<u32>,
    /// Additional document entry metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Lists wiki documents and folders under a parent GUID (`/klgbase/path_wiki/wiki/ku/docs/dir`).
///
/// Requires the `x-wiki-access` header obtained from [`WikiIndexInfoQuery`].
///
/// Ref: `core.asar/renderer.js @ 8407158 (mod 926982.L3), 8396190 (mod 775034.H); core.asar/9899.js @ 966054`.
///
/// # Responses
///
/// - `200`: Success (`returnCode = 200`), returning `result[]`.
/// - `!= 200`: Request failed or invalid access token.
#[derive(Debug, Clone)]
pub struct WikiDocsDir {
    /// Enterprise organization ID (`cid`, query parameter).
    pub cid: String,
    /// Client trace identifier (`front_traceId`, query parameter).
    pub front_trace_id: String,
    /// Wiki access token sent in the `x-wiki-access` HTTP header.
    pub x_wiki_access: String,
    /// Parent document GUID (`parentGuid`; pass `""` for root).
    pub parent_guid: String,
    /// Repository GUID (`repositoryGuid`).
    pub repository_guid: String,
}

/// Response payload for [`WikiDocsDir`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiDocsDirResponse {
    /// Wiki service status code (`200` = success).
    #[serde(rename = "returnCode", default)]
    pub return_code: Option<i64>,
    /// Directory entries (`result[]`).
    #[serde(default)]
    pub result: Vec<WikiDocEntry>,
    /// Additional top-level server fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for WikiDocsDir {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/klgbase/path_wiki/wiki/ku/docs/dir";
    type Response = WikiDocsDirResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("cid", &self.cid)
            .push("front_traceId", &self.front_trace_id)
            .push("parentGuid", &self.parent_guid)
            .push("repositoryGuid", &self.repository_guid);
        Ok(query.into_vec())
    }

    fn extra_headers(&self) -> Vec<(String, String)> {
        vec![("x-wiki-access".to_owned(), self.x_wiki_access.clone())]
    }
}

/// Wiki document descriptor returned by [`WikiDocsCreate`] and [`WikiHomepageRecords`].
///
/// Note: `handleOpenWiki` in `core.asar/9899.js @ 967051` reads `repositoryGuid` when handling a
/// newly created document and `repoGuid` when opening an existing homepage record.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiDocRecord {
    /// Space GUID (`spaceGuid`).
    #[serde(rename = "spaceGuid", default)]
    pub space_guid: Option<String>,
    /// Group GUID (`groupGuid`).
    #[serde(rename = "groupGuid", default)]
    pub group_guid: Option<String>,
    /// Repository GUID (`repositoryGuid`, returned by `docs/create`).
    #[serde(rename = "repositoryGuid", default)]
    pub repository_guid: Option<String>,
    /// Repository GUID alias (`repoGuid`, returned by `homepage/records`).
    #[serde(rename = "repoGuid", default)]
    pub repo_guid: Option<String>,
    /// Document GUID (`docGuid`).
    #[serde(rename = "docGuid", default)]
    pub doc_guid: Option<String>,
    /// Additional document metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Creates a new wiki document inside a repository (`/klgbase/path_wiki/wiki/ku/docs/create`).
///
/// Requires the `x-wiki-access` header obtained from [`WikiIndexInfoQuery`].
///
/// Ref: `core.asar/renderer.js @ 8408554 (mod 926982.oi), 8396453 (mod 775034.C2); core.asar/9899.js @ 966466`.
///
/// # Responses
///
/// - `200`: Success (`returnCode = 200`), returning the created document in `result`.
/// - `!= 200`: Request failed or invalid access token.
#[derive(Debug, Clone)]
pub struct WikiDocsCreate {
    /// Enterprise organization ID (`cid`, query parameter).
    pub cid: String,
    /// Client trace identifier (`front_traceId`, formatted as `{ms}_{rand4}_{YYYY-MM-DD-HHmm}-{userGuid}`).
    pub front_trace_id: String,
    /// Wiki access token sent in the `x-wiki-access` HTTP header.
    pub x_wiki_access: String,
    /// Sort position value (`position`, JSON body; desktop passes `Date.now()` milliseconds).
    pub position: u64,
    /// Parent document GUID (`parentGuid`, JSON body; `""` for root).
    pub parent_guid: String,
    /// New document title (`name`, JSON body; desktop defaults to `"未命名文档"`).
    pub name: String,
    /// Space GUID (`spaceGuid`, JSON body).
    pub space_guid: String,
    /// Book placement type (`bookType`, JSON body: `1` = NoBook, `2` = IsBook, `3` = InBook).
    pub book_type: u32,
    /// Group GUID (`groupGuid`, JSON body).
    pub group_guid: String,
    /// Repository GUID (`repositoryGuid`, JSON body).
    pub repository_guid: String,
}

/// Response payload for [`WikiDocsCreate`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiDocsCreateResponse {
    /// Wiki service status code (`200` = success).
    #[serde(rename = "returnCode", default)]
    pub return_code: Option<i64>,
    /// Newly created wiki document record (`result`).
    #[serde(default)]
    pub result: Option<WikiDocRecord>,
    /// Additional top-level server fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for WikiDocsCreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/klgbase/path_wiki/wiki/ku/docs/create";
    type Response = WikiDocsCreateResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("cid", &self.cid)
            .push("front_traceId", &self.front_trace_id);
        Ok(query.into_vec())
    }

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "position": self.position,
            "parentGuid": self.parent_guid,
            "name": self.name,
            "spaceGuid": self.space_guid,
            "bookType": self.book_type,
            "groupGuid": self.group_guid,
            "repositoryGuid": self.repository_guid,
        })))
    }

    fn extra_headers(&self) -> Vec<(String, String)> {
        vec![("x-wiki-access".to_owned(), self.x_wiki_access.clone())]
    }
}

/// Lists recently visited wiki document records for the homepage (`/klgbase/path_wiki/wiki/ku/homepage/records`).
///
/// Ref: `core.asar/renderer.js @ 8407625 (mod 926982.Xq), 8396333 (mod 775034.tX); core.asar/9899.js @ 966272`.
///
/// # Responses
///
/// - `200`: Success (`returnCode = 200`), returning `result.data[]`.
/// - `!= 200`: Request failed.
#[derive(Debug, Clone)]
pub struct WikiHomepageRecords {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// Client trace identifier (`front_traceId`, formatted as `{ms}_{rand4}_{YYYY-MM-DD-HHmm}-{userGuid}`).
    pub front_trace_id: String,
    /// Entries per page (`pageSize`; desktop hardcodes `20`).
    pub page_size: u32,
    /// 1-based page number (`pageNum`; desktop hardcodes `1`).
    pub page_num: u32,
}

/// Inner `result` payload for [`WikiHomepageRecordsResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiHomepageRecordsResult {
    /// Recent wiki document records (`data[]`).
    #[serde(default)]
    pub data: Vec<WikiDocRecord>,
    /// Additional fields within `result`.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`WikiHomepageRecords`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiHomepageRecordsResponse {
    /// Wiki service status code (`200` = success).
    #[serde(rename = "returnCode", default)]
    pub return_code: Option<i64>,
    /// Recent records payload (`result`).
    #[serde(default)]
    pub result: Option<WikiHomepageRecordsResult>,
    /// Additional top-level server fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for WikiHomepageRecords {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/klgbase/path_wiki/wiki/ku/homepage/records";
    type Response = WikiHomepageRecordsResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("cid", &self.cid)
            .push("front_traceId", &self.front_trace_id)
            .push("pageSize", self.page_size)
            .push("pageNum", self.page_num);
        Ok(query.into_vec())
    }
}

/// Followed/bookmarked wiki entry returned in [`WikiHomepageFollowResult::data`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiFollowItem {
    /// Space GUID (`spaceGuid`).
    #[serde(rename = "spaceGuid", default)]
    pub space_guid: Option<String>,
    /// Group GUID (`groupGuid`).
    #[serde(rename = "groupGuid", default)]
    pub group_guid: Option<String>,
    /// Repository GUID (`repoGuid`).
    #[serde(rename = "repoGuid", default)]
    pub repo_guid: Option<String>,
    /// Document GUID (`docGuid`).
    #[serde(rename = "docGuid", default)]
    pub doc_guid: Option<String>,
    /// Item display name (`name`).
    #[serde(default)]
    pub name: Option<String>,
    /// Item type (`type`, used to distinguish repository/group/document entries).
    #[serde(rename = "type", default)]
    pub doc_type: Option<u32>,
    /// Creator display name (`upName`).
    #[serde(rename = "upName", default)]
    pub up_name: Option<String>,
    /// Last modification timestamp (`time`).
    #[serde(default)]
    pub time: Option<serde_json::Value>,
    /// Additional item metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Lists followed/collected wiki knowledge base items for the homepage (`/klgbase/path_wiki/wiki/ku/homepage/follow`).
///
/// Ref: `core.asar/renderer.js @ 8408278 (mod 926982.i7); core.asar/6254.js @ 367428`.
///
/// # Responses
///
/// - `200`: Success (`returnCode = 200`), returning `result.data[]`.
/// - `!= 200`: Request failed.
#[derive(Debug, Clone)]
pub struct WikiHomepageFollow {
    /// Enterprise organization ID (`cid`).
    pub cid: String,
    /// 1-based page number (`pageNum`).
    pub page_num: u32,
    /// Entries per page (`pageSize`; desktop uses `100`).
    pub page_size: u32,
}

/// Inner `result` payload for [`WikiHomepageFollowResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiHomepageFollowResult {
    /// Followed wiki items (`data[]`).
    #[serde(default)]
    pub data: Vec<WikiFollowItem>,
    /// Additional fields within `result`.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`WikiHomepageFollow`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiHomepageFollowResponse {
    /// Wiki service status code (`200` = success).
    #[serde(rename = "returnCode", default)]
    pub return_code: Option<i64>,
    /// Followed items payload (`result`).
    #[serde(default)]
    pub result: Option<WikiHomepageFollowResult>,
    /// Additional top-level server fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for WikiHomepageFollow {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/klgbase/path_wiki/wiki/ku/homepage/follow";
    type Response = WikiHomepageFollowResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query
            .push("pageNum", self.page_num)
            .push("pageSize", self.page_size)
            .push("cid", &self.cid);
        Ok(query.into_vec())
    }
}

// ============================================================================
// Personal AI Knowledge Base APIs (`/knowledge/create`, `/knowledge/ownlist`)
// ============================================================================

/// Creates a personal AI knowledge base from a Netdisk directory or file (`/knowledge/create`).
///
/// In `core.asar` module `948879.zH`, the desktop client sets `nodecodeURIComponent: true`, which
/// instructs `main.js` to serialize the POST body as JSON (`{"fsid": "<fsid>"}`) rather than form-encoded.
///
/// Ref: `core.asar/renderer.js @ 6334929 (mod 685027.pA8), 6288880 (mod 948879.zH), 8215260; core.asar/main.js @ 77500; video_player.asar/main.js @ 101308; video_player.asar/renderer.js @ 1579950`.
///
/// # Responses
///
/// - `0`: Success (`errno = 0`).
/// - `!= 0`: Creation/deep-analysis failed.
#[derive(Debug, Clone)]
pub struct KnowledgeCreate {
    /// Target Netdisk file or directory ID (`fsid`, serialized as a JSON string).
    pub fsid: u64,
}

/// Response payload for [`KnowledgeCreate`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnowledgeCreateResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Optional human-readable error message.
    #[serde(default, alias = "error_msg", alias = "err_msg")]
    pub errmsg: Option<String>,
    /// Additional server response fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for KnowledgeCreate {
    const METHOD: Method = Method::POST;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/knowledge/create";
    type Response = KnowledgeCreateResponse;

    fn body(&self) -> Result<RequestBody> {
        Ok(RequestBody::Json(serde_json::json!({
            "fsid": self.fsid.to_string(),
        })))
    }
}

/// Entry representing a user-owned personal AI knowledge base directory in [`KnowledgeOwnListResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnowledgeOwnItem {
    /// Knowledge base directory file ID (`fsid`; may be integer or numeric string).
    #[serde(default)]
    pub fsid: Option<serde_json::Value>,
    /// Remote Netdisk directory path (`path`).
    #[serde(default)]
    pub path: Option<String>,
    /// Knowledge base directory name (`server_filename`).
    #[serde(default)]
    pub server_filename: Option<String>,
    /// Additional directory metadata fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Lists the current user's own personal AI knowledge base directories (`/knowledge/ownlist`).
///
/// Ref: `core.asar/renderer.js @ 6334975 (mod 685027.ycb), 6289188 (mod 948879.z4); core.asar/main.js @ 77546; core.asar/2842.js @ 3083318, 3083614`.
///
/// # Responses
///
/// - `0`: Success (`errno = 0`), returning `data.list[]`.
/// - `!= 0`: Request failed.
#[derive(Debug, Clone)]
pub struct KnowledgeOwnList {
    /// 1-based page number (`page`).
    pub page: u32,
    /// Entries per page (`size`; desktop uses `50`).
    pub size: u32,
}

/// Inner `data` payload for [`KnowledgeOwnListResponse`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnowledgeOwnListData {
    /// Owned knowledge base directory entries (`list[]`).
    #[serde(default)]
    pub list: Vec<KnowledgeOwnItem>,
    /// Additional fields within `data`.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Response payload for [`KnowledgeOwnList`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnowledgeOwnListResponse {
    /// API status code (`0` = success).
    #[serde(default, alias = "error_code")]
    pub errno: i64,
    /// Owned knowledge base list payload (`data`).
    #[serde(default)]
    pub data: Option<KnowledgeOwnListData>,
    /// Additional top-level server fields.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Endpoint for KnowledgeOwnList {
    const METHOD: Method = Method::GET;
    const PROFILE: TransportProfile = TransportProfile::PanDesktop;
    const PATH: &'static str = "/knowledge/ownlist";
    type Response = KnowledgeOwnListResponse;

    fn query_params(&self) -> Result<Vec<(Cow<'static, str>, String)>> {
        let mut query = Params::new();
        query.push("page", self.page).push("size", self.size);
        Ok(query.into_vec())
    }
}
