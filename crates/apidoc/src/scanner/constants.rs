//! Automatic extraction of `pub const` values and wire `pub enum` variants directly from Rust AST.
//!
//! Resolves enum wire values from:
//! 1. Explicit integer discriminants (`Video = 1`, `Personal = 250_528`)
//! 2. Inherent `as_str()` / `as_u8()` / `as_u16()` / `as_u32()` / `as_u64()` or `impl fmt::Display`
//!    match arms (`Self::WebLogin => "web_login"`)
//! 3. `#[serde(rename = "...")]` / `#[serde(rename_all = "...")]` attributes
//! 4. Variant identifier fallback

use crate::docparse::parse_doc_comment;
use crate::scanner::ast_util::{
    apply_serde_rename_all, eval_const_expr, eval_int_expr, extract_doc_string,
    extract_ref_from_doc, extract_str_literal, parse_serde_attrs, to_snake_case,
    type_to_clean_string,
};
use crate::scanner::index::{CrateIndex, IndexedEnum, is_public};
use crate::spec::ConstSpec;
use std::collections::{HashMap, HashSet};
use syn::{Arm, Expr, ExprMatch, Fields, ImplItem, Pat, Stmt};

/// Resolved constants and enum-variant lookup tables for downstream scanners.
#[derive(Debug, Default)]
pub struct DiscoveredConstants {
    pub specs: Vec<ConstSpec>,
    /// `CONST_NAME` -> evaluated string value.
    pub const_strs: HashMap<String, String>,
    /// `CONST_NAME` -> evaluated integer value.
    pub const_ints: HashMap<String, i128>,
    /// `CONST_NAME` -> doc summary (for both public and module-private constants).
    pub const_docs: HashMap<String, String>,
    /// `(EnumName, VariantName)` -> `(const_id, wire_value)`.
    pub enum_variants: HashMap<(String, String), (String, String)>,
    /// `EnumName` -> list of `(VariantName, const_id, wire_value, is_default)`.
    pub enum_by_name: HashMap<String, Vec<(String, String, String, bool)>>,
}

/// Discover all public primitive constants and wire-protocol enums in the crate.
pub fn extract_constants(index: &CrateIndex) -> DiscoveredConstants {
    let mut out = DiscoveredConstants::default();

    // Pass 1: Evaluate all `const` primitive values (including module-private consts)
    // in two passes so dependent consts resolve.
    for _ in 0..2 {
        for c in &index.consts {
            let name = c.item.ident.to_string();
            if let Some(i) = eval_int_expr(&c.item.expr, &out.const_ints) {
                out.const_ints.insert(name.clone(), i);
                out.const_strs.insert(name.clone(), i.to_string());
            } else if let Some(s) = eval_const_expr(&c.item.expr, &out.const_strs, &out.const_ints)
            {
                out.const_strs.insert(name.clone(), s);
            }
            if let std::collections::hash_map::Entry::Vacant(e) = out.const_docs.entry(name) {
                let doc_raw = extract_doc_string(&c.item.attrs);
                let parsed = parse_doc_comment(&doc_raw);
                if !parsed.summary.is_empty() {
                    e.insert(parsed.summary);
                }
            }
        }
    }

    // Emit ConstSpec for every public primitive constant.
    for c in &index.consts {
        if !is_public(&c.item.vis) {
            continue;
        }
        let name = c.item.ident.to_string();
        let Some(value) = out.const_strs.get(&name).cloned() else {
            continue;
        };
        let doc_raw = extract_doc_string(&c.item.attrs);
        let parsed = parse_doc_comment(&doc_raw);
        let description = match parsed.remarks {
            Some(remarks) => format!("{} {remarks}", parsed.summary),
            None => parsed.summary,
        };
        let ref_addr = extract_ref_from_doc(&doc_raw);
        let ty = type_to_clean_string(&c.item.ty);
        let group = infer_const_group(&c.module_path, &name);

        out.specs.push(ConstSpec {
            id: name.to_ascii_lowercase(),
            name: name.clone(),
            rust_path: format!("{}::{name}", c.module_path),
            value,
            ty,
            group,
            module_path: c.module_path.clone(),
            ref_addr,
            description,
        });
    }

    // Determine which enums are wire/domain enums (not internal framework/error enums).
    let excluded_enums: HashSet<&str> = [
        "Error",
        "RequestBody",
        "TransportProfile",
        "Host",
        "SigningScheme",
        "TransitMode",
        "AesKeyBits",
    ]
    .into_iter()
    .collect();

    // Pass 2: Extract every public unit-variant enum.
    for enum_name in &index.enum_order {
        if excluded_enums.contains(enum_name.as_str()) {
            continue;
        }
        let Some(indexed) = index.enums.get(enum_name) else {
            continue;
        };
        if !is_public(&indexed.item.vis) {
            continue;
        }
        if indexed.item.variants.is_empty()
            || !indexed
                .item
                .variants
                .iter()
                .all(|v| matches!(v.fields, Fields::Unit))
        {
            continue;
        }

        let str_map = extract_enum_as_str_map(index, enum_name);
        let serde_container = parse_serde_attrs(&indexed.item.attrs);
        let container_doc = extract_doc_string(&indexed.item.attrs);
        let container_ref = extract_ref_from_doc(&container_doc);
        let prefix = to_snake_case(enum_name);

        let mut variant_list = Vec::new();
        for variant in &indexed.item.variants {
            let vname = variant.ident.to_string();
            let vdoc_raw = extract_doc_string(&variant.attrs);
            let vparsed = parse_doc_comment(&vdoc_raw);
            let vref = extract_ref_from_doc(&vdoc_raw);
            let ref_addr = if vref.is_empty() {
                container_ref.clone()
            } else {
                vref
            };
            let is_default = variant.attrs.iter().any(|a| a.path().is_ident("default"));

            let wire_val = resolve_variant_wire_value(
                variant,
                &str_map,
                serde_container.rename_all.as_deref(),
                &out.const_ints,
            );
            let const_id = format!("{prefix}_{}", to_snake_case(&vname));
            let display_name = format!("{enum_name}::{vname}");

            out.enum_variants.insert(
                (enum_name.clone(), vname.clone()),
                (const_id.clone(), wire_val.clone()),
            );
            variant_list.push((vname, const_id.clone(), wire_val.clone(), is_default));

            out.specs.push(ConstSpec {
                id: const_id,
                name: display_name.clone(),
                rust_path: format!("{}::{display_name}", indexed.module_path),
                value: wire_val,
                ty: enum_name.clone(),
                group: enum_name.clone(),
                module_path: indexed.module_path.clone(),
                ref_addr,
                description: vparsed.summary,
            });
        }
        out.enum_by_name.insert(enum_name.clone(), variant_list);
    }

    out
}

/// Infer wire value for a single enum variant from discriminant, `as_str()`/`Display`, or serde.
pub fn resolve_variant_wire_value(
    variant: &syn::Variant,
    as_str_map: &HashMap<String, String>,
    rename_all: Option<&str>,
    const_ints: &HashMap<String, i128>,
) -> String {
    if let Some((_, ref expr)) = variant.discriminant
        && let Some(val) = eval_int_expr(expr, const_ints)
    {
        return val.to_string();
    }
    let vname = variant.ident.to_string();
    if let Some(mapped) = as_str_map.get(&vname) {
        return mapped.clone();
    }
    let serde_v = parse_serde_attrs(&variant.attrs);
    if let Some(renamed) = serde_v.rename {
        return renamed;
    }
    if let Some(rule) = rename_all {
        return apply_serde_rename_all(&vname, rule);
    }
    vname
}

/// Inspect inherent `as_str()` / `Display` match arms on `enum_name` to extract exact string wire values.
pub fn extract_enum_as_str_map(index: &CrateIndex, enum_name: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();

    if let Some(impls) = index.inherent_impls.get(enum_name) {
        for imp in impls {
            for item in &imp.item.items {
                if let ImplItem::Fn(func) = item {
                    let fname = func.sig.ident.to_string();
                    if matches!(fname.as_str(), "as_str" | "wire_value" | "as_wire") {
                        collect_match_str_arms(&func.block.stmts, &mut map);
                    }
                }
            }
        }
    }

    if map.is_empty() {
        for timp in &index.trait_impls {
            if timp.self_ty_name == enum_name && timp.trait_name == "Display" {
                for item in &timp.item.items {
                    if let ImplItem::Fn(func) = item {
                        collect_match_str_arms(&func.block.stmts, &mut map);
                    }
                }
            }
        }
    }

    map
}

fn collect_match_str_arms(stmts: &[Stmt], out: &mut HashMap<String, String>) {
    for stmt in stmts {
        match stmt {
            Stmt::Expr(expr, _) => collect_match_in_expr(expr, out),
            Stmt::Local(local) => {
                if let Some(init) = &local.init {
                    collect_match_in_expr(&init.expr, out);
                }
            }
            _ => {}
        }
    }
}

fn collect_match_in_expr(expr: &Expr, out: &mut HashMap<String, String>) {
    match expr {
        Expr::Match(ExprMatch { arms, .. }) => {
            for arm in arms {
                extract_arm_mapping(arm, out);
            }
        }
        Expr::Block(b) => collect_match_str_arms(&b.block.stmts, out),
        Expr::Call(call) => {
            for arg in &call.args {
                collect_match_in_expr(arg, out);
            }
        }
        Expr::MethodCall(mc) => {
            collect_match_in_expr(&mc.receiver, out);
            for arg in &mc.args {
                collect_match_in_expr(arg, out);
            }
        }
        _ => {}
    }
}

fn extract_arm_mapping(arm: &Arm, out: &mut HashMap<String, String>) {
    let Some(val) = extract_str_literal(&arm.body) else {
        return;
    };
    let mut variants = Vec::new();
    collect_pat_variants(&arm.pat, &mut variants);
    for v in variants {
        out.entry(v).or_insert_with(|| val.clone());
    }
}

fn collect_pat_variants(pat: &Pat, out: &mut Vec<String>) {
    match pat {
        Pat::Guard(pg) => collect_pat_variants(&pg.pat, out),
        Pat::Path(pp) => {
            if let Some(seg) = pp.path.segments.last() {
                out.push(seg.ident.to_string());
            }
        }
        Pat::Or(or_pat) => {
            for case in &or_pat.cases {
                collect_pat_variants(case, out);
            }
        }
        _ => {}
    }
}

fn infer_const_group(module_path: &str, const_name: &str) -> String {
    let short = module_path.rsplit("::").next().unwrap_or(module_path);
    match short {
        "profile" if const_name.contains("VER") => "Version Constants".to_owned(),
        "crypto" | "transit" => "Signing & Framing Constants".to_owned(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => {
                    format!("{}{} Constants", first.to_ascii_uppercase(), chars.as_str())
                }
                None => "Constants".to_owned(),
            }
        }
    }
}

/// Check whether `indexed` is a unit-variant enum with a known default (or first) wire value.
pub fn enum_default_wire_value(
    indexed: &IndexedEnum,
    consts: &DiscoveredConstants,
) -> Option<String> {
    let name = indexed.item.ident.to_string();
    let variants = consts.enum_by_name.get(&name)?;
    variants
        .iter()
        .find(|(_, _, _, is_def)| *is_def)
        .or_else(|| variants.first())
        .map(|(_, _, val, _)| val.clone())
}
