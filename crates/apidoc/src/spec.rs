//! Protocol specification data model emitted to `spec.json` and consumed by the static UI.

use crate::docparse::ResponseCodeDoc;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Optional sidebar display metadata for a documentation category.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryMeta {
    /// Numeric prefix (e.g. `1` matching `"1. Auth..."`) or exact category name.
    pub match_key: String,
    /// Concise sidebar label (e.g. `"Auth & Session"`).
    pub short_label: String,
    /// Logical sidebar group (`"core"` or `"extra"`).
    pub group: String,
    /// Optional category description (auto-populated from module `//!` doc comments when omitted).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}

impl CategoryMeta {
    pub fn core(match_key: impl Into<String>, short_label: impl Into<String>) -> Self {
        Self {
            match_key: match_key.into(),
            short_label: short_label.into(),
            group: "core".to_owned(),
            description: String::new(),
        }
    }

    pub fn extra(match_key: impl Into<String>, short_label: impl Into<String>) -> Self {
        Self {
            match_key: match_key.into(),
            short_label: short_label.into(),
            group: "extra".to_owned(),
            description: String::new(),
        }
    }
}

fn default_warning_level() -> String {
    "warning".to_owned()
}

fn default_true() -> bool {
    true
}

/// Optional site-wide warning or notice banner shown at the top of generated pages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteWarning {
    /// Optional short heading rendered above the warning message.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// Warning body text (supports inline Markdown: `code`, `**bold**`, and `[links](url)`).
    pub message: String,
    /// Visual severity level (`"warning"`, `"important"`, `"danger"`, or `"info"`).
    #[serde(default = "default_warning_level")]
    pub level: String,
    /// Whether visitors can dismiss the banner (defaults to `true`).
    #[serde(default = "default_true")]
    pub dismissible: bool,
}

/// Complete machine-readable protocol specification bundle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProtocolSpec {
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub brand: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub crate_name: String,
    pub client_version: String,
    pub sdk_version: String,
    pub kernel_version: String,
    pub artifacts: Vec<ArtifactHash>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<SiteWarning>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub category_meta: Vec<CategoryMeta>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ref_aliases: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub var_aliases: BTreeMap<String, String>,
    #[serde(default)]
    pub show_typed_status: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignored_vars: Vec<String>,
    pub profiles: Vec<ProfileSpec>,
    pub tokens: Vec<TokenSpec>,
    pub constants: Vec<ConstSpec>,
    pub encodings: Vec<EncodingSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schemas: Vec<TypeSchemaSpec>,
    pub algorithms: Vec<AlgorithmSpec>,
    pub workflows: Vec<WorkflowSpec>,
    pub endpoints: Vec<EndpointSpec>,
}

/// Documented JSON Schema for a reusable request/payload item type.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TypeSchemaSpec {
    pub id: String,
    pub name: String,
    pub rust_path: String,
    pub description: String,
    pub schema: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactHash {
    pub name: String,
    pub sha256: String,
}

impl ArtifactHash {
    pub fn new(name: impl Into<String>, sha256: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            sha256: sha256.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileSpec {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing)]
    pub order: u8,
    pub host: String,
    pub user_agent_example: String,
    pub cookies: String,
    pub signing_scheme: String,
    pub auto_query_params: Vec<String>,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenSpec {
    pub id: String,
    pub name: String,
    pub stage: u8,
    pub stage_label: String,
    pub ty: String,
    pub encoding: String,
    pub produced_by: String,
    pub produced_by_endpoint: Option<String>,
    pub consumed_by: Vec<String>,
    pub example: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConstSpec {
    pub id: String,
    pub name: String,
    pub rust_path: String,
    pub value: String,
    pub ty: String,
    pub group: String,
    #[serde(default, skip_serializing)]
    pub module_path: String,
    pub ref_addr: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncodingSpec {
    pub id: String,
    pub name: String,
    pub rust_type: String,
    pub rule: String,
    pub example_input: String,
    pub example_wire: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestVector {
    pub inputs: BTreeMap<String, String>,
    pub outputs: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlgorithmSpec {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rust_name: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remarks: Option<String>,
    pub formula: String,
    pub constants: BTreeMap<String, String>,
    pub ref_addr: String,
    pub test_vector: TestVector,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowStep {
    pub order: u8,
    pub title: String,
    pub endpoint_id: Option<String>,
    pub detail: String,
    pub produces: Vec<String>,
}

impl WorkflowStep {
    /// Construct a workflow step referencing an endpoint.
    pub fn endpoint(
        order: u8,
        title: impl Into<String>,
        endpoint_id: impl Into<String>,
        detail: impl Into<String>,
        produces: &[&str],
    ) -> Self {
        Self {
            order,
            title: title.into(),
            endpoint_id: Some(endpoint_id.into()),
            detail: detail.into(),
            produces: produces.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    /// Construct a local / CDN workflow step without a single API endpoint.
    pub fn local(
        order: u8,
        title: impl Into<String>,
        detail: impl Into<String>,
        produces: &[&str],
    ) -> Self {
        Self {
            order,
            title: title.into(),
            endpoint_id: None,
            detail: detail.into(),
            produces: produces.iter().map(|s| (*s).to_owned()).collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowSpec {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub steps: Vec<WorkflowStep>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamLocation {
    FixedQuery,
    Query,
    Header,
    Form,
    JsonBody,
    RawBytes,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ValueSource {
    UserInput,
    Constant { value: String },
    ConstRef { const_id: String },
    Token { token_id: String },
    ProducedBy { endpoint_id: String, field: String },
    ComputedBy { algorithm_id: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParamSpec {
    pub name: String,
    pub location: ParamLocation,
    pub ty: String,
    pub encoding: String,
    pub required: bool,
    pub source: ValueSource,
    pub example: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WireExample {
    pub method: String,
    pub logical_url: String,
    pub full_url: String,
    pub headers: Vec<(String, String)>,
    pub body_content_type: Option<String>,
    pub body_preview: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndpointSpec {
    pub id: String,
    pub name: String,
    pub category: String,
    #[serde(default, skip_serializing)]
    pub module_path: String,
    pub status: String,
    pub method: String,
    pub profile: String,
    pub path: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remarks: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub returns: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub responses: Vec<ResponseCodeDoc>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub see_also: Vec<String>,
    pub ref_addr: String,
    pub source_bins: String,
    pub required_tokens: Vec<String>,
    pub params: Vec<ParamSpec>,
    pub response_fields: Vec<String>,
    pub response_schema: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_example: Option<serde_json::Value>,
    pub wire_example: Option<WireExample>,
    pub rust_snippet: Option<String>,
}
