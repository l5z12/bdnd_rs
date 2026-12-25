//! OpenAPI 3.1.0 exporter built directly from a [`ProtocolSpec`].

use crate::spec::{EndpointSpec, ParamLocation, ProtocolSpec};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Convert a [`ProtocolSpec`] into a valid OpenAPI 3.1.0 document.
pub fn to_openapi(spec: &ProtocolSpec) -> Value {
    let mut servers = Vec::new();
    let mut seen_hosts = BTreeSet::new();
    for profile in &spec.profiles {
        if seen_hosts.insert(profile.host.clone()) {
            servers.push(json!({
                "url": profile.host,
                "description": format!("{} ({})", profile.name, profile.id),
            }));
        }
    }

    let mut components_schemas = Map::new();
    for ty_schema in &spec.schemas {
        components_schemas.insert(ty_schema.name.clone(), sanitize_schema(&ty_schema.schema));
    }
    let default_host = servers
        .first()
        .and_then(|s| s.get("url"))
        .and_then(Value::as_str)
        .unwrap_or("https://pan.baidu.com");

    let mut paths: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    let mut tags_seen = BTreeSet::new();
    let mut tags = Vec::new();

    for ep in &spec.endpoints {
        if tags_seen.insert(ep.category.clone()) {
            let mut tag = json!({ "name": ep.category });
            if let Some(desc) = find_category_description(spec, &ep.category)
                && let Some(obj) = tag.as_object_mut()
            {
                obj.insert("description".into(), Value::String(desc.to_owned()));
            }
            tags.push(tag);
        }

        let (raw_path, url_server) = split_host_and_path(&ep.path);
        let clean_path = raw_path.split('?').next().unwrap_or(&raw_path).to_owned();
        if !clean_path.starts_with('/') {
            continue;
        }
        let op_server = url_server.or_else(|| {
            let wire = ep.wire_example.as_ref()?;
            let (_, origin) = split_host_and_path(&wire.logical_url);
            origin.filter(|o| o != default_host)
        });

        let http_method = normalize_http_method(&ep.method);
        let op = build_operation(ep, op_server.as_deref(), &mut components_schemas);

        let path_item = paths.entry(clean_path).or_default();
        if let Some(existing) = path_item.get_mut(http_method) {
            if let Some(obj) = existing.as_object_mut() {
                let extra = obj
                    .entry("x-multiplexed-operations")
                    .or_insert_with(|| Value::Array(Vec::new()));
                if let Some(arr) = extra.as_array_mut() {
                    arr.push(op);
                }
            }
        } else {
            path_item.insert(http_method.to_owned(), op);
        }
    }

    let mut paths_obj = Map::new();
    for (k, v) in paths {
        paths_obj.insert(k, Value::Object(v));
    }

    let security_schemes = extract_security_schemes(spec);

    json!({
        "openapi": "3.1.0",
        "info": {
            "title": spec.title,
            "version": if spec.client_version.is_empty() { "0.1.0" } else { &spec.client_version },
            "description": format!(
                "Generated from {} ({} endpoints: {} typed, {} cataloged).",
                if spec.crate_name.is_empty() { &spec.brand } else { &spec.crate_name },
                spec.endpoints.len(),
                spec.endpoints.iter().filter(|e| e.status == "typed").count(),
                spec.endpoints.iter().filter(|e| e.status != "typed").count(),
            ),
        },
        "servers": servers,
        "tags": tags,
        "paths": Value::Object(paths_obj),
        "components": {
            "securitySchemes": security_schemes,
            "schemas": Value::Object(components_schemas),
        },
    })
}

fn extract_security_schemes(spec: &ProtocolSpec) -> Value {
    let mut cookies = BTreeMap::<String, BTreeSet<String>>::new();
    for profile in &spec.profiles {
        let raw = profile.cookies.trim();
        if raw.is_empty() || raw.eq_ignore_ascii_case("none") {
            continue;
        }
        let body = raw.strip_prefix("Cookie:").unwrap_or(raw);
        for part in body.split(';') {
            let Some((name, _)) = part.split_once('=') else {
                continue;
            };
            let cookie_name = name.trim();
            if cookie_name.is_empty() {
                continue;
            }
            cookies
                .entry(cookie_name.to_owned())
                .or_default()
                .insert(profile.id.clone());
        }
    }
    let mut schemes = Map::new();
    for (cookie_name, prof_ids) in cookies {
        let key = format!(
            "{}Cookie",
            cookie_name.to_ascii_lowercase().replace('-', "_")
        );
        let prof_list = prof_ids.into_iter().collect::<Vec<_>>().join(", ");
        schemes.insert(
            key,
            json!({
                "type": "apiKey",
                "in": "cookie",
                "name": cookie_name,
                "description": format!("Session cookie attached by transport profile(s): {prof_list}."),
            }),
        );
    }
    Value::Object(schemes)
}

fn find_category_description<'a>(spec: &'a ProtocolSpec, category: &str) -> Option<&'a str> {
    let (num_prefix, clean_name) = if let Some((prefix, rest)) = category.split_once('.')
        && !prefix.is_empty()
        && prefix.bytes().all(|b| b.is_ascii_digit())
    {
        (Some(prefix), rest.trim().replace('`', ""))
    } else {
        (None, category.replace('`', ""))
    };
    spec.category_meta
        .iter()
        .find(|m| {
            (num_prefix.is_some() && num_prefix == Some(m.match_key.as_str()))
                || m.match_key == category
                || m.match_key == clean_name
        })
        .map(|m| m.description.as_str())
        .filter(|d| !d.is_empty())
}

fn build_operation(
    ep: &EndpointSpec,
    url_server: Option<&str>,
    components_schemas: &mut Map<String, Value>,
) -> Value {
    let mut parameters = Vec::new();
    let mut form_props = Map::new();
    let mut form_required = Vec::new();
    let mut json_props = Map::new();
    let mut json_required = Vec::new();
    let mut has_raw_bytes = false;
    let mut whole_json_schema: Option<Value> = None;

    for param in &ep.params {
        match param.location {
            ParamLocation::FixedQuery | ParamLocation::Query => {
                let mut schema = param_json_schema(&param.ty, &param.encoding);
                if param.location == ParamLocation::FixedQuery
                    && !param.example.is_empty()
                    && let Some(obj) = schema.as_object_mut()
                {
                    obj.insert("const".into(), Value::String(param.example.clone()));
                }
                let mut p_obj = json!({
                    "name": param.name,
                    "in": "query",
                    "required": param.required,
                    "description": param.description,
                    "schema": schema,
                });
                if !param.example.is_empty()
                    && let Some(map) = p_obj.as_object_mut()
                {
                    map.insert("example".into(), Value::String(param.example.clone()));
                }
                parameters.push(p_obj);
            }
            ParamLocation::Header => {
                let mut p_obj = json!({
                    "name": param.name,
                    "in": "header",
                    "required": param.required,
                    "description": param.description,
                    "schema": param_json_schema(&param.ty, &param.encoding),
                });
                if !param.example.is_empty()
                    && let Some(map) = p_obj.as_object_mut()
                {
                    map.insert("example".into(), Value::String(param.example.clone()));
                }
                parameters.push(p_obj);
            }
            ParamLocation::Form => {
                let mut schema = param_json_schema(&param.ty, &param.encoding);
                if let Some(obj) = schema.as_object_mut() {
                    if !param.description.is_empty() {
                        obj.insert(
                            "description".into(),
                            Value::String(param.description.clone()),
                        );
                    }
                    if !param.example.is_empty() {
                        obj.insert("example".into(), Value::String(param.example.clone()));
                    }
                }
                form_props.insert(param.name.clone(), schema);
                if param.required {
                    form_required.push(Value::String(param.name.clone()));
                }
            }
            ParamLocation::JsonBody => {
                if param.ty.contains("serde_json::Value") {
                    whole_json_schema = Some(json!({
                        "type": "object",
                        "description": param.description,
                    }));
                } else {
                    let mut schema = param_json_schema(&param.ty, &param.encoding);
                    if let Some(obj) = schema.as_object_mut() {
                        if !param.description.is_empty() {
                            obj.insert(
                                "description".into(),
                                Value::String(param.description.clone()),
                            );
                        }
                        if !param.example.is_empty() {
                            obj.insert("example".into(), Value::String(param.example.clone()));
                        }
                    }
                    json_props.insert(param.name.clone(), schema);
                    if param.required {
                        json_required.push(Value::String(param.name.clone()));
                    }
                }
            }
            ParamLocation::RawBytes => {
                has_raw_bytes = true;
            }
        }
    }

    let request_body = if has_raw_bytes {
        Some(json!({
            "required": true,
            "content": {
                "application/octet-stream": {
                    "schema": { "type": "string", "format": "binary" }
                }
            }
        }))
    } else if !form_props.is_empty() {
        let mut schema = json!({
            "type": "object",
            "properties": Value::Object(form_props),
        });
        if !form_required.is_empty()
            && let Some(obj) = schema.as_object_mut()
        {
            obj.insert("required".into(), Value::Array(form_required));
        }
        Some(json!({
            "required": true,
            "content": {
                "application/x-www-form-urlencoded": { "schema": schema }
            }
        }))
    } else if let Some(whole) = whole_json_schema {
        Some(json!({
            "required": true,
            "content": { "application/json": { "schema": whole } }
        }))
    } else if !json_props.is_empty() {
        let mut schema = json!({
            "type": "object",
            "properties": Value::Object(json_props),
        });
        if !json_required.is_empty()
            && let Some(obj) = schema.as_object_mut()
        {
            obj.insert("required".into(), Value::Array(json_required));
        }
        Some(json!({
            "required": true,
            "content": { "application/json": { "schema": schema } }
        }))
    } else {
        None
    };

    let response_schema = if let Some(raw_schema) = &ep.response_schema {
        let cleaned = sanitize_schema(raw_schema);
        if let Some(title) = cleaned.get("title").and_then(Value::as_str)
            && cleaned.get("properties").is_some()
        {
            components_schemas
                .entry(title.to_owned())
                .or_insert_with(|| cleaned.clone());
            json!({ "$ref": format!("#/components/schemas/{title}") })
        } else {
            cleaned
        }
    } else if !ep.response_fields.is_empty() {
        let mut props = Map::new();
        for f in &ep.response_fields {
            props.insert(f.clone(), json!({}));
        }
        json!({ "type": "object", "properties": Value::Object(props) })
    } else {
        json!({ "type": "object" })
    };

    let is_binary_response = ep
        .response_schema
        .as_ref()
        .and_then(|s| s.get("title"))
        .and_then(Value::as_str)
        == Some("BinaryStreamResponse");
    let mut json_media = json!({ "schema": response_schema });
    if let Some(example) = &ep.response_example
        && let Some(obj) = json_media.as_object_mut()
    {
        obj.insert("example".into(), example.clone());
    }
    let response_content = if is_binary_response {
        json!({
            "application/octet-stream": {
                "schema": { "type": "string", "format": "binary" }
            },
            "application/json": json_media
        })
    } else {
        json!({
            "application/json": json_media
        })
    };

    let mut op = Map::new();
    op.insert("operationId".into(), Value::String(ep.id.clone()));
    op.insert("summary".into(), Value::String(ep.summary.clone()));
    if let Some(remarks) = &ep.remarks {
        op.insert("description".into(), Value::String(remarks.clone()));
    }
    op.insert("tags".into(), json!([ep.category]));
    op.insert("parameters".into(), Value::Array(parameters));
    if let Some(body) = request_body {
        op.insert("requestBody".into(), body);
    }
    let resp_desc = ep
        .returns
        .clone()
        .or_else(|| {
            ep.responses
                .first()
                .map(|r| format!("{}: {}", r.code, r.description))
        })
        .unwrap_or_else(|| "API response payload".to_owned());
    op.insert(
        "responses".into(),
        json!({
            "200": {
                "description": resp_desc,
                "content": response_content
            }
        }),
    );
    if !ep.responses.is_empty() {
        op.insert("x-responses".into(), json!(ep.responses));
    }
    op.insert("x-status".into(), Value::String(ep.status.clone()));
    op.insert("x-profile".into(), Value::String(ep.profile.clone()));
    if !ep.ref_addr.is_empty() {
        op.insert("x-binary-ref".into(), Value::String(ep.ref_addr.clone()));
    }
    if !ep.required_tokens.is_empty() {
        op.insert("x-required-tokens".into(), json!(ep.required_tokens));
    }
    if let Some(srv) = url_server {
        op.insert("servers".into(), json!([{ "url": srv }]));
    }
    Value::Object(op)
}

fn split_host_and_path(ep_path: &str) -> (String, Option<String>) {
    if let Some(rest) = ep_path
        .strip_prefix("https://")
        .or_else(|| ep_path.strip_prefix("http://"))
    {
        let scheme = if ep_path.starts_with("https://") {
            "https://"
        } else {
            "http://"
        };
        if let Some(idx) = rest.find('/') {
            let host = format!("{scheme}{}", &rest[..idx]);
            return (rest[idx..].to_owned(), Some(host));
        }
        return ("/".to_owned(), Some(ep_path.to_owned()));
    }
    (ep_path.to_owned(), None)
}

fn normalize_http_method(method: &str) -> &'static str {
    let upper = method.trim().to_ascii_uppercase();
    if upper.starts_with("POST") {
        "post"
    } else if upper.starts_with("PUT") {
        "put"
    } else if upper.starts_with("DELETE") {
        "delete"
    } else if upper.starts_with("PATCH") {
        "patch"
    } else if upper.starts_with("HEAD") {
        "head"
    } else {
        "get"
    }
}

fn param_json_schema(rust_type: &str, encoding: &str) -> Value {
    let inner = rust_type
        .strip_prefix("Option<")
        .and_then(|s| s.strip_suffix('>'))
        .unwrap_or(rust_type)
        .trim();
    match inner {
        "u8" | "u16" | "u32" | "u64" | "i32" | "i64" | "usize" => json!({ "type": "integer" }),
        "bool" => json!({ "type": "boolean" }),
        "f32" | "f64" => json!({ "type": "number" }),
        s if s.starts_with("Vec<") && encoding == "json_body" => json!({ "type": "array" }),
        _ => json!({ "type": "string" }),
    }
}

fn sanitize_schema(val: &Value) -> Value {
    match val {
        Value::Object(map) => {
            let mut out = Map::new();
            for (k, v) in map {
                if k == "$schema" {
                    continue;
                }
                if k == "$ref"
                    && let Some(s) = v.as_str()
                    && let Some(name) = s.strip_prefix("#/definitions/")
                {
                    out.insert(
                        k.clone(),
                        Value::String(format!("#/components/schemas/{name}")),
                    );
                    continue;
                }
                if k == "definitions" {
                    continue;
                }
                out.insert(k.clone(), sanitize_schema(v));
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(sanitize_schema).collect()),
        other => other.clone(),
    }
}
