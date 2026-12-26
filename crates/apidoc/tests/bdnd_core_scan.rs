//! Integration tests verifying zero-annotation AST scanning of `crates/bdnd-core` via `apidoc.toml`.

use apidoc::{
    ApidocConfig, ParamLocation, ValueSource, config::TypedStatusMode, generate_from_config,
    to_openapi, validate_spec,
};
use std::path::Path;

#[test]
fn test_auto_generated_bdnd_core_spec_complete_and_valid() {
    let config_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apidoc.toml");
    let cfg = ApidocConfig::load(&config_path).expect("load apidoc.toml");
    let spec = generate_from_config(&cfg).expect("generate spec from bdnd-core AST");

    let typed_eps: Vec<_> = spec
        .endpoints
        .iter()
        .filter(|e| e.status == "typed")
        .collect();

    assert_eq!(spec.profiles.len(), 8, "expected all 8 transport profiles");
    assert!(
        spec.tokens.len() >= 18,
        "expected >= 18 tokens, got {}",
        spec.tokens.len()
    );
    assert!(
        spec.constants.len() >= 90,
        "expected >= 90 constants/enums, got {}",
        spec.constants.len()
    );
    assert_eq!(spec.encodings.len(), 10, "expected all 10 encodings");
    assert!(
        spec.algorithms.len() >= 19,
        "expected >= 19 algorithms, got {}",
        spec.algorithms.len()
    );
    assert_eq!(spec.workflows.len(), 5, "expected all 5 workflows");
    assert!(
        typed_eps.len() >= 710,
        "expected >= 710 typed endpoints, got {}",
        typed_eps.len()
    );
    let cataloged_eps: Vec<_> = spec
        .endpoints
        .iter()
        .filter(|e| e.status != "typed")
        .collect();
    assert_eq!(
        cataloged_eps.len(),
        0,
        "expected 0 cataloged-only endpoints, got {}: {:?}",
        cataloged_eps.len(),
        cataloged_eps
            .iter()
            .map(|e| e.path.as_str())
            .collect::<Vec<_>>()
    );

    // Verify token provenance auto-synthesizes HTTP method + path + fixed query from real endpoints
    let priv_tok = spec
        .tokens
        .iter()
        .find(|t| t.id == "priviledge_id")
        .expect("priviledge_id token");
    assert_eq!(
        priv_tok.produced_by,
        "POST /rest/2.0/membership/priviledge?method=query&type=16 -> $.priviledge_list"
    );
    assert_eq!(
        priv_tok.produced_by_endpoint.as_deref(),
        Some("tickets.query_speedup_tickets")
    );

    let vip_tok = spec
        .tokens
        .iter()
        .find(|t| t.id == "vip")
        .expect("vip token");
    assert_eq!(vip_tok.ty, "VipType");
    assert_eq!(vip_tok.example, "0 (Normal), 1 (Vip), 2 (Svip)");
    assert_eq!(
        vip_tok.produced_by_endpoint.as_deref(),
        Some("tickets.membership_user_query")
    );

    let upload_tok = spec
        .tokens
        .iter()
        .find(|t| t.id == "uploadid")
        .expect("uploadid token");
    assert_eq!(upload_tok.produced_by, "POST /api/precreate -> $.uploadid");
    assert_eq!(
        upload_tok.produced_by_endpoint.as_deref(),
        Some("upload.precreate")
    );

    // Verify Rustdoc `# Formula`, `rust_name`, `ref_addr`, and live `#[cfg(test)]` vectors on every algorithm
    for algo in &spec.algorithms {
        assert!(!algo.formula.is_empty(), "empty formula on {}", algo.id);
        assert!(!algo.rust_name.is_empty(), "empty rust_name on {}", algo.id);
        assert!(!algo.ref_addr.is_empty(), "empty ref_addr on {}", algo.id);
        assert!(
            !algo.test_vector.inputs.is_empty(),
            "empty test vector inputs on {}",
            algo.id
        );
        assert!(
            !algo.test_vector.outputs.is_empty(),
            "empty test vector outputs on {}",
            algo.id
        );
        assert_eq!(
            algo.name.matches('`').count() % 2,
            0,
            "unclosed backtick in algorithm name for {}: {:?}",
            algo.id,
            algo.name
        );
    }

    let find_algo = |id: &str| {
        spec.algorithms
            .iter()
            .find(|a| a.id == id)
            .unwrap_or_else(|| panic!("missing algorithm {id}"))
    };
    assert!(
        find_algo("pcs_adv_sign").name.contains("2.0/pcs/adv"),
        "pcs_adv_sign name truncated: {}",
        find_algo("pcs_adv_sign").name
    );
    assert!(
        find_algo("psign").name.contains("d.pcs.baidu.com"),
        "psign name truncated: {}",
        find_algo("psign").name
    );
    assert!(
        find_algo("report_device_sign").name.contains("util.dll"),
        "report_device_sign name truncated: {}",
        find_algo("report_device_sign").name
    );

    // Verify Rustdoc `# Responses`, `# Example`, and `# See also` sections parse cleanly
    let qr_ep = typed_eps
        .iter()
        .find(|e| e.id == "auth.get_qr_code")
        .expect("auth.get_qr_code");
    assert_eq!(qr_ep.responses.len(), 1);
    assert_eq!(qr_ep.responses[0].code, "0");
    assert!(qr_ep.see_also.contains(&"UnicastPoll".to_owned()));
    assert!(
        qr_ep
            .rust_snippet
            .as_deref()
            .is_some_and(|s| s.contains("GetQrCode"))
    );

    // Verify automatic newtype encoding inference
    let list_ep = typed_eps
        .iter()
        .find(|e| e.id == "fs.list_dir")
        .expect("fs.list_dir");
    let dir_param = list_ep
        .params
        .iter()
        .find(|p| p.name == "dir")
        .expect("dir param");
    assert_eq!(dir_param.encoding, "remote_path");

    // Verify zero-annotation automatic producer inference
    let assert_produced_by = |ep_id: &str, param: &str, expected_ep: &str| {
        let ep = typed_eps
            .iter()
            .find(|e| e.id == ep_id)
            .unwrap_or_else(|| panic!("missing endpoint {ep_id}"));
        let pm = ep
            .params
            .iter()
            .find(|p| p.name == param)
            .unwrap_or_else(|| panic!("missing param {ep_id}.{param}"));
        match &pm.source {
            ValueSource::ProducedBy { endpoint_id, .. } => {
                assert_eq!(
                    endpoint_id, expected_ep,
                    "wrong producer for {ep_id}.{param}"
                );
            }
            other => {
                panic!("expected ProducedBy({expected_ep}) for {ep_id}.{param}, got {other:?}")
            }
        }
    };
    assert_produced_by("auth.unicast_poll", "channel_id", "auth.get_qr_code");
    assert_produced_by("fs.file_diff", "cursor", "fs.file_diff");
    assert!(
        spec.schemas.iter().any(|s| s.name == "PartCommitEntry"),
        "expected PartCommitEntry in spec.schemas"
    );
    assert_produced_by("share.verify", "vcode_str", "auth.get_captcha");
    assert_produced_by("share.task_query", "taskid", "share.transfer");
    assert_produced_by("share.cancel", "shareid_list", "share.set");
    assert_produced_by("cloud_dl.query_task", "task_ids", "cloud_dl.add_task");
    assert_produced_by("cloud_dl.manage_task", "task_id", "cloud_dl.add_task");

    // Verify per-endpoint `sign` algorithm attribution (and non-computed `sign` stays UserInput)
    let assert_computed_by = |ep_id: &str, param: &str, expected_algo: &str| {
        let ep = typed_eps
            .iter()
            .find(|e| e.id == ep_id)
            .unwrap_or_else(|| panic!("missing endpoint {ep_id}"));
        let pm = ep
            .params
            .iter()
            .find(|p| p.name == param)
            .unwrap_or_else(|| panic!("missing param {ep_id}.{param}"));
        match &pm.source {
            ValueSource::ComputedBy { algorithm_id } => {
                assert_eq!(
                    algorithm_id, expected_algo,
                    "wrong algorithm for {ep_id}.{param}"
                );
            }
            other => {
                panic!("expected ComputedBy({expected_algo}) for {ep_id}.{param}, got {other:?}")
            }
        }
    };
    assert_computed_by("tickets.third_ticket_create", "sign", "third_ticket_sign");
    assert_computed_by("config.xpan_fx_product", "sign", "xpan_fx_sign");
    assert_computed_by("media.video_wall_manage_start", "sign", "videowall_sign");
    assert_computed_by("dss.collaborative_push_report", "sign", "dss_collab_sign");
    assert_computed_by("config.report_device", "sign", "report_device_sign");
    assert_computed_by("auth.sapi_login", "sig", "sapi_sig");

    // Verify private helper inlining on channelpcsdk.dll endpoints
    let ch_cg = typed_eps
        .iter()
        .find(|e| e.id == "dss.channel_create_group")
        .expect("dss.channel_create_group");
    assert!(
        ch_cg
            .params
            .iter()
            .any(|p| p.name == "method" && p.example == "create_group")
    );
    assert!(
        ch_cg
            .params
            .iter()
            .any(|p| p.name == "appid" && p.example == "277867")
    );
    assert!(
        ch_cg
            .params
            .iter()
            .any(|p| p.name == "name" && p.example == "lsm")
    );

    // Verify extra_headers(&self) extraction as ParamLocation::Header
    let wiki_dir = typed_eps
        .iter()
        .find(|e| e.id == "knowledge.wiki_docs_dir")
        .expect("knowledge.wiki_docs_dir");
    assert!(
        wiki_dir
            .params
            .iter()
            .any(|p| p.name == "x-wiki-access" && p.location == ParamLocation::Header)
    );
    assert!(
        wiki_dir
            .wire_example
            .as_ref()
            .is_some_and(|w| w.headers.iter().any(|(k, _)| k == "x-wiki-access"))
    );
    let sd_size = typed_eps
        .iter()
        .find(|e| e.id == "share.dir_file_dir_size")
        .expect("share.dir_file_dir_size");
    let sd_sign = sd_size
        .params
        .iter()
        .find(|p| p.name == "sign")
        .expect("sign param");
    assert!(
        matches!(sd_sign.source, ValueSource::UserInput),
        "expected UserInput for share.dir_file_dir_size.sign, got {:?}",
        sd_sign.source
    );

    // Every typed endpoint must have a wire example, non-empty summary, documented params,
    // and a concrete response schema whose top-level properties are all documented.
    assert!(
        spec.schemas.len() >= 10,
        "expected >= 10 reusable request schemas, got {}",
        spec.schemas.len()
    );
    for token in &spec.tokens {
        assert!(
            !token.produced_by.is_empty(),
            "token `{}` is missing produced_by provenance",
            token.id
        );
    }
    for ep in &typed_eps {
        assert!(
            ep.wire_example.is_some(),
            "missing wire example on {}",
            ep.id
        );
        assert!(!ep.summary.is_empty(), "empty summary on {}", ep.id);
        assert!(!ep.responses.is_empty(), "empty responses on {}", ep.id);
        assert!(
            ep.rust_snippet.as_deref().is_some_and(|s| !s.is_empty()),
            "missing rust_snippet on {}",
            ep.id
        );
        for pm in &ep.params {
            assert!(
                !pm.description.is_empty(),
                "undocumented parameter `{}.{}`",
                ep.id,
                pm.name
            );
            assert!(
                !pm.description.starts_with("Fixed parameter (")
                    && !pm.description.starts_with("Request parameter ("),
                "generic fallback description on `{}.{}`: {}",
                ep.id,
                pm.name,
                pm.description
            );
        }
        let schema = ep
            .response_schema
            .as_ref()
            .unwrap_or_else(|| panic!("missing response_schema on {}", ep.id));
        assert_ne!(
            schema.get("title").and_then(|v| v.as_str()),
            Some("AnyValue"),
            "endpoint `{}` still uses opaque AnyValue response schema",
            ep.id
        );
        if let Some(props) = schema.get("properties").and_then(|v| v.as_object()) {
            for (field_name, field_schema) in props {
                assert!(
                    field_schema
                        .get("description")
                        .and_then(|v| v.as_str())
                        .is_some_and(|d| !d.is_empty()),
                    "undocumented response field `{}.{field_name}`",
                    ep.id
                );
            }
        }
    }

    // Verify JSON-body endpoints infer ParamLocation::JsonBody rather than Query
    for (ep_id, expected_field) in [
        ("config.ndocpc_click_report", "semclickid"),
        ("config.xpan_device_iot_config_query", "vendor_id"),
        ("fs.uni_search", "is_share"),
        ("enterprise.apaas_transcoding_start", "file_list"),
        ("enterprise.apaas_transcoding_files", "files"),
        ("enterprise.apaas_transcoding_process", "taskids"),
    ] {
        let ep = typed_eps
            .iter()
            .find(|e| e.id == ep_id)
            .unwrap_or_else(|| panic!("missing endpoint {ep_id}"));
        let pm = ep
            .params
            .iter()
            .find(|p| p.name == expected_field)
            .unwrap_or_else(|| panic!("missing param {ep_id}.{expected_field}"));
        assert_eq!(
            pm.location,
            ParamLocation::JsonBody,
            "expected JsonBody for {ep_id}.{expected_field}"
        );
    }

    // Verify OpenAPI 3.1.0 export is well-formed (including header params, binary responses, external servers)
    let openapi = to_openapi(&spec);
    assert_eq!(openapi["openapi"], "3.1.0");
    assert!(openapi["paths"].as_object().is_some_and(|p| p.len() >= 150));
    assert!(openapi["components"]["securitySchemes"]["bdussCookie"].is_object());
    let openapi_str = openapi.to_string();
    assert!(openapi_str.contains(r#""in":"header""#));
    assert!(openapi_str.contains(r#""application/octet-stream""#));
    assert!(openapi_str.contains("https://openapi.baidu.com"));

    // Verify category descriptions are populated from module //! doc comments
    assert!(!spec.category_meta.is_empty());
    for meta in &spec.category_meta {
        assert!(
            !meta.description.is_empty(),
            "category `{}` is missing description",
            meta.match_key
        );
    }
    let cat2 = spec
        .category_meta
        .iter()
        .find(|m| m.match_key == "2")
        .expect("category 2 meta");
    assert!(
        cat2.description.contains("Acceleration tickets"),
        "unexpected category 2 description: {}",
        cat2.description
    );
    let cat4 = spec
        .category_meta
        .iter()
        .find(|m| m.match_key == "4")
        .expect("category 4 meta");
    assert!(
        cat4.description.contains("Upload pipeline") && cat4.description.contains("locatedownload"),
        "expected combined upload+download description on category 4, got: {}",
        cat4.description
    );
    let tags = openapi["tags"].as_array().expect("openapi tags array");
    assert!(!tags.is_empty());
    for tag in tags {
        assert!(
            tag.get("description")
                .and_then(|v| v.as_str())
                .is_some_and(|d| !d.is_empty()),
            "openapi tag missing description: {tag}"
        );
    }

    // Verify show_typed_status switch: Auto hides when 100% typed, Always forces on, Never forces off
    assert!(
        !spec.show_typed_status,
        "expected show_typed_status == false under auto when 100% typed"
    );
    let mut cfg_always = cfg.clone();
    cfg_always.show_typed_status = TypedStatusMode::Always;
    assert!(
        generate_from_config(&cfg_always)
            .expect("always")
            .show_typed_status
    );
    let mut cfg_never = cfg.clone();
    cfg_never.show_typed_status = TypedStatusMode::Never;
    assert!(
        !generate_from_config(&cfg_never)
            .expect("never")
            .show_typed_status
    );

    // Verify computed signature examples are populated from test vectors
    let report_dev = typed_eps
        .iter()
        .find(|e| e.id == "config.report_device")
        .expect("config.report_device");
    let rd_sign = report_dev
        .params
        .iter()
        .find(|p| p.name == "sign")
        .expect("report_device.sign");
    assert_eq!(rd_sign.example, "4e2c95073adcbf2c21ac759865c32644af96a2eb");

    let sapi_login = typed_eps
        .iter()
        .find(|e| e.id == "auth.sapi_login")
        .expect("auth.sapi_login");
    let sapi_sig = sapi_login
        .params
        .iter()
        .find(|p| p.name == "sig")
        .expect("sapi_login.sig");
    assert_eq!(sapi_sig.example, "4653e0a3d340d4dfd45c3442fcf8d4d1");

    // Verify upload.precreate.block_list is a valid JSON array (not bare strings or "[...]")
    let precreate = typed_eps
        .iter()
        .find(|e| e.id == "upload.precreate")
        .expect("upload.precreate");
    let block_list = precreate
        .params
        .iter()
        .find(|p| p.name == "block_list")
        .expect("precreate.block_list");
    let parsed_bl: serde_json::Value =
        serde_json::from_str(&block_list.example).expect("valid JSON block_list");
    assert!(
        parsed_bl.is_array() && !parsed_bl.as_array().unwrap().is_empty(),
        "expected non-empty JSON array for upload.precreate.block_list, got {}",
        block_list.example
    );

    // Map enum type names to their real module path (from spec.constants)
    let enum_modules: std::collections::HashMap<&str, &str> = spec
        .constants
        .iter()
        .filter(|c| c.name.contains("::"))
        .filter_map(|c| {
            let (mod_path, _) = c.rust_path.rsplit_once("::")?;
            let (mod_path, _) = mod_path.rsplit_once("::")?;
            Some((c.ty.as_str(), mod_path))
        })
        .collect();

    // Verify wire examples, JSON body types, response_example, and rust_snippet quality across all endpoints
    for ep in &typed_eps {
        let is_binary = ep
            .response_schema
            .as_ref()
            .and_then(|s| s.get("title"))
            .and_then(|v| v.as_str())
            == Some("BinaryStreamResponse");
        if is_binary {
            assert!(
                ep.response_example.is_none(),
                "binary endpoint `{}` should not have JSON response_example",
                ep.id
            );
        } else {
            let resp_ex = ep.response_example.as_ref().unwrap_or_else(|| {
                panic!(
                    "non-binary endpoint `{}` is missing response_example",
                    ep.id
                )
            });
            if let Some(req_id) = resp_ex.get("request_id") {
                assert!(
                    !req_id.as_object().is_some_and(|m| m.is_empty()),
                    "endpoint `{}` has empty object request_id in response_example: {resp_ex}",
                    ep.id
                );
            }
        }

        if let Some(snippet) = &ep.rust_snippet {
            for line in snippet.lines() {
                if line.contains("\"\".into()") {
                    assert!(
                        line.trim_start().starts_with("cuid:"),
                        "placeholder empty string in rust_snippet for `{}`: {line}",
                        ep.id
                    );
                }
                if let Some(rest) = line.strip_prefix("use ")
                    && rest.contains("::types::")
                {
                    let syms = if let Some((_, braced)) = rest.split_once('{') {
                        braced
                            .trim_end_matches("};")
                            .split(',')
                            .map(str::trim)
                            .collect::<Vec<_>>()
                    } else if let Some((_, single)) = rest.rsplit_once("::") {
                        vec![single.trim_end_matches(';').trim()]
                    } else {
                        Vec::new()
                    };
                    for sym in syms {
                        if let Some(&real_mod) = enum_modules.get(sym) {
                            assert!(
                                real_mod.contains("::types"),
                                "endpoint `{}` imports enum `{sym}` from ::types instead of `{real_mod}`",
                                ep.id
                            );
                        }
                    }
                }
            }
            assert!(
                !snippet.contains("\\\""),
                "escaped quote in rust_snippet for `{}`: {snippet}",
                ep.id
            );
        }

        if let Some(wire) = &ep.wire_example {
            if let Some((_, qs)) = wire.logical_url.split_once('?') {
                for pair in qs.split('&') {
                    if let Some((k, v)) = pair.split_once('=')
                        && k != "callback"
                    {
                        assert!(
                            !v.is_empty(),
                            "empty query value `{k}=` in logical_url for `{}`: {}",
                            ep.id,
                            wire.logical_url
                        );
                    }
                }
            }
            if wire.body_content_type.as_deref() == Some("application/json")
                && let Some(body_str) = &wire.body_preview
            {
                let parsed: serde_json::Value =
                    serde_json::from_str(body_str).expect("valid JSON body_preview");
                if let Some(obj) = parsed.as_object() {
                    for pm in ep
                        .params
                        .iter()
                        .filter(|p| p.location == ParamLocation::JsonBody)
                    {
                        if let Some(val) = obj.get(&pm.name) {
                            let base_ty = pm
                                .ty
                                .strip_prefix("Option<")
                                .and_then(|s| s.strip_suffix('>'))
                                .unwrap_or(&pm.ty);
                            if base_ty == "bool" {
                                assert!(
                                    val.is_boolean(),
                                    "bool JSON field `{}.{}` serialized as {val}",
                                    ep.id,
                                    pm.name
                                );
                            } else if matches!(
                                base_ty,
                                "u8" | "u16"
                                    | "u32"
                                    | "u64"
                                    | "usize"
                                    | "i8"
                                    | "i16"
                                    | "i32"
                                    | "i64"
                                    | "isize"
                            ) {
                                assert!(
                                    val.is_number(),
                                    "int JSON field `{}.{}` serialized as {val}",
                                    ep.id,
                                    pm.name
                                );
                            } else if base_ty.starts_with("Vec<") {
                                assert!(
                                    val.is_array(),
                                    "Vec JSON field `{}.{}` serialized as {val}",
                                    ep.id,
                                    pm.name
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    validate_spec(&spec);
}
