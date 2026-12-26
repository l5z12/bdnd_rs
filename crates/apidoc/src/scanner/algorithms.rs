//! Automatic extraction of cryptographic signing, identifier, and framing algorithms
//! from `# Formula` Rustdoc sections, paired with live `TestVector` inputs/outputs parsed
//! directly from `#[cfg(test)] mod tests` `assert_eq!` assertions.

use crate::docparse::parse_doc_comment;
use crate::scanner::ast_util::{
    eval_const_expr, eval_int_expr, extract_doc_string, extract_ref_from_doc, extract_str_literal,
    to_snake_case,
};
use crate::scanner::constants::DiscoveredConstants;
use crate::scanner::index::{CrateIndex, IndexedTestMod, is_public};
use crate::spec::{AlgorithmSpec, TestVector};
use std::collections::{BTreeMap, HashMap};
use syn::{Expr, ExprCall, FnArg, ImplItem, Lit, Pat, Signature, Stmt};

struct AlgoCandidate<'a> {
    id: String,
    rust_name: String,
    fn_name: String,
    owner_name: Option<String>,
    module_path: String,
    sig: &'a Signature,
    doc_raw: String,
}

/// Discover every public function/method with a `# Formula` doc section and attach its
/// verified `#[cfg(test)]` test vector.
pub fn extract_algorithms(index: &CrateIndex, consts: &DiscoveredConstants) -> Vec<AlgorithmSpec> {
    let mut candidates = Vec::new();

    for f in &index.free_fns {
        if !is_public(&f.item.vis) {
            continue;
        }
        let doc_raw = extract_doc_string(&f.item.attrs);
        if parse_doc_comment(&doc_raw).formula.is_none() {
            continue;
        }
        let fn_name = f.item.sig.ident.to_string();
        let id = derive_algo_id(None, &fn_name);
        candidates.push(AlgoCandidate {
            id,
            rust_name: format!("{}::{fn_name}", f.module_path),
            fn_name,
            owner_name: None,
            module_path: f.module_path.clone(),
            sig: &f.item.sig,
            doc_raw,
        });
    }

    for (owner, impls) in &index.inherent_impls {
        for imp in impls {
            for item in &imp.item.items {
                let ImplItem::Fn(func) = item else {
                    continue;
                };
                if !is_public(&func.vis) {
                    continue;
                }
                let doc_raw = extract_doc_string(&func.attrs);
                if parse_doc_comment(&doc_raw).formula.is_none() {
                    continue;
                }
                let fn_name = func.sig.ident.to_string();
                let id = derive_algo_id(Some(owner), &fn_name);
                candidates.push(AlgoCandidate {
                    id,
                    rust_name: format!("{}::{owner}::{fn_name}", imp.module_path),
                    fn_name,
                    owner_name: Some(owner.clone()),
                    module_path: imp.module_path.clone(),
                    sig: &func.sig,
                    doc_raw,
                });
            }
        }
    }

    let mut specs = Vec::new();
    for cand in candidates {
        let parsed = parse_doc_comment(&cand.doc_raw);
        let Some(formula) = parsed.formula else {
            continue;
        };

        let mut ref_addr = extract_ref_from_doc(&cand.doc_raw);
        if ref_addr.is_empty()
            && let Some(ref owner) = cand.owner_name
            && let Some(st) = index.structs.get(owner)
        {
            ref_addr = extract_ref_from_doc(&extract_doc_string(&st.item.attrs));
        }
        if ref_addr.is_empty()
            && let Some(m) = index.modules.get(&cand.module_path)
        {
            ref_addr = extract_ref_from_doc(&m.doc_raw);
        }

        let name = humanize_algo_name(&cand.id, &parsed.summary);
        let output_key = infer_formula_output_key(&formula, &cand.fn_name);
        let param_names = extract_param_names(cand.sig);

        let test_vector = extract_test_vector(
            index,
            consts,
            &cand.module_path,
            cand.owner_name.as_deref(),
            &cand.fn_name,
            &param_names,
            &output_key,
        );

        specs.push(AlgorithmSpec {
            id: cand.id,
            name,
            rust_name: cand.rust_name,
            summary: parsed.summary,
            remarks: parsed.remarks,
            formula,
            constants: BTreeMap::new(),
            ref_addr,
            test_vector,
        });
    }

    specs.sort_by(|a, b| a.id.cmp(&b.id));
    specs
}

fn derive_algo_id(owner: Option<&str>, fn_name: &str) -> String {
    match (owner, fn_name) {
        (Some("DevUid"), "generate") => "devuid".to_owned(),
        (Some("TransitDecryptor"), "derive_slice_key_iv") => "transit_slice_decrypt".to_owned(),
        (Some(own), f) => format!("{}_{f}", to_snake_case(own)),
        (None, "compute_logid_encoded") => "logid".to_owned(),
        (None, "decrypt_sign_key") => "rc4_sign_key".to_owned(),
        (None, f) => f.strip_prefix("compute_").unwrap_or(f).to_owned(),
    }
}

fn humanize_algo_name(id: &str, summary: &str) -> String {
    match id {
        "devuid" => "Device Identifier (devuid) + IEEE CRC-32".to_owned(),
        "rc4_sign_key" => "Session sign_key Decryption (RC4)".to_owned(),
        "desktop_rand" => "Desktop API rand".to_owned(),
        "desktop_rand2" => "Desktop API rand2 (Salted)".to_owned(),
        "logid" => "Request Trace ID (logid / dp-logid)".to_owned(),
        "kernel_rand" => "PCS Kernel Signature (kernel_rand)".to_owned(),
        "passport_sig" => "Passport Auth Signature (sig)".to_owned(),
        "preview_rand" => "Document Preview rand".to_owned(),
        "third_ticket_sign" => {
            "Third-Party Video Ticket Sign (mirror/ticket/thirdcreate)".to_owned()
        }
        "xpan_fx_sign" => "XPAN FX Product Sign (xpan/fx/product)".to_owned(),
        "videowall_sign" => "VideoWall Scrape Sign (videowall/manage/start)".to_owned(),
        "dss_collab_sign" => "DSS Collaborative Push Sign (dss/collaborativepush)".to_owned(),
        "upload_chunk_size" => "Upload Chunk Sizing & Checksums".to_owned(),
        "transit_slice_decrypt" => "Transit Slice AES Decryption (CTR / CBC / CFB)".to_owned(),
        _ => {
            if !summary.is_empty() {
                first_sentence(summary).trim().to_owned()
            } else {
                id.replace('_', " ")
            }
        }
    }
}

/// Extract the first sentence without splitting on dots inside backticks or parentheses
/// (e.g. `` `/rest/2.0/pcs/adv` ``, `` `d.pcs.baidu.com` ``, or `` `util.dll` ``).
fn first_sentence(text: &str) -> &str {
    let mut in_backticks = false;
    let mut paren_depth = 0usize;
    let mut chars = text.char_indices().peekable();
    while let Some((idx, ch)) = chars.next() {
        match ch {
            '`' => in_backticks = !in_backticks,
            '(' if !in_backticks => paren_depth += 1,
            ')' if !in_backticks => paren_depth = paren_depth.saturating_sub(1),
            '.' if !in_backticks && paren_depth == 0 => match chars.peek() {
                None => return &text[..idx],
                Some((_, next)) if next.is_ascii_whitespace() => return &text[..idx],
                _ => {}
            },
            _ => {}
        }
    }
    text
}

fn infer_formula_output_key(formula: &str, fn_name: &str) -> String {
    let mut assignments = Vec::new();
    for line in formula.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with('#') {
            continue;
        }
        if let Some((lhs, _)) = trimmed.split_once('=') {
            let clean = lhs.trim();
            if !clean.is_empty()
                && !clean.contains(' ')
                && clean.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                assignments.push(clean.to_owned());
            }
        }
    }
    let fn_clean = fn_name.strip_prefix("compute_").unwrap_or(fn_name);
    // Prefer an assignment whose identifier appears in the function name or vice versa (e.g.
    // `block_size` for `compute_upload_chunk_size` vs later helper lines like `part_crc32`).
    if let Some(matched) = assignments.iter().find(|lhs| {
        lhs.as_str() == fn_clean
            || fn_clean.contains(lhs.as_str())
            || lhs.ends_with("_size") && fn_clean.ends_with("_size")
    }) {
        return matched.clone();
    }
    assignments
        .into_iter()
        .last()
        .unwrap_or_else(|| fn_clean.to_owned())
}

fn extract_param_names(sig: &Signature) -> Vec<String> {
    sig.inputs
        .iter()
        .filter_map(|arg| match arg {
            FnArg::Receiver(_) => None,
            FnArg::Typed(pt) => match &*pt.pat {
                Pat::Ident(pi) => Some(pi.ident.to_string()),
                _ => None,
            },
        })
        .collect()
}

fn extract_test_vector(
    index: &CrateIndex,
    consts: &DiscoveredConstants,
    module_path: &str,
    owner_name: Option<&str>,
    fn_name: &str,
    param_names: &[String],
    output_key: &str,
) -> TestVector {
    let mut vec_out = TestVector {
        inputs: BTreeMap::new(),
        outputs: BTreeMap::new(),
    };

    let Some(tmod) = index
        .test_mods
        .iter()
        .find(|tm| tm.module_path == module_path)
    else {
        return vec_out;
    };

    let (base_strs, base_ints) = build_test_consts(consts, tmod);
    let helper_outputs = collect_helper_test_outputs(tmod, &base_strs, &base_ints);

    // Special case: TransitDecryptor::derive_slice_key_iv
    if owner_name == Some("TransitDecryptor") && fn_name == "derive_slice_key_iv" {
        return extract_transit_vector(tmod, &base_strs, &base_ints);
    }

    // Special case: DevUid::generate inside helper `test_devuid()`
    if owner_name == Some("DevUid") && fn_name == "generate" {
        return extract_devuid_vector(tmod, &base_strs, &base_ints, &helper_outputs);
    }

    // General case: scan all `#[test]` functions for direct or let-bound calls to `fn_name`.
    let mut fallback_vec: Option<TestVector> = None;
    for test_fn in &tmod.test_fns {
        let mut local_strs = base_strs.clone();
        let mut local_ints = base_ints.clone();
        let mut local_vars: HashMap<String, String> = HashMap::new();
        let mut call_inputs: HashMap<String, BTreeMap<String, String>> = HashMap::new();

        for stmt in &test_fn.block.stmts {
            match stmt {
                Stmt::Item(syn::Item::Const(c)) => {
                    let name = c.ident.to_string();
                    if let Some(i) = eval_int_expr(&c.expr, &local_ints) {
                        local_ints.insert(name.clone(), i);
                        local_strs.insert(name, i.to_string());
                    } else if let Some(s) = eval_const_expr(&c.expr, &local_strs, &local_ints) {
                        local_strs.insert(name, s);
                    }
                }
                Stmt::Local(local) => {
                    let Pat::Ident(pi) = &local.pat else {
                        continue;
                    };
                    let var_name = pi.ident.to_string();
                    let Some(init) = &local.init else {
                        continue;
                    };
                    let unwrapped = unwrap_try_method(&init.expr);
                    if let Expr::Call(call) = unwrapped
                        && let Some(called_fn) = call_fn_ident(call)
                    {
                        if called_fn == fn_name {
                            let mut ins = BTreeMap::new();
                            for (p_idx, arg) in call.args.iter().enumerate() {
                                let pname = param_names
                                    .get(p_idx)
                                    .cloned()
                                    .unwrap_or_else(|| format!("arg{p_idx}"));
                                let val = eval_test_arg(
                                    arg,
                                    &local_strs,
                                    &local_ints,
                                    &local_vars,
                                    &helper_outputs,
                                );
                                ins.insert(pname, val);
                            }
                            call_inputs.insert(var_name, ins);
                            continue;
                        }
                        if let Some(hv) = helper_outputs.get(&called_fn) {
                            local_vars.insert(var_name, hv.clone());
                            continue;
                        }
                    }
                    if let Some(s) = eval_const_expr(unwrapped, &local_strs, &local_ints) {
                        local_vars.insert(var_name, s);
                    }
                }
                Stmt::Macro(sm) if sm.mac.path.is_ident("assert_eq") => {
                    let mac = &sm.mac;
                    let Ok(args) = mac.parse_body_with(
                        syn::punctuated::Punctuated::<Expr, syn::Token![,]>::parse_terminated,
                    ) else {
                        continue;
                    };
                    if args.len() < 2 {
                        continue;
                    }
                    let lhs = &args[0];
                    let rhs = &args[1];
                    let expected =
                        eval_test_arg(rhs, &local_strs, &local_ints, &local_vars, &helper_outputs);

                    // Pattern A: `let key = fn_name(...); assert_eq!(key, expected);`
                    if let Expr::Path(ep) = lhs
                        && let Some(ident) = ep.path.segments.last().map(|s| s.ident.to_string())
                        && let Some(ins) = call_inputs.get(&ident)
                    {
                        vec_out.inputs = ins.clone();
                        vec_out.outputs.insert(output_key.to_owned(), expected);
                        return vec_out;
                    }

                    // Pattern B: `assert_eq!(fn_name(args...), expected);`
                    if let Expr::Call(call) = lhs
                        && call_fn_ident(call).as_deref() == Some(fn_name)
                    {
                        let mut candidate = TestVector {
                            inputs: BTreeMap::new(),
                            outputs: BTreeMap::new(),
                        };
                        for (p_idx, arg) in call.args.iter().enumerate() {
                            let pname = param_names
                                .get(p_idx)
                                .cloned()
                                .unwrap_or_else(|| format!("arg{p_idx}"));
                            let val = eval_test_arg(
                                arg,
                                &local_strs,
                                &local_ints,
                                &local_vars,
                                &helper_outputs,
                            );
                            candidate.inputs.insert(pname, val);
                        }
                        candidate
                            .outputs
                            .insert(output_key.to_owned(), expected.clone());

                        // For multi-assert tests like `test_upload_chunk_sizing`, prefer a case
                        // whose output differs from the first assertion (shows chunk doubling!).
                        if let Some(ref first) = fallback_vec {
                            if first.outputs.get(output_key) != Some(&expected) {
                                return candidate;
                            }
                        } else {
                            fallback_vec = Some(candidate);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fallback_vec.unwrap_or(vec_out)
}

fn extract_devuid_vector(
    tmod: &IndexedTestMod,
    base_strs: &HashMap<String, String>,
    base_ints: &HashMap<String, i128>,
    helper_outputs: &HashMap<String, String>,
) -> TestVector {
    let mut vec_out = TestVector {
        inputs: BTreeMap::new(),
        outputs: BTreeMap::new(),
    };

    for helper in &tmod.helper_fns {
        let hname = helper.sig.ident.to_string();
        let mut local_vars = HashMap::new();
        for stmt in &helper.block.stmts {
            if let Stmt::Local(local) = stmt
                && let Pat::Ident(pi) = &local.pat
                && let Some(init) = &local.init
                && let Expr::Struct(es) = &*init.expr
            {
                let mut fields = HashMap::new();
                for f in &es.fields {
                    if let syn::Member::Named(id) = &f.member
                        && let Some(val) = extract_str_literal(&f.expr)
                    {
                        fields.insert(id.to_string(), val);
                    }
                }
                if let (Some(cpu), Some(disk), Some(mac), Some(vol)) = (
                    fields.get("cpu"),
                    fields.get("disk"),
                    fields.get("mac"),
                    fields.get("vol"),
                ) {
                    local_vars.insert(
                        pi.ident.to_string(),
                        format!("C_{cpu}-D_{disk}-M_{mac}-V_{vol}"),
                    );
                }
            }
            if let Stmt::Expr(expr, _) = stmt
                && let Expr::Call(call) = unwrap_try_method(expr)
                && call_fn_ident(call).as_deref() == Some("generate")
                && call.args.len() >= 2
            {
                let pc_code = eval_test_arg(
                    &call.args[0],
                    base_strs,
                    base_ints,
                    &local_vars,
                    helper_outputs,
                );
                let pc_guid = eval_test_arg(
                    &call.args[1],
                    base_strs,
                    base_ints,
                    &local_vars,
                    helper_outputs,
                );
                vec_out.inputs.insert("pc_code".into(), pc_code);
                vec_out.inputs.insert("pc_guid".into(), pc_guid);
                if let Some(devuid_val) = helper_outputs.get(&hname) {
                    vec_out.outputs.insert("devuid".into(), devuid_val.clone());
                }
                return vec_out;
            }
        }
    }

    vec_out
}

fn extract_transit_vector(
    tmod: &IndexedTestMod,
    base_strs: &HashMap<String, String>,
    base_ints: &HashMap<String, i128>,
) -> TestVector {
    let mut vec_out = TestVector {
        inputs: BTreeMap::new(),
        outputs: BTreeMap::new(),
    };

    // Extract sample_key(...) template fields.
    let mut sample_fields: HashMap<String, String> = HashMap::new();
    let mut sample_param_names: Vec<String> = Vec::new();
    for helper in &tmod.helper_fns {
        if helper.sig.ident != "sample_key" {
            continue;
        }
        sample_param_names = extract_param_names(&helper.sig);
        for stmt in &helper.block.stmts {
            if let Stmt::Expr(Expr::Struct(es), _) = stmt {
                for f in &es.fields {
                    if let syn::Member::Named(id) = &f.member {
                        if let Some(lit) = extract_str_literal(&f.expr) {
                            sample_fields.insert(id.to_string(), lit);
                        } else if let Expr::MethodCall(mc) = &f.expr
                            && let Expr::Path(ep) = &*mc.receiver
                            && let Some(p) = ep.path.segments.last()
                        {
                            sample_fields.insert(id.to_string(), format!("${}", p.ident));
                        } else if let Expr::Path(ep) = &f.expr
                            && let Some(p) = ep.path.segments.last()
                        {
                            sample_fields.insert(id.to_string(), format!("${}", p.ident));
                        }
                    }
                }
            }
        }
    }

    for test_fn in &tmod.test_fns {
        let mut called_derive = false;
        let mut bound_args: HashMap<String, String> = HashMap::new();
        for stmt in &test_fn.block.stmts {
            match stmt {
                Stmt::Local(local) => {
                    let Some(init) = &local.init else {
                        continue;
                    };
                    let unwrapped = unwrap_try_method(&init.expr);
                    if let Expr::Call(call) = unwrapped
                        && call_fn_ident(call).as_deref() == Some("new")
                    {
                        // Extract sample_key("CTR", 128) arguments.
                        for arg in &call.args {
                            let inner = match arg {
                                Expr::Reference(r) => &*r.expr,
                                other => other,
                            };
                            if let Expr::Call(sk_call) = inner
                                && call_fn_ident(sk_call).as_deref() == Some("sample_key")
                            {
                                for (i, a) in sk_call.args.iter().enumerate() {
                                    if let Some(pn) = sample_param_names.get(i) {
                                        let v = eval_const_expr(a, base_strs, base_ints)
                                            .unwrap_or_default();
                                        bound_args.insert(format!("${pn}"), v);
                                    }
                                }
                            }
                        }
                    } else if let Expr::MethodCall(mc) = unwrapped
                        && mc.method == "derive_slice_key_iv"
                        && let Some(first) = mc.args.first()
                    {
                        called_derive = true;
                        let slice_val = eval_const_expr(first, base_strs, base_ints)
                            .unwrap_or_else(|| "0".into());
                        vec_out.inputs.insert("slice_idx".into(), slice_val);
                    }
                }
                Stmt::Macro(sm) if called_derive && sm.mac.path.is_ident("assert_eq") => {
                    let mac = &sm.mac;
                    let Ok(args) = mac.parse_body_with(
                        syn::punctuated::Punctuated::<Expr, syn::Token![,]>::parse_terminated,
                    ) else {
                        continue;
                    };
                    if args.len() < 2 {
                        continue;
                    }
                    let lhs_expr = &args[0];
                    let lhs_str = quote::quote!(#lhs_expr).to_string();
                    let rhs = eval_const_expr(&args[1], base_strs, base_ints).unwrap_or_default();
                    if lhs_str.contains("key") {
                        vec_out.outputs.insert("aes_key_hex".into(), rhs);
                    } else if lhs_str.contains("iv") {
                        vec_out.outputs.insert("aes_iv_hex".into(), rhs);
                    }
                }
                _ => {}
            }
        }
        if called_derive && !vec_out.outputs.is_empty() {
            for (k, v) in &sample_fields {
                let resolved = bound_args.get(v).cloned().unwrap_or_else(|| v.clone());
                vec_out.inputs.insert(k.clone(), resolved);
            }
            return vec_out;
        }
    }

    vec_out
}

fn build_test_consts(
    consts: &DiscoveredConstants,
    tmod: &IndexedTestMod,
) -> (HashMap<String, String>, HashMap<String, i128>) {
    let mut strs = consts.const_strs.clone();
    let mut ints = consts.const_ints.clone();
    for c in &tmod.consts {
        let name = c.ident.to_string();
        if let Some(i) = eval_int_expr(&c.expr, &ints) {
            ints.insert(name.clone(), i);
            strs.insert(name, i.to_string());
        } else if let Some(s) = eval_const_expr(&c.expr, &strs, &ints) {
            strs.insert(name, s);
        }
    }
    (strs, ints)
}

/// Pre-pass capturing verified string values returned by test helper fns like `test_devuid()`.
fn collect_helper_test_outputs(
    tmod: &IndexedTestMod,
    base_strs: &HashMap<String, String>,
    base_ints: &HashMap<String, i128>,
) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for test_fn in &tmod.test_fns {
        let mut var_to_helper: HashMap<String, String> = HashMap::new();
        for stmt in &test_fn.block.stmts {
            match stmt {
                Stmt::Local(local) => {
                    if let Pat::Ident(pi) = &local.pat
                        && let Some(init) = &local.init
                        && let Expr::Call(call) = &*init.expr
                        && let Some(hname) = call_fn_ident(call)
                        && tmod.helper_fns.iter().any(|h| h.sig.ident == hname)
                    {
                        var_to_helper.insert(pi.ident.to_string(), hname);
                    }
                }
                Stmt::Macro(sm) if sm.mac.path.is_ident("assert_eq") => {
                    let mac = &sm.mac;
                    let Ok(args) = mac.parse_body_with(
                        syn::punctuated::Punctuated::<Expr, syn::Token![,]>::parse_terminated,
                    ) else {
                        continue;
                    };
                    if args.len() < 2 {
                        continue;
                    }
                    let expected = eval_const_expr(&args[1], base_strs, base_ints);
                    if let Some(val) = expected
                        && let Expr::MethodCall(mc) = &args[0]
                        && mc.method == "as_str"
                        && let Expr::Path(ep) = &*mc.receiver
                        && let Some(vname) = ep.path.segments.last().map(|s| s.ident.to_string())
                        && let Some(hname) = var_to_helper.get(&vname)
                    {
                        out.insert(hname.clone(), val);
                    }
                }
                _ => {}
            }
        }
    }
    out
}

fn eval_test_arg(
    expr: &Expr,
    strs: &HashMap<String, String>,
    ints: &HashMap<String, i128>,
    local_vars: &HashMap<String, String>,
    helper_outputs: &HashMap<String, String>,
) -> String {
    match expr {
        Expr::Reference(r) => eval_test_arg(&r.expr, strs, ints, local_vars, helper_outputs),
        Expr::Paren(p) => eval_test_arg(&p.expr, strs, ints, local_vars, helper_outputs),
        Expr::Path(ep) => {
            let ident = ep
                .path
                .segments
                .last()
                .map(|s| s.ident.to_string())
                .unwrap_or_default();
            if ident == "None" {
                return "<none>".to_owned();
            }
            if let Some(v) = local_vars.get(&ident) {
                return v.clone();
            }
            if let Some(v) = strs.get(&ident) {
                return v.clone();
            }
            if let Some(v) = ints.get(&ident) {
                return v.to_string();
            }
            ident
        }
        Expr::Call(call) => {
            if let Some(name) = call_fn_ident(call)
                && let Some(v) = helper_outputs.get(&name)
            {
                return v.clone();
            }
            quote::quote!(#call).to_string()
        }
        Expr::Lit(el) => match &el.lit {
            Lit::Str(s) => s.value(),
            Lit::Int(i) => i
                .base10_parse::<i128>()
                .map_or_else(|_| i.base10_digits().to_owned(), |v| v.to_string()),
            Lit::Bool(b) => b.value.to_string(),
            _ => quote::quote!(#el).to_string(),
        },
        other => {
            eval_const_expr(other, strs, ints).unwrap_or_else(|| quote::quote!(#other).to_string())
        }
    }
}

fn call_fn_ident(call: &ExprCall) -> Option<String> {
    if let Expr::Path(ep) = &*call.func {
        return ep.path.segments.last().map(|s| s.ident.to_string());
    }
    None
}

fn unwrap_try_method(expr: &Expr) -> &Expr {
    match expr {
        Expr::Try(t) => unwrap_try_method(&t.expr),
        Expr::MethodCall(mc) if matches!(mc.method.to_string().as_str(), "unwrap" | "expect") => {
            unwrap_try_method(&mc.receiver)
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::first_sentence;

    #[test]
    fn test_first_sentence_preserves_backticks_and_parens() {
        assert_eq!(
            first_sentence("Signed request token (`s`) for `GET /rest/2.0/pcs/adv`."),
            "Signed request token (`s`) for `GET /rest/2.0/pcs/adv`"
        );
        assert_eq!(
            first_sentence("Double-MD5 for `d.pcs.baidu.com` requests. More details follow."),
            "Double-MD5 for `d.pcs.baidu.com` requests"
        );
        assert_eq!(
            first_sentence("HMAC-SHA1 for `POST /api/report/device` (`util.dll` mode `1`)."),
            "HMAC-SHA1 for `POST /api/report/device` (`util.dll` mode `1`)"
        );
    }
}
