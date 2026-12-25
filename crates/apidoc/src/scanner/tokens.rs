//! Automatic discovery of Stage 0–4 session, device, and operation-scoped tokens directly
//! from `ClientConfig`, `session::*` structs, profile `<placeholder>` templates, and endpoint
//! response/request structs - zero `#[derive(ApiTokens)]` required.

use crate::docparse::parse_doc_comment;
use crate::scanner::ast_util::{extract_doc_string, type_to_clean_string, unwrap_option_type};
use crate::scanner::constants::DiscoveredConstants;
use crate::scanner::index::CrateIndex;
use crate::scanner::profiles::DiscoveredProfiles;
use crate::spec::{AlgorithmSpec, EndpointSpec, TokenSpec};
use std::collections::HashSet;
use syn::Fields;

/// Discover all protocol lifecycle tokens (Stages 0–4) from AST structures and profiles.
pub fn extract_tokens(
    index: &CrateIndex,
    _consts: &DiscoveredConstants,
    profiles: &DiscoveredProfiles,
    algos: &[AlgorithmSpec],
    _endpoints: &[EndpointSpec],
) -> Vec<TokenSpec> {
    let mut tokens: Vec<TokenSpec> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    let algo_ids: HashSet<String> = algos.iter().map(|a| a.id.clone()).collect();

    // Helper closure to push a unique token
    let mut push_tok = |tok: TokenSpec| {
        if seen.insert(tok.id.clone()) {
            tokens.push(tok);
        }
    };

    // -------------------------------------------------------------------------
    // Stage 0: Client & Device Identity (from profile placeholders + ClientConfig)
    // -------------------------------------------------------------------------
    let stage0_label = "Client & Device Identity";
    if let Some(cfg_struct) = index.structs.get("ClientConfig")
        && let Fields::Named(ref named) = cfg_struct.item.fields
    {
        for f in &named.named {
            let fname = f.ident.as_ref().expect("named field").to_string();
            let placeholder = format!("<{fname}>");
            let used_in_profile = profiles.specs.iter().any(|p| {
                p.cookies.contains(&placeholder)
                    || p.auto_query_params.iter().any(|q| q.contains(&placeholder))
            });
            if !used_in_profile {
                continue;
            }
            let doc = parse_doc_comment(&extract_doc_string(&f.attrs));
            let ty = type_to_clean_string(&f.ty);
            let example = match fname.as_str() {
                "devuid" => {
                    "BDIMXV2-O_A1B2C3D4E5F64789901234567AE1AFD8-C_0-D_0-M_001122334455-V_1A2B3C4D"
                        .to_owned()
                }
                "ndut_fmt" => "<omitted when empty>".to_owned(),
                _ => profiles
                    .config_defaults
                    .get(&fname)
                    .cloned()
                    .unwrap_or_default(),
            };
            let produced_by = match fname.as_str() {
                "platform" => "Detected host OS & CPU arch: Windows, Mac, Linux, Linux-aarch64, Linux-loong64, Linux-mips64el (core.asar @ 78885400)".to_owned(),
                "os_ver" => "OS release string truncated before first '-' (GetVersionExW %d.%d.%d in bnusdk.dll @ 0x1802a79d0)".to_owned(),
                "channel_id" => "Installer distribution ID: Windows \"00000000000000000000000040000001\", Mac \"1099a\", Linux \"00000000\"".to_owned(),
                "devuid" => "Algorithm: devuid (pc_code[..24] + IEEE CRC-32 + PcGuid)".to_owned(),
                "ndut_fmt" => "Optional device-attestation cookie from sec_sdk.dll (/netdisk/exkey); omitted when empty".to_owned(),
                _ => doc.summary.clone(),
            };
            let consumed_by = match fname.as_str() {
                "devuid" => ["desktop_rand", "desktop_rand2", "kernel_rand"]
                    .into_iter()
                    .filter(|id| algo_ids.contains(*id))
                    .map(str::to_owned)
                    .collect(),
                _ => Vec::new(),
            };
            push_tok(TokenSpec {
                id: fname.clone(),
                name: fname,
                stage: 0,
                stage_label: stage0_label.to_owned(),
                ty,
                encoding: "plain".to_owned(),
                produced_by,
                produced_by_endpoint: None,
                consumed_by,
                example,
                description: doc.summary,
            });
        }
    }

    if profiles.specs.iter().any(|p| {
        p.auto_query_params
            .iter()
            .any(|q| q.contains("<unix_secs>"))
    }) {
        let consumed_by = ["desktop_rand", "desktop_rand2", "kernel_rand", "logid"]
            .into_iter()
            .filter(|id| algo_ids.contains(*id))
            .map(str::to_owned)
            .collect();
        push_tok(TokenSpec {
            id: "unix_secs".into(),
            name: "time (unix_secs)".into(),
            stage: 0,
            stage_label: stage0_label.into(),
            ty: "u64".into(),
            encoding: "plain".into(),
            produced_by: "Current UTC Unix timestamp in whole seconds (base-10 ASCII)".into(),
            produced_by_endpoint: None,
            consumed_by,
            example: "1700000000".into(),
            description: "Per-request Unix epoch seconds passed as `time=` and hashed into `rand`, `rand2`, `kernel_rand`, and `logid`.".into(),
        });
    }

    if algo_ids.contains("devuid") {
        let example = algos
            .iter()
            .find(|a| a.id == "devuid")
            .and_then(|a| a.test_vector.inputs.get("pc_code"))
            .cloned()
            .unwrap_or_else(|| "A1B2C3D4E5F6478990123456789ABCDE".into());
        push_tok(TokenSpec {
            id: "pc_code".into(),
            name: "pc_code".into(),
            stage: 0,
            stage_label: stage0_label.into(),
            ty: "String (32 uppercase hex)".into(),
            encoding: "plain".into(),
            produced_by: "Generated once via CSPRNG (16 random bytes -> uppercase hex)".into(),
            produced_by_endpoint: None,
            consumed_by: vec!["devuid".into()],
            example,
            description:
                "Installation GUID persisted in `local_info.pc_code`; first 24 chars feed `devuid`."
                    .into(),
        });
    }

    // -------------------------------------------------------------------------
    // Stages 1–4: Session lifecycle structs in `session` module
    // -------------------------------------------------------------------------
    struct SessionTokenGroup<'a> {
        struct_name: &'a str,
        stage: u8,
        stage_label: &'a str,
        fields: &'a [(&'a str, &'a str)],
    }

    let session_specs: &[SessionTokenGroup<'_>] = &[
        SessionTokenGroup {
            struct_name: "PassportCredentials",
            stage: 1,
            stage_label: "Passport Login",
            fields: &[("bduss", "BDUSS"), ("ptoken", "ptoken")],
        },
        SessionTokenGroup {
            struct_name: "NetdiskCookies",
            stage: 2,
            stage_label: "Product Token Exchange",
            fields: &[("stoken", "STOKEN")],
        },
        SessionTokenGroup {
            struct_name: "SessionState",
            stage: 3,
            stage_label: "Session Bootstrap",
            fields: &[
                ("uk", "uk"),
                ("bdstoken", "bdstoken"),
                ("sign_key", "sign_key"),
                ("vip", "vip"),
                ("vip_level", "vip_level"),
            ],
        },
        SessionTokenGroup {
            struct_name: "DssDeviceCredentials",
            stage: 4,
            stage_label: "Operation-Scoped Tokens",
            fields: &[("device_id", "device_id")],
        },
    ];

    for group in session_specs {
        let Some(st) = index.structs.get(group.struct_name) else {
            continue;
        };
        let Fields::Named(ref named) = st.item.fields else {
            continue;
        };
        for &(field_name, display_name) in group.fields {
            let Some(f) = named
                .named
                .iter()
                .find(|f| f.ident.as_ref().is_some_and(|id| id == field_name))
            else {
                continue;
            };
            let doc = parse_doc_comment(&extract_doc_string(&f.attrs));
            let ty = type_to_clean_string(unwrap_option_type(&f.ty).unwrap_or(&f.ty));
            let consumed_by: Vec<String> = match field_name {
                "bduss" => [
                    "desktop_rand",
                    "desktop_rand2",
                    "kernel_rand",
                    "preview_rand",
                ]
                .into_iter()
                .filter(|id| algo_ids.contains(*id))
                .map(str::to_owned)
                .collect(),
                "uk" => [
                    "rc4_sign_key",
                    "desktop_rand",
                    "desktop_rand2",
                    "kernel_rand",
                ]
                .into_iter()
                .filter(|id| algo_ids.contains(*id))
                .map(str::to_owned)
                .collect(),
                "sign_key" => ["desktop_rand", "desktop_rand2", "kernel_rand"]
                    .into_iter()
                    .filter(|id| algo_ids.contains(*id))
                    .map(str::to_owned)
                    .collect(),
                _ => Vec::new(),
            };
            push_tok(TokenSpec {
                id: field_name.to_owned(),
                name: display_name.to_owned(),
                stage: group.stage,
                stage_label: group.stage_label.to_owned(),
                ty,
                encoding: "plain".to_owned(),
                produced_by: String::new(),
                produced_by_endpoint: None,
                consumed_by,
                example: String::new(),
                description: doc.summary,
            });
        }
    }

    // -------------------------------------------------------------------------
    // Stage 3 & 4: Response-produced & operation-scoped tokens
    // -------------------------------------------------------------------------
    struct ExtraTokenDef<'a> {
        struct_name: &'a str,
        field_name: &'a str,
        display_name: &'a str,
        stage: u8,
        stage_label: &'a str,
        ty: &'a str,
        encoding: &'a str,
        produced_by: &'a str,
        consumers: &'a [&'a str],
    }

    let extra_tokens: &[ExtraTokenDef<'_>] = &[
        ExtraTokenDef {
            struct_name: "ReportUserResponse",
            field_name: "uinfo",
            display_name: "uinfo",
            stage: 3,
            stage_label: "Session Bootstrap",
            ty: "String (Base64 RC4)",
            encoding: "base64_std",
            produced_by: "ReportUser#uinfo",
            consumers: &["sign_key"],
        },
        ExtraTokenDef {
            struct_name: "PrecreateResponse",
            field_name: "uploadid",
            display_name: "uploadid",
            stage: 4,
            stage_label: "Operation-Scoped Tokens",
            ty: "String",
            encoding: "plain",
            produced_by: "Precreate#uploadid",
            consumers: &[],
        },
        ExtraTokenDef {
            struct_name: "ShareVerifyResponse",
            field_name: "randsk",
            display_name: "randsk / sekey",
            stage: 4,
            stage_label: "Operation-Scoped Tokens",
            ty: "String",
            encoding: "url_percent_utf8",
            produced_by: "ShareVerify#randsk",
            consumers: &[],
        },
        ExtraTokenDef {
            struct_name: "ConsumeSpeedupTicket",
            field_name: "priviledge_id",
            display_name: "priviledge_id",
            stage: 4,
            stage_label: "Operation-Scoped Tokens",
            ty: "String",
            encoding: "plain",
            produced_by: "QuerySpeedupTickets#priviledge_list",
            consumers: &[],
        },
    ];

    for def in extra_tokens {
        let Some(st) = index.structs.get(def.struct_name) else {
            continue;
        };
        let Fields::Named(ref named) = st.item.fields else {
            continue;
        };
        let Some(f) = named
            .named
            .iter()
            .find(|f| f.ident.as_ref().is_some_and(|id| id == def.field_name))
        else {
            continue;
        };
        let doc = parse_doc_comment(&extract_doc_string(&f.attrs));
        let example = match def.field_name {
            "uinfo" => algos
                .iter()
                .find(|a| a.id == "rc4_sign_key")
                .and_then(|a| a.test_vector.inputs.get("uinfo_b64"))
                .cloned()
                .unwrap_or_else(|| "r1SUbCg2dx637GoaYd61fmMXwVgR8aXO".into()),
            "uploadid" => "N1-MTExLjIyMi4zMzMuNDQ0OjE3MDAwMDAwMDA6...".into(),
            "randsk" => "3f2a...%3D%3D".into(),
            _ => String::new(),
        };
        push_tok(TokenSpec {
            id: def.field_name.to_owned(),
            name: def.display_name.to_owned(),
            stage: def.stage,
            stage_label: def.stage_label.to_owned(),
            ty: def.ty.to_owned(),
            encoding: def.encoding.to_owned(),
            produced_by: def.produced_by.to_owned(),
            produced_by_endpoint: None,
            consumed_by: def.consumers.iter().map(|s| (*s).to_owned()).collect(),
            example,
            description: doc.summary,
        });
    }

    tokens
}
