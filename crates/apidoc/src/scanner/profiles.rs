//! Automatic extraction of transport profiles, hosts, `User-Agent` templates, cookies,
//! and automatic signing query suffixes directly from Rust AST.

use crate::docparse::parse_doc_comment;
use crate::scanner::ast_util::{extract_doc_string, extract_str_literal};
use crate::scanner::constants::DiscoveredConstants;
use crate::scanner::index::CrateIndex;
use crate::spec::ProfileSpec;
use std::collections::HashMap;
use syn::{Arm, Expr, ExprMacro, ExprMatch, ImplItem, Pat, Stmt};

/// Discovered transport profiles and lookup tables for endpoint and token scanners.
#[derive(Debug, Default)]
pub struct DiscoveredProfiles {
    pub specs: Vec<ProfileSpec>,
    /// `Host` variant name (e.g. `"PcsData"`) -> base URL (`"https://pcsdata.baidu.com"`).
    pub host_urls: HashMap<String, String>,
    /// `TransportProfile` variant name (e.g. `"PanDesktop"`) -> profile id (`"pan-desktop"`).
    pub variant_to_id: HashMap<String, String>,
    /// `TransportProfile` variant name -> base URL.
    pub variant_to_host: HashMap<String, String>,
    /// `TransportProfile` variant name -> `SigningScheme` variant name.
    pub variant_to_scheme: HashMap<String, String>,
    /// `TransportProfile` variant name -> whether cookies are sent.
    pub variant_sends_cookies: HashMap<String, bool>,
    /// Profile id -> core auth/session token IDs automatically required by endpoints on this profile.
    pub default_tokens: HashMap<String, Vec<String>>,
    /// Profile id -> resolved `ClientConfig` default field values (e.g. `app_ver`, `os_ver`, `platform`, `channel_id`).
    pub config_defaults: HashMap<String, String>,
}

/// Discover `Host`, `SigningScheme`, `ClientConfig`, `TransportProfile`, and `append_signing_suffix`.
pub fn extract_profiles(index: &CrateIndex, consts: &DiscoveredConstants) -> DiscoveredProfiles {
    // 1. Extract Host::base_url() match arms.
    let mut out = DiscoveredProfiles {
        host_urls: extract_enum_method_str_arms(index, "Host", "base_url"),
        ..DiscoveredProfiles::default()
    };

    // 2. Extract SigningScheme variant summaries.
    let scheme_docs: HashMap<String, String> = index
        .enums
        .get("SigningScheme")
        .map(|en| {
            en.item
                .variants
                .iter()
                .map(|v| {
                    let doc = parse_doc_comment(&extract_doc_string(&v.attrs));
                    (v.ident.to_string(), doc.summary)
                })
                .collect()
        })
        .unwrap_or_default();

    // 3. Extract Platform::default_channel_id() and ClientConfig::windows_default().
    let platform_channels = extract_enum_method_str_arms(index, "Platform", "default_channel_id");
    let platform_client_types = extract_enum_method_variant_arms(index, "Platform", "client_type");
    let client_type_ints: HashMap<String, String> = index
        .enums
        .get("ClientType")
        .map(|en| {
            en.item
                .variants
                .iter()
                .filter_map(|v| {
                    let (_, expr) = v.discriminant.as_ref()?;
                    let val = crate::scanner::ast_util::eval_int_expr(expr, &consts.const_ints)?;
                    Some((v.ident.to_string(), val.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();

    out.config_defaults =
        extract_client_config_defaults(index, consts, &platform_channels, &platform_client_types);
    if let Some(ct_variant) = out.config_defaults.get("client_type_variant").cloned()
        && let Some(val) = client_type_ints.get(&ct_variant)
    {
        out.config_defaults.insert("clienttype".into(), val.clone());
    }

    // 4. Extract ClientConfig::channel() format template.
    let channel_template = extract_channel_template(index);

    // 5. Extract append_signing_suffix() query parameters per SigningScheme variant.
    let scheme_params =
        extract_signing_suffix_params(index, consts, &out.config_defaults, &channel_template);

    // 6. Extract TransportProfile methods.
    let tp_ids = extract_enum_method_str_arms(index, "TransportProfile", "id");
    let tp_hosts = extract_enum_method_variant_arms(index, "TransportProfile", "host");
    let tp_schemes = extract_enum_method_variant_arms(index, "TransportProfile", "signing_scheme");
    let tp_cookies = extract_sends_cookies_map(index);
    let tp_uas = extract_user_agent_examples(index, &out.config_defaults);

    let Some(tp_enum) = index.enums.get("TransportProfile") else {
        return out;
    };

    for (order, variant) in tp_enum.item.variants.iter().enumerate() {
        let vname = variant.ident.to_string();
        let id = tp_ids
            .get(&vname)
            .cloned()
            .unwrap_or_else(|| crate::scanner::ast_util::to_snake_case(&vname).replace('_', "-"));
        let host_variant = tp_hosts.get(&vname).cloned().unwrap_or_default();
        let host_url = out
            .host_urls
            .get(&host_variant)
            .cloned()
            .unwrap_or_else(|| out.host_urls.values().next().cloned().unwrap_or_default());
        let scheme_variant = tp_schemes
            .get(&vname)
            .cloned()
            .unwrap_or_else(|| "None".into());
        let sends_cookies = tp_cookies.get(&vname).copied().unwrap_or(true);
        let cookies = if !sends_cookies {
            "None".to_owned()
        } else {
            "Cookie: BDUSS=<bduss>;STOKEN=<stoken>".to_owned()
        };
        let auto_query_params = scheme_params
            .get(&scheme_variant)
            .cloned()
            .unwrap_or_default();
        let user_agent_example = tp_uas.get(&vname).cloned().unwrap_or_default();
        let signing_scheme = format_signing_scheme(&vname, &scheme_variant, &scheme_docs);
        let description = parse_doc_comment(&extract_doc_string(&variant.attrs)).summary;
        let name = humanize_profile_name(&vname);

        let mut req_tokens = Vec::new();
        if sends_cookies {
            req_tokens.push("bduss".to_owned());
            req_tokens.push("stoken".to_owned());
        }
        if scheme_variant.contains("Rand") {
            if !req_tokens.contains(&"sign_key".to_owned()) {
                req_tokens.push("sign_key".to_owned());
            }
            if !req_tokens.contains(&"devuid".to_owned()) {
                req_tokens.push("devuid".to_owned());
            }
        }

        out.variant_to_id.insert(vname.clone(), id.clone());
        out.variant_to_host.insert(vname.clone(), host_url.clone());
        out.variant_to_scheme
            .insert(vname.clone(), scheme_variant.clone());
        out.variant_sends_cookies
            .insert(vname.clone(), sends_cookies);
        out.default_tokens.insert(id.clone(), req_tokens);

        out.specs.push(ProfileSpec {
            id,
            name,
            order: u8::try_from(order).unwrap_or(u8::MAX),
            host: host_url,
            user_agent_example,
            cookies,
            signing_scheme,
            auto_query_params,
            description,
        });
    }

    out
}

fn humanize_profile_name(variant: &str) -> String {
    match variant {
        "PanDesktop" => "Pan Desktop API".to_owned(),
        "PanBootstrap" => "Pan Post-Login Bootstrap".to_owned(),
        "BnusdkPan" => "Upload SDK (Pan Control Plane)".to_owned(),
        "BnusdkPcs" => "Upload SDK (PCS Data Plane)".to_owned(),
        "PcsKernel" => "P2SP Kernel (PCS Download)".to_owned(),
        "Passport" => "Baidu Passport Auth".to_owned(),
        "DssPush" => "DSS Push & Remote Commands".to_owned(),
        "External" => "Auxiliary / External Service".to_owned(),
        other => {
            let snake = crate::scanner::ast_util::to_snake_case(other);
            snake
                .split('_')
                .filter(|s| !s.is_empty())
                .map(|w| {
                    let mut ch = w.chars();
                    match ch.next() {
                        Some(f) => format!("{}{}", f.to_ascii_uppercase(), ch.as_str()),
                        None => String::new(),
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        }
    }
}

fn format_signing_scheme(
    profile_variant: &str,
    scheme_variant: &str,
    scheme_docs: &HashMap<String, String>,
) -> String {
    match (profile_variant, scheme_variant) {
        ("PanDesktop", "PanDesktopRand2") => {
            "PanDesktopRand2 (SHA-1 rand + salted rand2 + logid)".to_owned()
        }
        ("DssPush", "PanDesktopRand2") => "PanDesktopRand2 + appid=1981342 + bdstoken".to_owned(),
        ("BnusdkPan" | "BnusdkPcs", "BnusdkRand2") => {
            "BnusdkRand2 (app_id=250528 + SHA-1 rand + salted rand2 + logid)".to_owned()
        }
        ("PcsKernel", "PcsKernelRand") => {
            "PcsKernelRand (SHA-1 rand + sorted query + MD5 psign)".to_owned()
        }
        ("PanBootstrap", "PanDesktopCommon") => {
            "PanDesktopCommon (unsigned desktop common suffix before sign_key exists)".to_owned()
        }
        ("Passport", "None") => "PassportSig (MD5 on /v3/login/api/auth)".to_owned(),
        ("External", "None") => "None (endpoint-specific host via host_override)".to_owned(),
        (_, other) => {
            if let Some(doc) = scheme_docs.get(other)
                && !doc.is_empty()
            {
                format!("{other} ({doc})")
            } else {
                other.to_owned()
            }
        }
    }
}

fn extract_enum_method_str_arms(
    index: &CrateIndex,
    type_name: &str,
    method_name: &str,
) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Some(func) = find_method(index, type_name, method_name) else {
        return map;
    };
    collect_match_arms(&func.block.stmts, &mut |arm| {
        let Some(val) = extract_str_literal(&arm.body) else {
            return;
        };
        for v in pat_variant_names(&arm.pat) {
            map.insert(v, val.clone());
        }
    });
    map
}

fn extract_enum_method_variant_arms(
    index: &CrateIndex,
    type_name: &str,
    method_name: &str,
) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Some(func) = find_method(index, type_name, method_name) else {
        return map;
    };
    collect_match_arms(&func.block.stmts, &mut |arm| {
        let Some(target) = expr_variant_name(&arm.body) else {
            return;
        };
        for v in pat_variant_names(&arm.pat) {
            map.insert(v, target.clone());
        }
    });
    map
}

fn extract_sends_cookies_map(index: &CrateIndex) -> HashMap<String, bool> {
    let mut map = HashMap::new();
    let Some(tp_enum) = index.enums.get("TransportProfile") else {
        return map;
    };
    let Some(func) = find_method(index, "TransportProfile", "sends_netdisk_cookies") else {
        return map;
    };
    let mut excluded = Vec::new();
    let mut negated = false;
    if let Some(Stmt::Expr(expr, _)) = func.block.stmts.last() {
        let inner = match expr {
            Expr::Unary(u) if matches!(u.op, syn::UnOp::Not(_)) => {
                negated = true;
                &*u.expr
            }
            other => other,
        };
        if let Expr::Macro(ExprMacro { mac, .. }) = inner
            && mac.path.is_ident("matches")
        {
            let tokens_str = mac.tokens.to_string();
            for variant in &tp_enum.item.variants {
                let vn = variant.ident.to_string();
                if tokens_str.contains(&vn) {
                    excluded.push(vn);
                }
            }
        }
    }
    for variant in &tp_enum.item.variants {
        let vn = variant.ident.to_string();
        let hit = excluded.contains(&vn);
        map.insert(vn, if negated { !hit } else { hit });
    }
    map
}

fn extract_client_config_defaults(
    index: &CrateIndex,
    consts: &DiscoveredConstants,
    platform_channels: &HashMap<String, String>,
    platform_client_types: &HashMap<String, String>,
) -> HashMap<String, String> {
    let mut defaults = HashMap::new();
    if let Some(v) = consts.const_strs.get("DEFAULT_APP_VER") {
        defaults.insert("app_ver".into(), v.clone());
    }
    if let Some(v) = consts.const_strs.get("DEFAULT_SDK_VER") {
        defaults.insert("sdk_ver".into(), v.clone());
    }
    if let Some(v) = consts.const_strs.get("DEFAULT_KERNEL_VER") {
        defaults.insert("kernel_ver".into(), v.clone());
    }
    defaults.insert("platform".into(), "Windows".into());
    defaults.insert("os_ver".into(), "10.0.22631".into());
    defaults.insert("product_tag()".into(), "WindowsBaiduYunGuanJia".into());

    if let Some(func) = find_method(index, "ClientConfig", "windows_default") {
        for stmt in &func.block.stmts {
            if let Stmt::Local(local) = stmt
                && let syn::Pat::Ident(pi) = &local.pat
                && pi.ident == "platform"
                && let Some(init) = &local.init
                && let Some(vname) = expr_variant_name(&init.expr)
            {
                defaults.insert("platform".into(), vname);
            }
            if let Stmt::Expr(Expr::Struct(es), _) = stmt {
                for field in &es.fields {
                    let fname = match &field.member {
                        syn::Member::Named(id) => id.to_string(),
                        _ => continue,
                    };
                    if let Some(val) = extract_str_literal(&field.expr) {
                        defaults.insert(fname, val);
                    } else if let Expr::Path(ep) = &field.expr
                        && let Some(ident) = ep.path.segments.last().map(|s| s.ident.to_string())
                        && let Some(val) = consts.const_strs.get(&ident)
                    {
                        defaults.insert(fname, val.clone());
                    }
                }
            }
        }
    }

    let plat = defaults
        .get("platform")
        .cloned()
        .unwrap_or_else(|| "Windows".into());
    if let Some(ch) = platform_channels.get(&plat) {
        defaults.insert("channel_id".into(), ch.clone());
    }
    if let Some(ct) = platform_client_types.get(&plat) {
        defaults.insert("client_type_variant".into(), ct.clone());
    }
    defaults
}

fn extract_channel_template(index: &CrateIndex) -> String {
    if let Some(func) = find_method(index, "ClientConfig", "channel") {
        for stmt in &func.block.stmts {
            if let Stmt::Expr(Expr::Macro(mac), _) = stmt
                && mac.mac.path.is_ident("format")
                && let Some((fmt_str, args)) = parse_format_macro(&mac.mac.tokens)
            {
                let mut mapped_args = Vec::new();
                for arg in args {
                    let trimmed = arg.trim();
                    if trimmed.contains("platform") {
                        mapped_args.push("<platform>".to_owned());
                    } else if trimmed.contains("os_ver") {
                        mapped_args.push("<os_ver>".to_owned());
                    } else if trimmed.contains("channel_id") {
                        mapped_args.push("<channel_id>".to_owned());
                    } else {
                        mapped_args.push(format!("<{}>", trimmed.trim_start_matches("self.")));
                    }
                }
                return interpolate_format_str(&fmt_str, &mapped_args);
            }
        }
    }
    "<platform>_<os_ver>_Uniyunguanjia_netdisk_<channel_id>".to_owned()
}

fn extract_user_agent_examples(
    index: &CrateIndex,
    defaults: &HashMap<String, String>,
) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Some(func) = find_method(index, "TransportProfile", "user_agent") else {
        return map;
    };
    collect_match_arms(&func.block.stmts, &mut |arm| {
        let ua = if let Some(lit) = extract_str_literal(&arm.body) {
            lit
        } else if let Expr::Macro(mac) = &*arm.body
            && mac.mac.path.is_ident("format")
            && let Some((fmt_str, args)) = parse_format_macro(&mac.mac.tokens)
        {
            let vals: Vec<String> = args
                .into_iter()
                .map(|arg| {
                    let compact = arg.replace(' ', "");
                    let key = compact
                        .trim_start_matches('&')
                        .trim_start_matches("cfg.")
                        .trim();
                    defaults.get(key).cloned().unwrap_or_else(|| key.to_owned())
                })
                .collect();
            interpolate_format_str(&fmt_str, &vals)
        } else {
            return;
        };
        for v in pat_variant_names(&arm.pat) {
            map.insert(v, ua.clone());
        }
    });
    map
}

fn extract_signing_suffix_params(
    index: &CrateIndex,
    consts: &DiscoveredConstants,
    defaults: &HashMap<String, String>,
    channel_template: &str,
) -> HashMap<String, Vec<String>> {
    let mut out = HashMap::new();
    let Some(func) = index
        .free_fns
        .iter()
        .find(|f| f.item.sig.ident == "append_signing_suffix")
    else {
        return out;
    };
    let clienttype = defaults
        .get("clienttype")
        .cloned()
        .unwrap_or_else(|| "8".into());
    let app_ver = defaults
        .get("app_ver")
        .or_else(|| consts.const_strs.get("DEFAULT_APP_VER"))
        .cloned()
        .unwrap_or_default();
    let kernel_ver = defaults
        .get("kernel_ver")
        .or_else(|| consts.const_strs.get("DEFAULT_KERNEL_VER"))
        .cloned()
        .unwrap_or_default();

    collect_match_arms(&func.item.block.stmts, &mut |arm| {
        let variants = pat_variant_names(&arm.pat);
        let Expr::Block(block) = &*arm.body else {
            return;
        };
        let mut local_algos: HashMap<String, String> = HashMap::new();
        let mut params = Vec::new();
        for stmt in &block.block.stmts {
            match stmt {
                Stmt::Local(local) => {
                    if let syn::Pat::Ident(pi) = &local.pat
                        && let Some(init) = &local.init
                        && let Expr::Call(call) = &*init.expr
                        && let Expr::Path(ep) = &*call.func
                        && let Some(fn_name) = ep.path.segments.last().map(|s| s.ident.to_string())
                        && let Some(algo_id) = fn_name.strip_prefix("compute_")
                    {
                        let clean = match algo_id {
                            "logid_raw" | "logid_encoded" => "logid",
                            other => other,
                        };
                        local_algos.insert(pi.ident.to_string(), clean.to_owned());
                    }
                }
                Stmt::Expr(expr, _) => {
                    collect_suffix_pushes(
                        expr,
                        &mut local_algos,
                        &clienttype,
                        channel_template,
                        &app_ver,
                        &kernel_ver,
                        false,
                        &mut params,
                    );
                }
                _ => {}
            }
        }
        if variants.iter().any(|v| v == "PcsKernelRand")
            && !params.iter().any(|p| p.starts_with("psign="))
        {
            params.push("psign=<psign>".to_owned());
        }
        if !params.is_empty() {
            for v in variants {
                out.insert(v, params.clone());
            }
        }
    });
    out
}

#[allow(clippy::too_many_arguments)]
fn collect_suffix_pushes(
    expr: &Expr,
    local_algos: &mut HashMap<String, String>,
    clienttype: &str,
    channel_template: &str,
    app_ver: &str,
    kernel_ver: &str,
    optional: bool,
    out: &mut Vec<String>,
) {
    match expr {
        Expr::MethodCall(mc) => {
            // Walk receiver chain first so order matches `.push(...).push(...)`.
            collect_suffix_pushes(
                &mc.receiver,
                local_algos,
                clienttype,
                channel_template,
                app_ver,
                kernel_ver,
                optional,
                out,
            );
            if mc.method == "push"
                && mc.args.len() >= 2
                && let Some(key) = extract_str_literal(&mc.args[0])
            {
                let val_expr = &mc.args[1];
                let rhs = format_suffix_value(
                    val_expr,
                    local_algos,
                    clienttype,
                    channel_template,
                    app_ver,
                    kernel_ver,
                );
                let entry = if optional {
                    format!("[{key}={rhs}]")
                } else {
                    format!("{key}={rhs}")
                };
                out.push(entry);
            }
        }
        Expr::If(eif) => {
            let cond_expr = &eif.cond;
            let cond_str = quote::quote!(#cond_expr).to_string();
            let is_opt = cond_str.contains("ndut_fmt")
                || cond_str.contains("let Some")
                || cond_str.contains("sign_key")
                || cond_str.contains("has_app_id");
            for stmt in &eif.then_branch.stmts {
                match stmt {
                    Stmt::Local(local) => {
                        if let syn::Pat::Ident(pi) = &local.pat
                            && let Some(init) = &local.init
                            && let Expr::Call(call) = &*init.expr
                            && let Expr::Path(ep) = &*call.func
                            && let Some(fn_name) =
                                ep.path.segments.last().map(|s| s.ident.to_string())
                            && let Some(algo_id) = fn_name.strip_prefix("compute_")
                        {
                            local_algos.insert(pi.ident.to_string(), clean_algo_name(algo_id));
                        }
                    }
                    Stmt::Expr(inner, _) => {
                        collect_suffix_pushes(
                            inner,
                            local_algos,
                            clienttype,
                            channel_template,
                            app_ver,
                            kernel_ver,
                            optional || is_opt,
                            out,
                        );
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

fn format_suffix_value(
    expr: &Expr,
    local_algos: &HashMap<String, String>,
    clienttype: &str,
    channel_template: &str,
    app_ver: &str,
    kernel_ver: &str,
) -> String {
    let raw = quote::quote!(#expr).to_string().replace(' ', "");
    if raw == "unix_secs" {
        return "<unix_secs>".to_owned();
    }
    if raw.contains("client_type") {
        return clienttype.to_owned();
    }
    if raw.contains("channel()") {
        return channel_template.to_owned();
    }
    if raw.contains("app_ver") {
        return app_ver.to_owned();
    }
    if raw.contains("kernel_ver") {
        return kernel_ver.to_owned();
    }
    if raw.contains("devuid") {
        return "<devuid>".to_owned();
    }
    if raw.contains("vip_level") {
        return "<vip_level>".to_owned();
    }
    if raw.contains("vip") {
        return "<vip>".to_owned();
    }
    if raw == "ndut" || raw.contains("ndut_fmt") {
        return "<ndut_fmt>".to_owned();
    }
    if raw == "AppId::Personal" {
        return "250528".to_owned();
    }
    if let Expr::Path(ep) = expr
        && let Some(ident) = ep.path.segments.last().map(|s| s.ident.to_string())
        && let Some(algo_id) = local_algos.get(&ident)
    {
        return format!("<{algo_id}>");
    }
    if let Some(lit) = extract_str_literal(expr) {
        return lit;
    }
    if let Expr::Lit(el) = expr
        && let syn::Lit::Int(li) = &el.lit
    {
        return li.base10_digits().to_owned();
    }
    format!("<{raw}>")
}

fn clean_algo_name(algo_id: &str) -> String {
    match algo_id {
        "logid_raw" | "logid_encoded" => "logid".to_owned(),
        other => other.to_owned(),
    }
}

fn find_method<'a>(
    index: &'a CrateIndex,
    type_name: &str,
    method_name: &str,
) -> Option<&'a syn::ImplItemFn> {
    let impls = index.inherent_impls.get(type_name)?;
    for imp in impls {
        for item in &imp.item.items {
            if let ImplItem::Fn(func) = item
                && func.sig.ident == method_name
            {
                return Some(func);
            }
        }
    }
    None
}

fn collect_match_arms(stmts: &[Stmt], cb: &mut impl FnMut(&Arm)) {
    for stmt in stmts {
        if let Stmt::Expr(Expr::Match(ExprMatch { arms, .. }), _) = stmt {
            for arm in arms {
                cb(arm);
            }
        }
    }
}

fn pat_variant_names(pat: &Pat) -> Vec<String> {
    let mut out = Vec::new();
    match pat {
        Pat::Guard(pg) => out.extend(pat_variant_names(&pg.pat)),
        Pat::Path(pp) => {
            if let Some(seg) = pp.path.segments.last() {
                out.push(seg.ident.to_string());
            }
        }
        Pat::Or(op) => {
            for case in &op.cases {
                out.extend(pat_variant_names(case));
            }
        }
        _ => {}
    }
    out
}

fn expr_variant_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Path(ep) => ep.path.segments.last().map(|s| s.ident.to_string()),
        Expr::Block(b) => b.block.stmts.last().and_then(|s| match s {
            Stmt::Expr(e, _) => expr_variant_name(e),
            _ => None,
        }),
        _ => None,
    }
}

/// Parse a `format!("literal {}", arg1, arg2)` token stream into `(template, args)`.
fn parse_format_macro(tokens: &proc_macro2::TokenStream) -> Option<(String, Vec<String>)> {
    let text = tokens.to_string();
    let start_quote = text.find('"')?;
    let rest = &text[start_quote + 1..];
    let mut template = String::new();
    let mut end_idx = None;
    let mut escaped = false;
    for (idx, ch) in rest.char_indices() {
        if escaped {
            template.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '"' {
            end_idx = Some(idx);
            break;
        }
        template.push(ch);
    }
    let after = rest[end_idx? + 1..].trim();
    let after = after.strip_prefix(',').unwrap_or(after).trim();
    let args = if after.is_empty() {
        Vec::new()
    } else {
        after
            .split(',')
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect()
    };
    Some((template, args))
}

fn interpolate_format_str(template: &str, args: &[String]) -> String {
    let mut out = String::with_capacity(template.len() + 32);
    let mut arg_idx = 0usize;
    let mut chars = template.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '{' && chars.peek() == Some(&'}') {
            chars.next();
            if let Some(val) = args.get(arg_idx) {
                out.push_str(val);
            }
            arg_idx += 1;
        } else {
            out.push(ch);
        }
    }
    out
}
