//! Shared `syn` AST helpers for doc extraction, `serde` attribute parsing, const evaluation,
//! and type formatting.

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use quote::quote;
use std::collections::HashMap;
use syn::{
    Attribute, BinOp, Expr, ExprBinary, ExprGroup, ExprLit, ExprParen, ExprPath, ExprUnary,
    GenericArgument, Lit, Meta, PathArguments, Type, UnOp,
};

const RFC3986_SET: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// Percent-encode a UTF-8 string using RFC 3986 unreserved characters (`space` -> `%20`, `/` -> `%2F`).
pub fn percent_encode_utf8(input: &str) -> String {
    utf8_percent_encode(input, RFC3986_SET).to_string()
}

/// Join all `#[doc = "..."]` attributes on an item into a single multi-line string.
pub fn extract_doc_string(attrs: &[Attribute]) -> String {
    let mut lines = Vec::new();
    for attr in attrs {
        if attr.path().is_ident("doc")
            && let Meta::NameValue(nv) = &attr.meta
            && let Expr::Lit(ExprLit {
                lit: Lit::Str(lit), ..
            }) = &nv.value
        {
            lines.push(lit.value());
        }
    }
    lines.join("\n")
}

/// Extract source/binary provenance references (`Ref: ...` or `` `foo.dll @ 0x...` `` / `core.asar @ ...`)
/// from a raw doc comment.
pub fn extract_ref_from_doc(doc_raw: &str) -> String {
    let mut refs = Vec::new();
    for line in doc_raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed
            .strip_prefix("Ref:")
            .or_else(|| trimmed.strip_prefix("ref:"))
        {
            let cleaned = rest.trim().trim_end_matches('.').replace('`', "");
            if !cleaned.is_empty() {
                refs.push(cleaned);
            }
        }
    }
    if !refs.is_empty() {
        return refs.join(", ");
    }

    // Fallback: look for inline backticked binary/asar references like `browserengine.dll @ 0x...`
    let mut scan = doc_raw;
    while let Some(open) = scan.find('`') {
        let after = &scan[open + 1..];
        let Some(close) = after.find('`') else {
            break;
        };
        let token = after[..close].trim();
        if (token.contains(".dll") || token.contains(".exe") || token.contains(".asar"))
            && !refs.contains(&token.to_owned())
        {
            refs.push(token.to_owned());
        }
        scan = &after[close + 1..];
    }
    refs.join(", ")
}

/// Convert `PascalCase` or `camelCase` to `snake_case`.
pub fn to_snake_case(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 4);
    let chars: Vec<char> = input.chars().collect();
    for (idx, &ch) in chars.iter().enumerate() {
        if ch.is_uppercase() {
            if idx > 0 {
                let prev = chars[idx - 1];
                let next_lower = chars.get(idx + 1).is_some_and(|c| c.is_lowercase());
                if prev != '_' && (prev.is_lowercase() || prev.is_ascii_digit() || next_lower) {
                    out.push('_');
                }
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

/// Apply a `#[serde(rename_all = "...")]` transformation to a Rust identifier.
pub fn apply_serde_rename_all(name: &str, rule: &str) -> String {
    match rule {
        "lowercase" => name.to_ascii_lowercase(),
        "UPPERCASE" => name.to_ascii_uppercase(),
        "snake_case" => to_snake_case(name),
        "SCREAMING_SNAKE_CASE" => to_snake_case(name).to_ascii_uppercase(),
        "kebab-case" => to_snake_case(name).replace('_', "-"),
        "SCREAMING-KEBAB-CASE" => to_snake_case(name).replace('_', "-").to_ascii_uppercase(),
        "camelCase" => {
            let mut chars = name.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_lowercase(), chars.as_str()),
                None => String::new(),
            }
        }
        _ => name.to_owned(),
    }
}

/// Format a `syn::Type` cleanly without token spacing artifacts (`Option<Vec<String>>`).
pub fn type_to_clean_string(ty: &Type) -> String {
    quote!(#ty)
        .to_string()
        .replace(" < ", "<")
        .replace(" >", ">")
        .replace("< ", "<")
        .replace(" , ", ", ")
        .replace(" :: ", "::")
        .replace("& 'static ", "&'static ")
        .replace("& ", "&")
}

/// Extract the final path identifier of a `syn::Type` (e.g., `crate::types::AppId` -> `"AppId"`).
pub fn type_last_ident(ty: &Type) -> Option<String> {
    if let Type::Path(tp) = ty {
        return tp.path.segments.last().map(|seg| seg.ident.to_string());
    }
    None
}

/// If `ty` is `Option<Inner>`, return `Some(&Inner)`.
pub fn unwrap_option_type(ty: &Type) -> Option<&Type> {
    unwrap_single_generic(ty, "Option")
}

/// If `ty` is `Vec<Inner>`, return `Some(&Inner)`.
pub fn unwrap_vec_type(ty: &Type) -> Option<&Type> {
    unwrap_single_generic(ty, "Vec")
}

/// If `ty` is `Wrapper<Inner>`, return `Some(&Inner)`.
pub fn unwrap_single_generic<'a>(ty: &'a Type, wrapper: &str) -> Option<&'a Type> {
    if let Type::Path(type_path) = ty
        && let Some(segment) = type_path.path.segments.last()
        && segment.ident == wrapper
        && let PathArguments::AngleBracketed(args) = &segment.arguments
        && let Some(GenericArgument::Type(inner)) = args.args.first()
    {
        return Some(inner);
    }
    None
}

/// If `ty` is `BTreeMap<K, V>` or `HashMap<K, V>`, return `Some((&K, &V))`.
pub fn unwrap_map_type(ty: &Type) -> Option<(&Type, &Type)> {
    if let Type::Path(type_path) = ty
        && let Some(segment) = type_path.path.segments.last()
        && (segment.ident == "BTreeMap" || segment.ident == "HashMap")
        && let PathArguments::AngleBracketed(args) = &segment.arguments
    {
        let mut iter = args.args.iter().filter_map(|arg| match arg {
            GenericArgument::Type(t) => Some(t),
            _ => None,
        });
        if let (Some(k), Some(v)) = (iter.next(), iter.next()) {
            return Some((k, v));
        }
    }
    None
}

/// Parsed subset of `#[serde(...)]` attributes used for JSON Schema and enum wire names.
#[derive(Debug, Clone, Default)]
pub struct SerdeAttrs {
    pub rename: Option<String>,
    pub rename_all: Option<String>,
    pub flatten: bool,
    pub transparent: bool,
    pub untagged: bool,
    pub skip: bool,
    pub skip_serializing: bool,
    pub default: bool,
    pub tag: Option<String>,
}

/// Parse `#[serde(...)]` attributes on a struct, enum, variant, or field.
pub fn parse_serde_attrs(attrs: &[Attribute]) -> SerdeAttrs {
    let mut out = SerdeAttrs::default();
    for attr in attrs {
        if !attr.path().is_ident("serde") {
            continue;
        }
        let _ = attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("flatten") {
                out.flatten = true;
            } else if meta.path.is_ident("transparent") {
                out.transparent = true;
            } else if meta.path.is_ident("untagged") {
                out.untagged = true;
            } else if meta.path.is_ident("skip") {
                out.skip = true;
            } else if meta.path.is_ident("skip_serializing") {
                out.skip_serializing = true;
            } else if meta.path.is_ident("default") {
                out.default = true;
                // Consume optional `= "path"`
                if meta.input.peek(syn::Token![=]) {
                    let _: syn::Token![=] = meta.input.parse()?;
                    let _: Expr = meta.input.parse()?;
                }
            } else if meta.path.is_ident("rename") {
                if meta.input.peek(syn::Token![=]) {
                    let value = meta.value()?;
                    if let Ok(lit) = value.parse::<syn::LitStr>() {
                        out.rename = Some(lit.value());
                    }
                } else {
                    // `rename(serialize = "...", deserialize = "...")`
                    let _ = meta.parse_nested_meta(|nested| {
                        if nested.path.is_ident("serialize") {
                            let val = nested.value()?;
                            if let Ok(lit) = val.parse::<syn::LitStr>() {
                                out.rename = Some(lit.value());
                            }
                        } else if nested.input.peek(syn::Token![=]) {
                            let val = nested.value()?;
                            let _: Expr = val.parse()?;
                        }
                        Ok(())
                    });
                }
            } else if meta.path.is_ident("rename_all") {
                if let Ok(val) = meta.value()
                    && let Ok(lit) = val.parse::<syn::LitStr>()
                {
                    out.rename_all = Some(lit.value());
                }
            } else if meta.path.is_ident("tag") {
                if let Ok(val) = meta.value()
                    && let Ok(lit) = val.parse::<syn::LitStr>()
                {
                    out.tag = Some(lit.value());
                }
            } else if meta.input.peek(syn::Token![=]) {
                let val = meta.value()?;
                let _: Expr = val.parse()?;
            } else if meta.input.peek(syn::token::Paren) {
                let _ = meta.parse_nested_meta(|_| Ok(()));
            }
            Ok(())
        });
    }
    out
}

/// Evaluate a constant integer expression (literals, unary `-`, binary `+`, `-`, `*`, `/`, `<<`, `>>`,
/// parentheses, and references to already-known integer constants).
pub fn eval_int_expr(expr: &Expr, known_ints: &HashMap<String, i128>) -> Option<i128> {
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Int(lit), ..
        }) => lit.base10_parse::<i128>().ok(),
        Expr::Unary(ExprUnary {
            op: UnOp::Neg(_),
            expr: inner,
            ..
        }) => eval_int_expr(inner, known_ints).map(|v| -v),
        Expr::Paren(ExprParen { expr: inner, .. }) | Expr::Group(ExprGroup { expr: inner, .. }) => {
            eval_int_expr(inner, known_ints)
        }
        Expr::Binary(ExprBinary {
            left, op, right, ..
        }) => {
            let l = eval_int_expr(left, known_ints)?;
            let r = eval_int_expr(right, known_ints)?;
            match op {
                BinOp::Add(_) => l.checked_add(r),
                BinOp::Sub(_) => l.checked_sub(r),
                BinOp::Mul(_) => l.checked_mul(r),
                BinOp::Div(_) => l.checked_div(r),
                BinOp::Shl(_) => u32::try_from(r).ok().and_then(|s| l.checked_shl(s)),
                BinOp::Shr(_) => u32::try_from(r).ok().and_then(|s| l.checked_shr(s)),
                BinOp::BitOr(_) => Some(l | r),
                BinOp::BitAnd(_) => Some(l & r),
                _ => None,
            }
        }
        Expr::Path(ExprPath { path, .. }) => {
            let ident = path.segments.last()?.ident.to_string();
            known_ints.get(&ident).copied()
        }
        _ => None,
    }
}

/// Evaluate a constant string, integer, or boolean literal expression.
pub fn eval_const_expr(
    expr: &Expr,
    known_strs: &HashMap<String, String>,
    known_ints: &HashMap<String, i128>,
) -> Option<String> {
    match expr {
        Expr::Lit(ExprLit { lit, .. }) => match lit {
            Lit::Str(s) => Some(s.value()),
            Lit::Bool(b) => Some(b.value.to_string()),
            Lit::Int(i) => i.base10_parse::<i128>().ok().map(|v| v.to_string()),
            Lit::Float(f) => Some(f.base10_digits().to_owned()),
            _ => None,
        },
        Expr::Path(ExprPath { path, .. }) => {
            let ident = path.segments.last()?.ident.to_string();
            known_strs
                .get(&ident)
                .cloned()
                .or_else(|| known_ints.get(&ident).map(ToString::to_string))
        }
        Expr::Paren(ExprParen { expr: inner, .. }) | Expr::Group(ExprGroup { expr: inner, .. }) => {
            eval_const_expr(inner, known_strs, known_ints)
        }
        _ => eval_int_expr(expr, known_ints).map(|v| v.to_string()),
    }
}

/// Return the clean single-line path text of a `syn::Path` (`crate::foo::Bar` -> `"crate::foo::Bar"`).
pub fn path_to_string(path: &syn::Path) -> String {
    path.segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect::<Vec<_>>()
        .join("::")
}

/// Extract a string literal from an `Expr`, stripping `.to_owned()` / `.into()` / `.to_string()` wrappers.
pub fn extract_str_literal(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Str(s), ..
        }) => Some(s.value()),
        Expr::MethodCall(mc)
            if matches!(
                mc.method.to_string().as_str(),
                "to_owned" | "into" | "to_string" | "as_str"
            ) =>
        {
            extract_str_literal(&mc.receiver)
        }
        Expr::Paren(p) => extract_str_literal(&p.expr),
        Expr::Reference(r) => extract_str_literal(&r.expr),
        _ => None,
    }
}
