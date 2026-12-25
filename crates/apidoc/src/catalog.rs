//! Generic Markdown endpoint catalog table merger (`ENDPOINTS_CATALOG.md` -> [`ProtocolSpec`]).
//!
//! Merges supplemental Markdown tables (columns: `Endpoint | Method | Variables | Response | Source`)
//! into a [`ProtocolSpec`], skipping any endpoint already covered by a typed Rust implementation
//! and automatically resolving parameter descriptions, constant references, tokens, and encodings
//! from the spec already discovered from the Rust crate.

use crate::spec::{EndpointSpec, ParamLocation, ParamSpec, ProtocolSpec, ValueSource};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

/// Merge supplemental cataloged endpoints from a Markdown file into `spec`.
pub fn merge_catalog_markdown(spec: &mut ProtocolSpec, path: &Path) {
    let Ok(content) = fs::read_to_string(path) else {
        return;
    };

    let existing_keys: HashSet<String> = spec
        .endpoints
        .iter()
        .flat_map(typed_endpoint_match_keys)
        .collect();
    let mut seen_keys = existing_keys;

    // Build reusable knowledge maps purely from what was already discovered from the Rust crate.
    let known_param_docs = collect_typed_param_docs(spec);
    let const_by_value = collect_const_value_map(spec);
    let token_ids: HashSet<String> = spec.tokens.iter().map(|t| t.id.clone()).collect();
    let profile_hosts: Vec<(String, String)> = spec
        .profiles
        .iter()
        .map(|p| (p.id.clone(), p.host.clone()))
        .collect();
    let profile_tokens = collect_profile_default_tokens(spec);

    let mut current_category = String::new();
    let mut seq = 0usize;

    for line in content.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            if !heading.starts_with("Common ")
                && !heading.starts_with("Category ")
                && !heading.starts_with("Excluded ")
            {
                heading.trim().clone_into(&mut current_category);
            } else {
                current_category.clear();
            }
            continue;
        }
        if current_category.is_empty() || !line.starts_with("| `") {
            continue;
        }
        let cols = split_md_row(line);
        if cols.len() < 5 {
            continue;
        }

        let raw_path = cols[0].trim().trim_matches('`').to_owned();
        let method = cols[1].trim();
        let vars_cell = cols[2].trim();
        let resp_cell = cols[3].trim();
        let source_cell = cols[4].trim().trim_matches('`').to_owned();

        let key = canonical_key(&raw_path);
        if !seen_keys.insert(key) {
            continue;
        }
        seq += 1;

        let params = parse_catalog_params(
            vars_cell,
            &known_param_docs,
            &const_by_value,
            &token_ids,
            &spec.var_aliases,
        );
        let (response_fields, resp_prose) = parse_catalog_response(resp_cell);
        let profile = infer_profile(&raw_path, &source_cell, &profile_hosts);
        let required_tokens = infer_catalog_required_tokens(&profile, &params, &profile_tokens);
        let clean_method = if method == "-" || method == "\u{2014}" {
            "GET".to_owned()
        } else {
            method.replace("\\|", "|")
        };
        let summary = build_catalog_summary(
            &raw_path,
            &current_category,
            resp_prose.as_deref(),
            &response_fields,
            &source_cell,
        );

        spec.endpoints.push(EndpointSpec {
            id: format!("cat.{seq}"),
            name: raw_path.clone(),
            category: current_category.clone(),
            module_path: String::new(),
            status: "cataloged".to_owned(),
            method: clean_method,
            profile,
            path: raw_path,
            summary,
            remarks: None,
            returns: None,
            responses: Vec::new(),
            see_also: Vec::new(),
            ref_addr: source_cell.clone(),
            source_bins: source_cell,
            required_tokens,
            params,
            response_fields,
            response_schema: None,
            response_example: None,
            wire_example: None,
            rust_snippet: None,
        });
    }
}

/// Collect parameter descriptions & encodings learned from the crate's typed endpoints & tokens.
struct LearnedParamInfo {
    description: String,
    encoding: String,
    ty: String,
}

fn collect_typed_param_docs(spec: &ProtocolSpec) -> HashMap<String, LearnedParamInfo> {
    let mut map: HashMap<String, LearnedParamInfo> = HashMap::new();
    for tok in &spec.tokens {
        if !tok.description.is_empty() {
            map.entry(tok.id.clone())
                .or_insert_with(|| LearnedParamInfo {
                    description: tok.description.clone(),
                    encoding: tok.encoding.clone(),
                    ty: tok.ty.clone(),
                });
        }
    }
    for ep in &spec.endpoints {
        for p in &ep.params {
            if p.description.is_empty() {
                continue;
            }
            if p.location == ParamLocation::FixedQuery && !p.example.is_empty() {
                let exact_key = format!("{}={}", p.name, p.example);
                map.entry(exact_key).or_insert_with(|| LearnedParamInfo {
                    description: p.description.clone(),
                    encoding: p.encoding.clone(),
                    ty: p.ty.clone(),
                });
            }
            map.entry(p.name.clone())
                .or_insert_with(|| LearnedParamInfo {
                    description: p.description.clone(),
                    encoding: p.encoding.clone(),
                    ty: p.ty.clone(),
                });
        }
    }
    map
}

fn collect_const_value_map(spec: &ProtocolSpec) -> HashMap<(String, String), String> {
    let mut out = HashMap::new();
    for c in &spec.constants {
        if c.ty == "AppId" {
            out.insert(("app_id".into(), c.value.clone()), c.id.clone());
            out.insert(("appid".into(), c.value.clone()), c.id.clone());
            out.insert(("tkappid".into(), c.value.clone()), c.id.clone());
        } else if c.ty == "PrivilegeType" {
            out.insert(("type".into(), c.value.clone()), c.id.clone());
        }
    }
    out
}

fn collect_profile_default_tokens(spec: &ProtocolSpec) -> HashMap<String, Vec<String>> {
    let mut map = HashMap::new();
    for ep in &spec.endpoints {
        if ep.status == "typed" && !map.contains_key(&ep.profile) {
            // Intersect or take profile placeholders directly from ProfileSpec
        }
    }
    let token_ids: HashSet<&str> = spec.tokens.iter().map(|t| t.id.as_str()).collect();
    for prof in &spec.profiles {
        let mut toks = Vec::new();
        for text in std::iter::once(&prof.cookies).chain(prof.auto_query_params.iter()) {
            let mut rest = text.as_str();
            while let Some(open) = rest.find('<') {
                let after = &rest[open + 1..];
                let Some(close) = after.find('>') else {
                    break;
                };
                let name = &after[..close];
                if token_ids.contains(name) && !toks.contains(&name.to_owned()) {
                    toks.push(name.to_owned());
                }
                rest = &after[close + 1..];
            }
        }
        // Signing schemes using desktop_rand / kernel_rand also require sign_key
        if (prof.signing_scheme.contains("Rand")
            || prof.auto_query_params.iter().any(|p| p.contains("rand")))
            && token_ids.contains("sign_key")
            && !toks.contains(&"sign_key".to_owned())
        {
            toks.push("sign_key".to_owned());
        }
        map.insert(prof.id.clone(), toks);
    }
    map
}

fn is_valid_param_name(name: &str) -> bool {
    if name.is_empty()
        || name.contains(' ')
        || name.contains('/')
        || name.contains('?')
        || name.contains(':')
        || name.starts_with("0x")
        || name.ends_with(".dll")
        || name.ends_with(".exe")
        || name.ends_with(".asar")
    {
        return false;
    }
    name.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

fn is_valid_response_field(item: &str) -> bool {
    if item.is_empty()
        || item.contains(' ')
        || item.contains('/')
        || item.contains('@')
        || item.starts_with("0x")
        || item.ends_with(".dll")
        || item.ends_with(".exe")
        || item.ends_with(".asar")
    {
        return false;
    }
    item.chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && item.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '[' | ']' | '{' | '}' | ',')
        })
}

fn parse_catalog_params(
    vars_cell: &str,
    known_docs: &HashMap<String, LearnedParamInfo>,
    const_by_value: &HashMap<(String, String), String>,
    token_ids: &HashSet<String>,
    var_aliases: &std::collections::BTreeMap<String, String>,
) -> Vec<ParamSpec> {
    if vars_cell == "-" || vars_cell == "\u{2014}" || vars_cell.is_empty() {
        return Vec::new();
    }
    let mut params = Vec::new();
    let mut seen = HashSet::new();
    for item in parse_backtick_items(vars_cell) {
        let (name, default_val) = match item.split_once('=') {
            Some((k, v)) => (k.trim().to_owned(), Some(v.trim().to_owned())),
            None => (item, None),
        };
        if !is_valid_param_name(&name) || !seen.insert(name.clone()) {
            continue;
        }

        let canonical = var_aliases
            .get(&name)
            .map(String::as_str)
            .unwrap_or(name.as_str());

        let (source, example) = match default_val {
            Some(ref val) => {
                let src = const_by_value
                    .get(&(name.clone(), val.clone()))
                    .map(|cid| ValueSource::ConstRef {
                        const_id: cid.clone(),
                    })
                    .unwrap_or_else(|| ValueSource::Constant { value: val.clone() });
                (src, val.clone())
            }
            None => {
                let src = if token_ids.contains(&name) {
                    ValueSource::Token {
                        token_id: name.clone(),
                    }
                } else if token_ids.contains(canonical) {
                    ValueSource::Token {
                        token_id: canonical.to_owned(),
                    }
                } else {
                    ValueSource::UserInput
                };
                (src, String::new())
            }
        };

        let exact_key = default_val.as_deref().map(|v| format!("{name}={v}"));
        let learned = exact_key
            .as_deref()
            .and_then(|k| known_docs.get(k))
            .or_else(|| known_docs.get(&name))
            .or_else(|| known_docs.get(canonical));

        let encoding = learned
            .map(|l| l.encoding.clone())
            .filter(|e| !e.is_empty() && e != "plain")
            .unwrap_or_else(|| infer_catalog_encoding(&name).to_owned());

        let description = learned
            .map(|l| l.description.clone())
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| {
                if name == "method" && !example.is_empty() {
                    format!("Fixed RPC method discriminator (`method={example}`).")
                } else if name == "scene" && !example.is_empty() {
                    format!("Fixed invocation scene (`scene={example}`).")
                } else {
                    String::new()
                }
            });

        let ty = learned
            .map(|l| l.ty.clone())
            .filter(|t| !t.is_empty() && t != "str")
            .unwrap_or_else(|| "String".to_owned());

        params.push(ParamSpec {
            name,
            location: ParamLocation::Query,
            ty,
            encoding,
            required: false,
            source,
            example,
            description,
        });
    }
    params
}

fn infer_catalog_required_tokens(
    profile: &str,
    params: &[ParamSpec],
    profile_tokens: &HashMap<String, Vec<String>>,
) -> Vec<String> {
    let mut tokens = profile_tokens.get(profile).cloned().unwrap_or_default();
    for p in params {
        if let ValueSource::Token { ref token_id } = p.source
            && !tokens.contains(token_id)
        {
            tokens.push(token_id.clone());
        }
    }
    tokens
}

fn infer_catalog_encoding(name: &str) -> &'static str {
    if name.contains("path") || name == "dir" {
        "remote_path"
    } else if name.contains("md5") {
        "hex_md5_lower"
    } else if name.contains("list") || name == "fields" || name == "target" {
        "json_in_form"
    } else {
        "plain"
    }
}

fn parse_catalog_response(resp_cell: &str) -> (Vec<String>, Option<String>) {
    if resp_cell == "-" || resp_cell == "\u{2014}" || resp_cell.is_empty() {
        return (Vec::new(), None);
    }
    let clean_cell = resp_cell.replace("\\|", "|");
    let fields: Vec<String> = parse_backtick_items(&clean_cell)
        .into_iter()
        .filter(|item| is_valid_response_field(item))
        .collect();

    let mut outside = String::new();
    let mut in_bt = false;
    for ch in clean_cell.chars() {
        if ch == '`' {
            in_bt = !in_bt;
        } else if !in_bt {
            outside.push(ch);
        }
    }
    let prose_check = outside.replace([',', '(', ')'], " ").trim().to_owned();
    let has_prose = prose_check.chars().any(|c| c.is_ascii_alphabetic());

    let prose = if has_prose { Some(clean_cell) } else { None };
    (fields, prose)
}

fn build_catalog_summary(
    raw_path: &str,
    category: &str,
    resp_prose: Option<&str>,
    response_fields: &[String],
    source_cell: &str,
) -> String {
    if let Some(prose) = resp_prose {
        return prose.to_owned();
    }
    let clean_cat = category
        .split_once(". ")
        .map_or(category, |(_, rest)| rest)
        .replace('`', "");
    if !response_fields.is_empty() {
        let preview: Vec<String> = response_fields
            .iter()
            .take(4)
            .map(|f| format!("`{f}`"))
            .collect();
        return format!(
            "{clean_cat} endpoint returning {} (extracted from `{source_cell}`).",
            preview.join(", ")
        );
    }
    let endpoint_hint = raw_path
        .split('?')
        .next()
        .unwrap_or(raw_path)
        .rsplit('/')
        .take(2)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("/");
    format!("{clean_cat} endpoint (`{endpoint_hint}`, extracted from `{source_cell}`).")
}

fn infer_profile(ep_path: &str, src: &str, profile_hosts: &[(String, String)]) -> String {
    let has = |id: &str| profile_hosts.iter().any(|(pid, _)| pid == id);
    if has("passport")
        && (ep_path.contains("passport.baidu.com")
            || ep_path.starts_with("/v2/api/")
            || ep_path.starts_with("/v3/login/")
            || ep_path.starts_with("/v3/security/")
            || ep_path.starts_with("/v3/api/")
            || src.contains("logonbd.dll"))
    {
        return "passport".into();
    }
    if has("dss-push") && ep_path.starts_with("/rest/2.0/dss/") {
        return "dss-push".into();
    }
    if ep_path.starts_with("/rest/2.0/pcs/")
        || ep_path.starts_with("/pcs/")
        || ep_path.contains("d.pcs.baidu.com")
    {
        if ep_path.contains("superfile2") && has("bnusdk-pcs") {
            return "bnusdk-pcs".into();
        }
        if has("pcs-kernel") {
            return "pcs-kernel".into();
        }
    }
    if has("external")
        && (ep_path.starts_with("http://")
            || (ep_path.starts_with("https://")
                && !profile_hosts
                    .iter()
                    .any(|(pid, host)| pid != "external" && ep_path.starts_with(host.as_str()))))
    {
        return "external".into();
    }
    if has("bnusdk-pan") && src.contains("bnusdk.dll") && !src.contains("core.asar") {
        return "bnusdk-pan".into();
    }
    profile_hosts
        .first()
        .map(|(id, _)| id.clone())
        .unwrap_or_default()
}

fn canonical_key(ep: &str) -> String {
    let stripped = if let Some(rest) = ep
        .strip_prefix("https://")
        .or_else(|| ep.strip_prefix("http://"))
    {
        rest.find('/').map_or(ep, |idx| &rest[idx..])
    } else {
        ep
    };
    stripped.trim_end_matches('/').to_owned()
}

fn typed_endpoint_match_keys(ep: &EndpointSpec) -> Vec<String> {
    let base = ep.path.trim_end_matches('/').to_owned();
    let mut keys = vec![base.clone()];

    if let Some(ref wire) = ep.wire_example {
        let logical_base = wire.logical_url.split('?').next().unwrap_or("");
        let trimmed = logical_base.trim_end_matches('/');
        if !trimmed.is_empty() {
            keys.push(trimmed.to_owned());
            let canonical_logical = canonical_key(trimmed);
            if canonical_logical != trimmed {
                keys.push(canonical_logical);
            }
        }
    }

    for fixed_key in ["method", "a"] {
        for p in ep.params.iter().filter(|p| p.name == fixed_key) {
            if p.location == ParamLocation::FixedQuery
                && let ValueSource::Constant { value } = &p.source
            {
                keys.push(format!("{base}?{fixed_key}={value}"));
            }
            if p.location == ParamLocation::Query {
                let needle = format!("`{fixed_key}=");
                let mut rest = p.description.as_str();
                while let Some(pos) = rest.find(&needle) {
                    let after = &rest[pos + needle.len()..];
                    if let Some(end) = after.find('`') {
                        let val = after[..end].trim();
                        if !val.is_empty()
                            && val
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                        {
                            keys.push(format!("{base}?{fixed_key}={val}"));
                        }
                        rest = &after[end + 1..];
                    } else {
                        break;
                    }
                }
            }
        }
    }

    if ep.params.iter().any(|p| p.name == "opera") {
        for op in ["copy", "delete", "move", "rename"] {
            keys.push(format!("{base}?opera={op}"));
        }
    }

    if base == "/pcs/file" {
        keys.push("/pcs/file?method=download".to_owned());
    }

    keys
}

fn parse_backtick_items(cell: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = cell.chars();
    while let Some(ch) = chars.next() {
        if ch == '`' {
            let mut item = String::new();
            for inner in chars.by_ref() {
                if inner == '`' {
                    break;
                }
                item.push(inner);
            }
            let trimmed = item.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_owned());
            }
        }
    }
    out
}

fn split_md_row(line: &str) -> Vec<String> {
    let trimmed = line.trim().trim_start_matches('|').trim_end_matches('|');
    let mut cols = Vec::new();
    let mut cur = String::new();
    let mut chars = trimmed.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' && chars.peek() == Some(&'|') {
            cur.push('|');
            chars.next();
        } else if ch == '|' {
            cols.push(cur.trim().to_owned());
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    cols.push(cur.trim().to_owned());
    cols
}
