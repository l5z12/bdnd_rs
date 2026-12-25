//! Automatic extraction of typed HTTP endpoints, parameters, wire examples, response JSON Schemas,
//! and reusable request item schemas directly from `impl Endpoint for Struct` ASTs.

use crate::config::ApidocConfig;
use crate::docparse::{ResponseCodeDoc, parse_doc_comment};
use crate::scanner::ast_util::{
    eval_const_expr, extract_doc_string, extract_ref_from_doc, extract_str_literal,
    percent_encode_utf8, to_snake_case, type_last_ident, type_to_clean_string, unwrap_option_type,
    unwrap_vec_type,
};
use crate::scanner::constants::DiscoveredConstants;
use crate::scanner::index::CrateIndex;
use crate::scanner::profiles::DiscoveredProfiles;
use crate::scanner::schema::{
    build_named_schema_spec, build_type_schema, extract_schema_properties,
};
use crate::spec::{
    AlgorithmSpec, EncodingSpec, EndpointSpec, ParamLocation, ParamSpec, TypeSchemaSpec,
    ValueSource, WireExample,
};
use proc_macro2::{Delimiter, TokenTree};
use std::collections::{BTreeMap, HashMap, HashSet};
use syn::{
    Expr, ExprIf, ExprMacro, ExprMatch, Fields, ImplItem, ImplItemConst, ImplItemFn, ImplItemType,
    Lit, Pat, Stmt, Type,
};

#[derive(Debug, Clone)]
struct FieldInfo {
    name: String,
    ty_str: String,
    doc_summary: String,
    doc_example: Option<String>,
    is_option: bool,
    is_vec: bool,
    inner_ident: Option<String>,
}

#[derive(Debug, Clone)]
struct RawParam {
    name: String,
    location: ParamLocation,
    field_name: Option<String>,
    ty: String,
    encoding: String,
    required: bool,
    source: ValueSource,
    example: String,
    description: String,
    conditional_branch: bool,
}

/// Discover every `impl Endpoint for Struct` in `index`, returning `(endpoints, reusable_schemas)`.
#[allow(clippy::too_many_arguments)]
pub fn extract_endpoints(
    index: &CrateIndex,
    consts: &DiscoveredConstants,
    profiles: &DiscoveredProfiles,
    encodings: &[EncodingSpec],
    algos: &[AlgorithmSpec],
    cfg: &ApidocConfig,
) -> (Vec<EndpointSpec>, Vec<TypeSchemaSpec>) {
    let type_to_encoding: HashMap<String, String> = encodings
        .iter()
        .filter(|e| !e.rust_type.contains(' '))
        .map(|e| (e.rust_type.clone(), e.id.clone()))
        .collect();

    let fn_to_algo: HashMap<String, (String, String)> = algos
        .iter()
        .map(|a| {
            let fn_short = a.rust_name.rsplit("::").next().unwrap_or(&a.id).to_owned();
            (fn_short, (a.id.clone(), a.summary.clone()))
        })
        .collect();

    let mut endpoints = Vec::new();
    let mut referenced_schema_types: HashSet<String> = HashSet::new();

    for timp in &index.trait_impls {
        if timp.trait_name != "Endpoint" {
            continue;
        }
        let struct_name = timp.self_ty_name.clone();
        let mod_path = timp.module_path.clone();
        let mod_short = mod_path.rsplit("::").next().unwrap_or("api");

        let snake = to_snake_case(&struct_name);
        let short = snake
            .strip_prefix(&format!("{mod_short}_"))
            .filter(|s| !s.is_empty())
            .unwrap_or(&snake);
        let id = format!("{mod_short}.{short}");

        let mut method = "GET".to_owned();
        let mut profile_variant = String::new();
        let mut path = String::new();
        let mut ref_addr = String::new();
        let mut response_ty: Option<Type> = None;
        let mut host_override_fn: Option<&ImplItemFn> = None;
        let mut query_fn: Option<&ImplItemFn> = None;
        let mut body_fn: Option<&ImplItemFn> = None;
        let mut extra_headers_fn: Option<&ImplItemFn> = None;

        for item in &timp.item.items {
            match item {
                ImplItem::Const(ImplItemConst { ident, expr, .. }) => {
                    match ident.to_string().as_str() {
                        "METHOD" => {
                            if let Expr::Path(ep) = expr
                                && let Some(seg) = ep.path.segments.last()
                            {
                                method = seg.ident.to_string();
                            }
                        }
                        "PROFILE" => {
                            if let Expr::Path(ep) = expr
                                && let Some(seg) = ep.path.segments.last()
                            {
                                profile_variant = seg.ident.to_string();
                            }
                        }
                        "PATH" => {
                            if let Some(s) = extract_str_literal(expr) {
                                path = s;
                            }
                        }
                        "REF" => {
                            if let Some(s) = extract_str_literal(expr) {
                                ref_addr = s;
                            }
                        }
                        _ => {}
                    }
                }
                ImplItem::Type(ImplItemType { ident, ty, .. }) if ident == "Response" => {
                    response_ty = Some(ty.clone());
                }
                ImplItem::Fn(func) => match func.sig.ident.to_string().as_str() {
                    "host_override" => host_override_fn = Some(func),
                    "query_params" => query_fn = Some(func),
                    "body" => body_fn = Some(func),
                    "extra_headers" => extra_headers_fn = Some(func),
                    _ => {}
                },
                _ => {}
            }
        }

        let profile_id = profiles
            .variant_to_id
            .get(&profile_variant)
            .cloned()
            .unwrap_or_else(|| "pan-desktop".into());
        let profile_host = profiles
            .variant_to_host
            .get(&profile_variant)
            .cloned()
            .unwrap_or_else(|| "https://pan.baidu.com".into());

        // Extract struct doc, derives & fields
        let (doc_raw, fields, derives_default, is_unit_struct) =
            if let Some(st) = index.structs.get(&struct_name) {
                let doc = extract_doc_string(&st.item.attrs);
                let derives_def = struct_derives_default(&st.item.attrs);
                let is_unit = matches!(st.item.fields, Fields::Unit);
                let mut fmap = BTreeMap::new();
                if let Fields::Named(ref named) = st.item.fields {
                    for f in &named.named {
                        let fname = f.ident.as_ref().expect("named field").to_string();
                        let fdoc = parse_doc_comment(&extract_doc_string(&f.attrs));
                        let opt_inner = unwrap_option_type(&f.ty);
                        let unwrapped_opt = opt_inner.unwrap_or(&f.ty);
                        let vec_inner = unwrap_vec_type(unwrapped_opt);
                        let leaf_ty = vec_inner.unwrap_or(unwrapped_opt);
                        let inner_ident = type_last_ident(leaf_ty);
                        fmap.insert(
                            fname.clone(),
                            FieldInfo {
                                name: fname,
                                ty_str: type_to_clean_string(&f.ty),
                                doc_summary: fdoc.summary,
                                doc_example: fdoc.example,
                                is_option: opt_inner.is_some(),
                                is_vec: vec_inner.is_some(),
                                inner_ident,
                            },
                        );
                    }
                }
                (doc, fmap, derives_def, is_unit)
            } else {
                (String::new(), BTreeMap::new(), false, false)
            };

        let host_override =
            host_override_fn.and_then(|f| extract_host_override(f, profiles, &fields));
        let effective_host = host_override.clone().unwrap_or(profile_host);

        if ref_addr.is_empty() {
            ref_addr = extract_ref_from_doc(&doc_raw);
        }
        if ref_addr.is_empty() {
            let impl_doc = extract_doc_string(&timp.item.attrs);
            ref_addr = extract_ref_from_doc(&impl_doc);
        }

        let parsed_doc = parse_doc_comment(&doc_raw);

        // Collect reusable custom struct/data-enum types referenced by endpoint fields
        for f in fields.values() {
            if let Some(ref ident) = f.inner_ident
                && is_reusable_schema_type(ident, index, consts, &type_to_encoding)
            {
                referenced_schema_types.insert(ident.clone());
            }
        }

        // Walk `query_params()`, `body()`, and `extra_headers()` ASTs
        let mut raw_params = Vec::new();
        let mut ctx = ExtractCtx {
            index,
            mod_path: &mod_path,
            consts,
            type_to_encoding: &type_to_encoding,
            fn_to_algo: &fn_to_algo,
            fields: &fields,
            local_algos: HashMap::new(),
            local_field_aliases: HashMap::new(),
            local_json_fields: HashMap::new(),
            local_const_args: HashMap::new(),
            local_bool_args: HashMap::new(),
            json_map_entries: Vec::new(),
            inline_depth: 0,
            mod_short,
        };

        if let Some(qf) = query_fn {
            ctx.walk_fn_body(qf, true, &mut raw_params);
        }
        if let Some(bf) = body_fn {
            ctx.reset_locals();
            ctx.walk_fn_body(bf, false, &mut raw_params);
        }
        if let Some(hf) = extra_headers_fn {
            ctx.reset_locals();
            ctx.walk_extra_headers(hf, &mut raw_params);
        }

        let params = finalize_params(
            raw_params,
            &fields,
            &parsed_doc.params,
            consts,
            profiles,
            &profile_id,
            &type_to_encoding,
            mod_short,
            cfg,
        );

        let mut required_tokens = profiles
            .default_tokens
            .get(&profile_id)
            .cloned()
            .unwrap_or_default();
        for p in &params {
            if let ValueSource::Token { ref token_id } = p.source
                && !required_tokens.contains(token_id)
            {
                required_tokens.push(token_id.clone());
            }
        }

        let response_schema = response_ty
            .as_ref()
            .and_then(|ty| build_type_schema(ty, index, consts));
        let response_fields = extract_schema_properties(response_schema.as_ref());
        let responses = if parsed_doc.responses.is_empty() {
            synthesize_responses(response_schema.as_ref())
        } else {
            parsed_doc.responses
        };

        let category = cfg
            .module_categories
            .get(mod_short)
            .cloned()
            .unwrap_or_else(|| default_module_category(index, &mod_path, mod_short));

        let wire_example = build_wire_example(
            &method,
            &effective_host,
            &path,
            &params,
            &profile_id,
            profiles,
            consts,
        );

        let rust_snippet = parsed_doc.example.or_else(|| {
            Some(synthesize_rust_snippet(
                mod_short,
                &struct_name,
                &fields,
                &params,
                derives_default,
                is_unit_struct,
                response_schema.as_ref(),
                consts,
            ))
        });

        endpoints.push(EndpointSpec {
            id,
            name: struct_name,
            category,
            module_path: mod_path,
            status: "typed".to_owned(),
            method,
            profile: profile_id,
            path,
            summary: parsed_doc.summary,
            remarks: parsed_doc.remarks,
            returns: parsed_doc.returns,
            responses,
            see_also: parsed_doc.see_also,
            ref_addr: ref_addr.clone(),
            source_bins: ref_addr,
            required_tokens,
            params,
            response_fields,
            response_schema,
            wire_example: Some(wire_example),
            rust_snippet,
        });
    }

    // Build reusable schemas for all referenced custom types (plus nested types discovered inside them)
    let mut schemas: Vec<TypeSchemaSpec> = Vec::new();
    for type_name in referenced_schema_types {
        if let Some(sc) = build_named_schema_spec(&type_name, index, consts) {
            schemas.push(sc);
        }
    }
    schemas.sort_by(|a, b| a.name.cmp(&b.name));

    (endpoints, schemas)
}

fn is_reusable_schema_type(
    ident: &str,
    index: &CrateIndex,
    consts: &DiscoveredConstants,
    type_to_encoding: &HashMap<String, String>,
) -> bool {
    if matches!(
        ident,
        "String"
            | "str"
            | "bool"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "usize"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "isize"
            | "f32"
            | "f64"
            | "Value"
            | "BTreeMap"
            | "HashMap"
    ) {
        return false;
    }
    if type_to_encoding.contains_key(ident) || consts.enum_by_name.contains_key(ident) {
        return false;
    }
    if let Some(st) = index.structs.get(ident) {
        // Skip transparent wrappers without schema structure
        if crate::scanner::ast_util::parse_serde_attrs(&st.item.attrs).transparent {
            return false;
        }
        return true;
    }
    index.enums.contains_key(ident)
}

fn extract_host_override(
    func: &ImplItemFn,
    profiles: &DiscoveredProfiles,
    fields: &BTreeMap<String, FieldInfo>,
) -> Option<String> {
    let stmt = func.block.stmts.last()?;
    let Stmt::Expr(expr, _) = stmt else {
        return None;
    };
    if let Expr::Call(call) = expr
        && let Expr::Path(ep) = &*call.func
        && ep.path.segments.last().is_some_and(|s| s.ident == "Some")
        && let Some(arg) = call.args.first()
    {
        if let Some(url) = extract_str_literal(arg) {
            return Some(url);
        }
        if let Expr::MethodCall(mc) = arg
            && mc.method == "base_url"
            && let Expr::Path(hp) = &*mc.receiver
            && let Some(variant) = hp.path.segments.last().map(|s| s.ident.to_string())
        {
            return profiles.host_urls.get(&variant).cloned();
        }
    }
    // Dynamic `Some(&self.origin)` or `self.server_origin.as_deref()` -> inspect field doc for example origin URL
    let expr_str = quote::quote!(#expr).to_string();
    for fname in find_self_fields_in_tokens(&expr_str) {
        if let Some(fi) = fields.get(&fname)
            && let Some(url) = extract_example_origin(&fi.doc_summary)
        {
            return Some(url);
        }
    }
    None
}

fn extract_example_origin(doc: &str) -> Option<String> {
    for scheme in ["https://", "http://"] {
        if let Some(pos) = doc.find(scheme) {
            let rest = &doc[pos..];
            let end = rest
                .find(|c: char| {
                    c.is_whitespace() || matches!(c, '`' | '"' | '\'' | ')' | ',' | ';')
                })
                .unwrap_or(rest.len());
            let candidate = rest[..end].trim_end_matches('/');
            if candidate.len() > scheme.len() + 2 {
                return Some(candidate.to_owned());
            }
        }
    }
    None
}

fn default_module_category(index: &CrateIndex, mod_path: &str, mod_short: &str) -> String {
    if let Some(m) = index.modules.get(mod_path) {
        let first = parse_doc_comment(&m.doc_raw).summary;
        if !first.is_empty() {
            return first.trim_end_matches('.').to_owned();
        }
    }
    let mut chars = mod_short.chars();
    match chars.next() {
        Some(f) => format!("{}{}", f.to_ascii_uppercase(), chars.as_str()),
        None => "General".to_owned(),
    }
}

struct ExtractCtx<'a> {
    index: &'a CrateIndex,
    mod_path: &'a str,
    consts: &'a DiscoveredConstants,
    type_to_encoding: &'a HashMap<String, String>,
    fn_to_algo: &'a HashMap<String, (String, String)>,
    fields: &'a BTreeMap<String, FieldInfo>,
    /// local var name -> (algorithm_id, summary)
    local_algos: HashMap<String, (String, String)>,
    /// local var name -> struct field name (from `if let Some(x) = self.f` / `match &self.f` / `let joined = ...`)
    local_field_aliases: HashMap<String, String>,
    /// local var name -> list of struct field names referenced in `serde_json::json!({ ... })`
    local_json_fields: HashMap<String, Vec<String>>,
    /// local var name -> constant literal value (passed as argument to a helper fn)
    local_const_args: HashMap<String, String>,
    /// local var name -> boolean literal value (passed as argument to a helper fn)
    local_bool_args: HashMap<String, bool>,
    /// entries inserted via `obj.insert("key", expr)` for `RequestBody::Json(Value::Object(obj))`
    json_map_entries: Vec<(String, Option<String>, bool, Option<String>)>,
    /// Recursion guard for helper-function inlining.
    inline_depth: u8,
    mod_short: &'a str,
}

impl<'a> ExtractCtx<'a> {
    fn reset_locals(&mut self) {
        self.local_algos.clear();
        self.local_field_aliases.clear();
        self.local_json_fields.clear();
        self.local_const_args.clear();
        self.local_bool_args.clear();
        self.json_map_entries.clear();
        self.inline_depth = 0;
    }

    fn walk_fn_body(&mut self, func: &ImplItemFn, is_query: bool, out: &mut Vec<RawParam>) {
        self.walk_stmts(&func.block.stmts, is_query, false, None, out);
    }

    fn walk_extra_headers(&mut self, func: &ImplItemFn, out: &mut Vec<RawParam>) {
        for stmt in &func.block.stmts {
            let expr = match stmt {
                Stmt::Expr(e, _) => e,
                _ => continue,
            };
            self.extract_header_expr(expr, out);
        }
    }

    fn extract_header_expr(&self, expr: &Expr, out: &mut Vec<RawParam>) {
        match expr {
            Expr::Macro(ExprMacro { mac, .. }) if mac.path.is_ident("vec") => {
                if let Ok(tuples) = mac.parse_body_with(
                    syn::punctuated::Punctuated::<Expr, syn::Token![,]>::parse_terminated,
                ) {
                    for t in tuples {
                        self.extract_header_expr(&t, out);
                    }
                }
            }
            Expr::Tuple(tup) if tup.elems.len() == 2 => {
                let Some(header_name) = extract_str_literal(&tup.elems[0]) else {
                    return;
                };
                let val_expr = &tup.elems[1];
                if let Some(field_name) = self.extract_field_ref(val_expr)
                    && let Some(fi) = self.fields.get(&field_name)
                {
                    out.push(RawParam {
                        name: header_name,
                        location: ParamLocation::Header,
                        field_name: Some(fi.name.clone()),
                        ty: fi.ty_str.clone(),
                        encoding: "plain".to_owned(),
                        required: !fi.is_option,
                        source: ValueSource::UserInput,
                        example: fi.doc_example.clone().unwrap_or_default(),
                        description: fi.doc_summary.clone(),
                        conditional_branch: false,
                    });
                } else if let Some(lit) =
                    eval_const_expr(val_expr, &self.consts.const_strs, &self.consts.const_ints)
                {
                    out.push(RawParam {
                        name: header_name,
                        location: ParamLocation::Header,
                        field_name: None,
                        ty: "str".to_owned(),
                        encoding: "plain".to_owned(),
                        required: true,
                        source: ValueSource::Constant { value: lit.clone() },
                        example: lit,
                        description: String::new(),
                        conditional_branch: false,
                    });
                }
            }
            Expr::MethodCall(mc) if mc.method == "push" && mc.args.len() == 1 => {
                self.extract_header_expr(&mc.receiver, out);
                self.extract_header_expr(&mc.args[0], out);
            }
            _ => {}
        }
    }

    fn walk_stmts(
        &mut self,
        stmts: &[Stmt],
        is_query: bool,
        conditional: bool,
        else_guard: Option<&str>,
        out: &mut Vec<RawParam>,
    ) {
        for stmt in stmts {
            match stmt {
                Stmt::Local(local) => {
                    if let Some(init) = &local.init {
                        self.handle_local(
                            local,
                            &init.expr,
                            is_query,
                            conditional,
                            else_guard,
                            out,
                        );
                    }
                }
                Stmt::Expr(expr, _) => {
                    self.walk_expr(expr, is_query, conditional, else_guard, out);
                }
                _ => {}
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_local(
        &mut self,
        local: &syn::Local,
        init_expr: &Expr,
        is_query: bool,
        conditional: bool,
        else_guard: Option<&str>,
        out: &mut Vec<RawParam>,
    ) {
        let Some(var_name) = pat_first_ident(&local.pat) else {
            return;
        };
        // `let sign = compute_xxx(...)` or `let mut query = build_helper(...)`
        if let Expr::Call(call) = init_expr
            && let Expr::Path(ep) = &*call.func
            && let Some(fn_name) = ep.path.segments.last().map(|s| s.ident.to_string())
        {
            if let Some(info) = self.fn_to_algo.get(&fn_name) {
                self.local_algos.insert(var_name, info.clone());
                return;
            }
            if self.try_inline_helper(&fn_name, &call.args, is_query, conditional, else_guard, out)
            {
                return;
            }
        }
        // `let kvs = serde_json::json!({ ... })`
        if let Expr::Macro(ExprMacro { mac, .. }) = init_expr {
            if mac.path.segments.last().is_some_and(|s| s.ident == "json") {
                let referenced = find_self_fields_in_tokens(&mac.tokens.to_string());
                self.local_json_fields
                    .insert(var_name.clone(), referenced.clone());
                if referenced.len() == 1 {
                    self.local_field_aliases
                        .insert(var_name, referenced[0].clone());
                }
                return;
            }
            if mac
                .path
                .segments
                .last()
                .is_some_and(|s| s.ident == "format")
            {
                let tokens = mac.tokens.to_string();
                if let Some(f) = find_self_fields_in_tokens(&tokens).into_iter().next() {
                    self.local_field_aliases.insert(var_name, f);
                    return;
                }
            }
        }
        // `let joined = types.iter()...` where `types` aliases a field
        let expr_str = quote::quote!(#init_expr).to_string();
        if let Some(f) = find_self_fields_in_tokens(&expr_str).into_iter().next() {
            self.local_field_aliases.insert(var_name, f);
            return;
        }
        for (alias, field_name) in &self.local_field_aliases {
            if ident_in_tokens(&expr_str, alias) {
                self.local_field_aliases
                    .insert(var_name, field_name.clone());
                return;
            }
        }
        if let Some(f) = self.extract_field_ref(init_expr) {
            self.local_field_aliases.insert(var_name, f);
        }
    }

    fn try_inline_helper(
        &mut self,
        fn_name: &str,
        args: &syn::punctuated::Punctuated<Expr, syn::Token![,]>,
        is_query: bool,
        conditional: bool,
        else_guard: Option<&str>,
        out: &mut Vec<RawParam>,
    ) -> bool {
        if self.inline_depth >= 4 {
            return false;
        }
        let Some(helper) = self.index.free_fns.iter().find(|f| {
            f.module_path == self.mod_path
                && !matches!(f.item.vis, syn::Visibility::Public(_))
                && f.item.sig.ident == fn_name
        }) else {
            return false;
        };

        let saved_aliases = self.local_field_aliases.clone();
        let saved_consts = self.local_const_args.clone();
        let saved_bools = self.local_bool_args.clone();
        let saved_algos = self.local_algos.clone();
        self.inline_depth += 1;

        for (p_arg, c_arg) in helper.item.sig.inputs.iter().zip(args.iter()) {
            let syn::FnArg::Typed(pt) = p_arg else {
                continue;
            };
            let Some(pname) = pat_first_ident(&pt.pat) else {
                continue;
            };
            let inner_arg = match c_arg {
                Expr::Reference(r) => &*r.expr,
                other => other,
            };
            if let Expr::Lit(el) = inner_arg
                && let Lit::Bool(b) = &el.lit
            {
                self.local_bool_args.insert(pname, b.value);
            } else if let Some(s) =
                eval_const_expr(inner_arg, &self.consts.const_strs, &self.consts.const_ints)
            {
                self.local_const_args.insert(pname, s);
            } else if let Some(f) = self.extract_field_ref(inner_arg).or_else(|| {
                let ts = quote::quote!(#inner_arg).to_string();
                find_self_fields_in_tokens(&ts).into_iter().next()
            }) {
                self.local_field_aliases.insert(pname, f);
            }
        }

        let helper_stmts = helper.item.block.stmts.clone();
        self.walk_stmts(&helper_stmts, is_query, conditional, else_guard, out);

        self.inline_depth -= 1;
        self.local_field_aliases = saved_aliases;
        self.local_const_args = saved_consts;
        self.local_bool_args = saved_bools;
        self.local_algos = saved_algos;
        true
    }

    fn walk_expr(
        &mut self,
        expr: &Expr,
        is_query: bool,
        conditional: bool,
        else_guard: Option<&str>,
        out: &mut Vec<RawParam>,
    ) {
        match expr {
            Expr::MethodCall(mc) => {
                // Walk receiver chain first so parameter order matches source code.
                self.walk_expr(&mc.receiver, is_query, conditional, else_guard, out);
                let method = mc.method.to_string();
                match method.as_str() {
                    "push" | "push_bool" | "push_opt" | "push_json" | "push_csv" => {
                        if mc.args.len() >= 2
                            && let Some(key) = extract_str_literal(&mc.args[0])
                        {
                            self.record_push(
                                &method,
                                &key,
                                &mc.args[1],
                                is_query,
                                conditional,
                                else_guard,
                                out,
                            );
                        } else if method == "push"
                            && mc.args.len() == 1
                            && let Expr::Tuple(tup) = &mc.args[0]
                            && tup.elems.len() == 2
                        {
                            // e.g. `pairs.push((Cow::Borrowed("sig"), sig))` inside `sign_sapi_form`
                            if let Some(key) = extract_cow_or_str_literal(&tup.elems[0]) {
                                self.record_push(
                                    "push",
                                    &key,
                                    &tup.elems[1],
                                    is_query,
                                    conditional,
                                    else_guard,
                                    out,
                                );
                            }
                        }
                    }
                    "extend_map" | "extend_opt_map" => {
                        if let Some(arg) = mc.args.first()
                            && let Some(fname) = self.extract_field_ref(arg)
                            && let Some(fi) = self.fields.get(&fname)
                        {
                            let base_loc = if is_query {
                                ParamLocation::Query
                            } else {
                                ParamLocation::Form
                            };
                            out.push(RawParam {
                                name: fi.name.clone(),
                                location: base_loc,
                                field_name: Some(fi.name.clone()),
                                ty: fi.ty_str.clone(),
                                encoding: "plain".to_owned(),
                                required: false,
                                source: ValueSource::UserInput,
                                example: fi.doc_example.clone().unwrap_or_default(),
                                description: fi.doc_summary.clone(),
                                conditional_branch: true,
                            });
                        }
                    }
                    "insert" if !is_query && mc.args.len() >= 2 => {
                        if let Some(key) = extract_str_literal(&mc.args[0]) {
                            let val_arg = &mc.args[1];
                            let fname = self.extract_field_ref(val_arg).or_else(|| {
                                let tokens = quote::quote!(#val_arg).to_string();
                                find_self_fields_in_tokens(&tokens)
                                    .into_iter()
                                    .next()
                                    .or_else(|| self.find_alias_in_tokens(&tokens))
                            });
                            let const_val = if fname.is_none() {
                                eval_json_macro_literal(val_arg, self.consts)
                            } else {
                                None
                            };
                            let resolved_fname = fname.or_else(|| {
                                const_val
                                    .as_deref()
                                    .filter(|v| v == &"true" || v == &"1")
                                    .and(else_guard)
                                    .filter(|gf| {
                                        self.fields.get(*gf).is_some_and(|fi| fi.ty_str == "bool")
                                    })
                                    .map(str::to_owned)
                            });
                            self.json_map_entries.push((
                                key,
                                resolved_fname,
                                conditional,
                                const_val,
                            ));
                        }
                    }
                    _ => {}
                }
            }
            Expr::Try(t) => self.walk_expr(&t.expr, is_query, conditional, else_guard, out),
            Expr::Block(b) => {
                self.walk_stmts(&b.block.stmts, is_query, conditional, else_guard, out);
            }
            Expr::If(eif) => self.walk_if(eif, is_query, conditional, out),
            Expr::Match(em) => self.walk_match(em, is_query, out),
            Expr::Call(call) => {
                if let Expr::Path(ep) = &*call.func
                    && let Some(ident) = ep.path.segments.last().map(|s| s.ident.to_string())
                {
                    if ident == "Ok"
                        && let Some(first) = call.args.first()
                    {
                        self.handle_ok_return(first, is_query, out);
                    } else {
                        self.try_inline_helper(
                            &ident,
                            &call.args,
                            is_query,
                            conditional,
                            else_guard,
                            out,
                        );
                    }
                }
            }
            _ => {}
        }
    }

    fn walk_if(&mut self, eif: &ExprIf, is_query: bool, outer_cond: bool, out: &mut Vec<RawParam>) {
        // Respect known boolean arguments passed to helper functions (e.g. `if include_device_type`).
        if let Expr::Path(ep) = &*eif.cond
            && let Some(ident) = ep.path.segments.last().map(|s| s.ident.to_string())
            && let Some(&flag) = self.local_bool_args.get(&ident)
        {
            if flag {
                self.walk_stmts(&eif.then_branch.stmts, is_query, outer_cond, None, out);
            } else if let Some((_, ref else_expr)) = eif.else_branch {
                self.walk_expr(else_expr, is_query, outer_cond, None, out);
            }
            return;
        }

        let saved_aliases = self.local_field_aliases.clone();
        let mut guard_field: Option<String> = None;

        if let Expr::Let(elet) = &*eif.cond {
            if let (Pat::Tuple(pat_tup), Expr::Tuple(expr_tup)) = (&*elet.pat, &*elet.expr) {
                for (p, e) in pat_tup.elems.iter().zip(expr_tup.elems.iter()) {
                    if let (Some(alias), Some(field_name)) =
                        (pat_first_ident(p), self.extract_field_ref(e))
                    {
                        if guard_field.is_none() {
                            guard_field = Some(field_name.clone());
                        }
                        self.local_field_aliases.insert(alias, field_name);
                    }
                }
            } else if let Some(field_name) = self.extract_field_ref(&elet.expr) {
                guard_field = Some(field_name.clone());
                if let Some(alias) = pat_first_ident(&elet.pat) {
                    self.local_field_aliases.insert(alias, field_name);
                }
            }
        } else {
            let cond_expr = &eif.cond;
            let cond_str = quote::quote!(#cond_expr).to_string();
            guard_field = find_self_fields_in_tokens(&cond_str)
                .into_iter()
                .next()
                .or_else(|| self.find_alias_in_tokens(&cond_str));
        }

        let guard_ref = guard_field.as_deref();
        self.walk_stmts(&eif.then_branch.stmts, is_query, true, guard_ref, out);

        self.local_field_aliases = saved_aliases;
        if let Some((_, ref else_expr)) = eif.else_branch {
            self.walk_expr(else_expr, is_query, outer_cond || true, guard_ref, out);
        }
    }

    fn walk_match(&mut self, em: &ExprMatch, is_query: bool, out: &mut Vec<RawParam>) {
        let matched_field = self.extract_field_ref(&em.expr);
        for arm in &em.arms {
            let saved_aliases = self.local_field_aliases.clone();
            if let Some(ref mf) = matched_field
                && let Some(alias) = pat_first_ident(&arm.pat)
            {
                self.local_field_aliases.insert(alias, mf.clone());
            }
            self.walk_expr(&arm.body, is_query, true, matched_field.as_deref(), out);
            self.local_field_aliases = saved_aliases;
        }
    }

    fn handle_ok_return(&mut self, expr: &Expr, is_query: bool, out: &mut Vec<RawParam>) {
        let Expr::Call(call) = expr else {
            // `Ok(RequestBody::RawBytes { ... })`
            if let Expr::Struct(es) = expr
                && es
                    .path
                    .segments
                    .last()
                    .is_some_and(|s| s.ident == "RawBytes")
            {
                self.handle_raw_bytes(out);
            }
            return;
        };
        let Expr::Path(ep) = &*call.func else {
            return;
        };
        let seg = ep.path.segments.last().map(|s| s.ident.to_string());
        match seg.as_deref() {
            Some("Json") if !is_query => {
                if let Some(arg) = call.args.first() {
                    self.handle_json_body(arg, out);
                }
            }
            Some("RawBytes") if !is_query => {
                self.handle_raw_bytes(out);
            }
            Some(other) if !is_query => {
                self.try_inline_helper(other, &call.args, is_query, false, None, out);
            }
            _ => {}
        }
    }

    fn handle_json_body(&mut self, expr: &Expr, out: &mut Vec<RawParam>) {
        // Case 1: `serde_json::json!({ "k": self.f, ... })`
        if let Expr::Macro(ExprMacro { mac, .. }) = expr
            && mac.path.segments.last().is_some_and(|s| s.ident == "json")
            && let Some(entries) = parse_json_macro_object(&mac.tokens)
        {
            for (key, rhs_tokens) in entries {
                let field_name = find_self_fields_in_tokens(&rhs_tokens)
                    .into_iter()
                    .next()
                    .or_else(|| self.find_alias_in_tokens(&rhs_tokens));
                if let Some(ref fn_) = field_name
                    && let Some(fi) = self.fields.get(fn_)
                {
                    out.push(RawParam {
                        name: key,
                        location: ParamLocation::JsonBody,
                        field_name,
                        ty: fi.ty_str.clone(),
                        encoding: "json_body".to_owned(),
                        required: !fi.is_option,
                        source: ValueSource::UserInput,
                        example: fi.doc_example.clone().unwrap_or_default(),
                        description: fi.doc_summary.clone(),
                        conditional_branch: false,
                    });
                } else if let Some(lit_val) = parse_json_rhs_literal(&rhs_tokens) {
                    out.push(RawParam {
                        name: key,
                        location: ParamLocation::JsonBody,
                        field_name: None,
                        ty: "str".to_owned(),
                        encoding: "plain".to_owned(),
                        required: true,
                        source: ValueSource::Constant {
                            value: lit_val.clone(),
                        },
                        example: lit_val,
                        description: String::new(),
                        conditional_branch: false,
                    });
                } else {
                    let fallback_fn = self.fields.contains_key(&key).then(|| key.clone());
                    let (ty, required, description, example) = if let Some(ref fn_) = fallback_fn
                        && let Some(fi) = self.fields.get(fn_)
                    {
                        (
                            fi.ty_str.clone(),
                            !fi.is_option,
                            fi.doc_summary.clone(),
                            fi.doc_example.clone().unwrap_or_default(),
                        )
                    } else {
                        (
                            "serde_json::Value".to_owned(),
                            true,
                            String::new(),
                            String::new(),
                        )
                    };
                    out.push(RawParam {
                        name: key,
                        location: ParamLocation::JsonBody,
                        field_name: fallback_fn,
                        ty,
                        encoding: "json_body".to_owned(),
                        required,
                        source: ValueSource::UserInput,
                        example,
                        description,
                        conditional_branch: false,
                    });
                }
            }
            return;
        }

        // Case 2: `serde_json::Value::Object(obj)` populated via `obj.insert(...)`
        if !self.json_map_entries.is_empty() {
            let entries = self.json_map_entries.clone();
            for (key, field_name, cond, const_val) in entries {
                if let Some(ref fn_) = field_name
                    && let Some(fi) = self.fields.get(fn_)
                {
                    out.push(RawParam {
                        name: key,
                        location: ParamLocation::JsonBody,
                        field_name,
                        ty: fi.ty_str.clone(),
                        encoding: "json_body".to_owned(),
                        required: !fi.is_option && !cond,
                        source: ValueSource::UserInput,
                        example: fi.doc_example.clone().unwrap_or_default(),
                        description: fi.doc_summary.clone(),
                        conditional_branch: cond,
                    });
                } else if let Some(cv) = const_val {
                    out.push(RawParam {
                        name: key,
                        location: ParamLocation::JsonBody,
                        field_name: None,
                        ty: "str".to_owned(),
                        encoding: "plain".to_owned(),
                        required: !cond,
                        source: ValueSource::Constant { value: cv.clone() },
                        example: cv,
                        description: String::new(),
                        conditional_branch: cond,
                    });
                } else {
                    out.push(RawParam {
                        name: key,
                        location: ParamLocation::JsonBody,
                        field_name: None,
                        ty: "serde_json::Value".to_owned(),
                        encoding: "json_body".to_owned(),
                        required: !cond,
                        source: ValueSource::UserInput,
                        example: String::new(),
                        description: String::new(),
                        conditional_branch: cond,
                    });
                }
            }
            return;
        }

        // Case 3: Whole struct field (`self.payload.clone()`, `serde_json::to_value(&self.items)?`)
        let expr_str = quote::quote!(#expr).to_string();
        let field_name = find_self_fields_in_tokens(&expr_str)
            .into_iter()
            .next()
            .or_else(|| self.fields.keys().next().cloned());
        if let Some(fn_) = field_name
            && let Some(fi) = self.fields.get(&fn_)
        {
            let wire_name = if fi.name == "json_body" {
                "body".to_owned()
            } else {
                fi.name.clone()
            };
            out.push(RawParam {
                name: wire_name,
                location: ParamLocation::JsonBody,
                field_name: Some(fi.name.clone()),
                ty: fi.ty_str.clone(),
                encoding: "json_body".to_owned(),
                required: !fi.is_option,
                source: ValueSource::UserInput,
                example: fi.doc_example.clone().unwrap_or_default(),
                description: fi.doc_summary.clone(),
                conditional_branch: false,
            });
        }
    }

    fn handle_raw_bytes(&mut self, out: &mut Vec<RawParam>) {
        // Bind to the `Vec<u8>` or `Option<Vec<u8>>` field on the struct.
        let byte_field = self
            .fields
            .values()
            .find(|f| f.ty_str.contains("Vec<u8>"))
            .or_else(|| self.fields.values().next());
        if let Some(fi) = byte_field {
            out.push(RawParam {
                name: fi.name.clone(),
                location: ParamLocation::RawBytes,
                field_name: Some(fi.name.clone()),
                ty: fi.ty_str.clone(),
                encoding: "raw_bytes".to_owned(),
                required: !fi.is_option,
                source: ValueSource::UserInput,
                example: fi.doc_example.clone().unwrap_or_default(),
                description: fi.doc_summary.clone(),
                conditional_branch: false,
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn record_push(
        &self,
        method: &str,
        key: &str,
        val_expr: &Expr,
        is_query: bool,
        conditional: bool,
        _guard_field: Option<&str>,
        out: &mut Vec<RawParam>,
    ) {
        let base_loc = if is_query {
            ParamLocation::Query
        } else {
            ParamLocation::Form
        };

        // 1. Local computed algorithm variable (e.g., `let sig = compute_passport_sig(...)`)
        if let Expr::Path(ep) = val_expr
            && let Some(ident) = ep.path.segments.last().map(|s| s.ident.to_string())
        {
            if let Some((algo_id, algo_summary)) = self.local_algos.get(&ident) {
                out.push(RawParam {
                    name: key.to_owned(),
                    location: base_loc,
                    field_name: None,
                    ty: "String".to_owned(),
                    encoding: "plain".to_owned(),
                    required: true,
                    source: ValueSource::ComputedBy {
                        algorithm_id: algo_id.clone(),
                    },
                    example: String::new(),
                    description: algo_summary.clone(),
                    conditional_branch: false,
                });
                return;
            }
            if let Some(lit_val) = self.local_const_args.get(&ident) {
                let loc = if is_query && !conditional {
                    ParamLocation::FixedQuery
                } else {
                    base_loc
                };
                out.push(RawParam {
                    name: key.to_owned(),
                    location: loc,
                    field_name: None,
                    ty: "str".to_owned(),
                    encoding: "plain".to_owned(),
                    required: !conditional,
                    source: ValueSource::Constant {
                        value: lit_val.clone(),
                    },
                    example: lit_val.clone(),
                    description: String::new(),
                    conditional_branch: conditional,
                });
                return;
            }
        }

        // 2. Local `serde_json::json!({ ... })` binding (`XpanDeviceSetExt`'s `ext_kvs`)
        if let Expr::Reference(r) = val_expr
            && let Expr::Path(ep) = &*r.expr
            && let Some(ident) = ep.path.segments.last().map(|s| s.ident.to_string())
            && let Some(ref_fields) = self.local_json_fields.get(&ident)
        {
            let desc = ref_fields
                .iter()
                .filter_map(|fn_| self.fields.get(fn_))
                .map(|fi| format!("`{}`: {}", fi.name, fi.doc_summary))
                .collect::<Vec<_>>()
                .join(" ");
            out.push(RawParam {
                name: key.to_owned(),
                location: base_loc,
                field_name: None,
                ty: "serde_json::Value".to_owned(),
                encoding: if is_query {
                    "json_in_query".into()
                } else {
                    "json_in_form".into()
                },
                required: true,
                source: ValueSource::UserInput,
                example: String::new(),
                description: desc,
                conditional_branch: false,
            });
            return;
        }

        // 3. Inline `if self.flag { "a" } else { "b" }`
        if let Expr::If(eif) = val_expr {
            let cond_expr = &eif.cond;
            let cond_str = quote::quote!(#cond_expr).to_string();
            let flag_field = find_self_fields_in_tokens(&cond_str).into_iter().next();
            let then_lit = extract_block_str_lit(&eif.then_branch);
            let else_lit = eif
                .else_branch
                .as_ref()
                .and_then(|(_, e)| extract_expr_or_block_str_lit(e));
            let desc = flag_field
                .as_deref()
                .and_then(|f| self.fields.get(f))
                .map(|fi| fi.doc_summary.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| match (then_lit.as_deref(), else_lit.as_deref()) {
                    (Some(a), Some(b)) => format!("Conditional selector (`{a}` or `{b}`)."),
                    _ => format!("Conditional parameter (`{key}`)."),
                });
            out.push(RawParam {
                name: key.to_owned(),
                location: base_loc,
                field_name: flag_field,
                ty: "String".to_owned(),
                encoding: "plain".to_owned(),
                required: true,
                source: ValueSource::UserInput,
                example: then_lit.unwrap_or_default(),
                description: desc,
                conditional_branch: false,
            });
            return;
        }

        // 4. Direct or aliased struct field reference (including `format!("[{joined}]")`)
        if let Some(field_name) = self.extract_field_ref(val_expr).or_else(|| {
            if method == "push_json" {
                let tokens = quote::quote!(#val_expr).to_string();
                find_self_fields_in_tokens(&tokens).into_iter().next()
            } else if let Expr::Macro(ExprMacro { mac, .. }) = val_expr
                && mac.path.is_ident("format")
            {
                let tokens = mac.tokens.to_string();
                for (alias, fn_) in &self.local_field_aliases {
                    if tokens.contains(alias.as_str()) {
                        return Some(fn_.clone());
                    }
                }
                None
            } else {
                None
            }
        }) && let Some(fi) = self.fields.get(&field_name)
        {
            let is_opt_push = method == "push_opt";
            let is_json_format =
                matches!(val_expr, Expr::Macro(m) if m.mac.path.is_ident("format"));
            let encoding = if method == "push_json" || is_json_format {
                if is_query {
                    "json_in_query".to_owned()
                } else {
                    "json_in_form".to_owned()
                }
            } else if method == "push_csv" {
                "csv_list".to_owned()
            } else {
                infer_encoding_for_field(key, fi, self.type_to_encoding)
            };

            let required = !fi.is_option && !is_opt_push && !conditional;
            let source = infer_dynamic_source(key, fi, self.mod_short);
            out.push(RawParam {
                name: key.to_owned(),
                location: base_loc,
                field_name: Some(fi.name.clone()),
                ty: fi.ty_str.clone(),
                encoding,
                required,
                source,
                example: fi.doc_example.clone().unwrap_or_default(),
                description: fi.doc_summary.clone(),
                conditional_branch: conditional,
            });
            return;
        }

        // 5. Enum constant or literal value
        if let Some((const_id, wire_val)) = self.try_eval_enum_variant(val_expr) {
            let loc = if is_query && !conditional {
                ParamLocation::FixedQuery
            } else {
                base_loc
            };
            let desc = self
                .consts
                .specs
                .iter()
                .find(|c| c.id == const_id)
                .map(|c| c.description.clone())
                .unwrap_or_default();
            out.push(RawParam {
                name: key.to_owned(),
                location: loc,
                field_name: None,
                ty: "str".to_owned(),
                encoding: "plain".to_owned(),
                required: !conditional,
                source: ValueSource::ConstRef { const_id },
                example: wire_val,
                description: desc,
                conditional_branch: conditional,
            });
            return;
        }

        let lit_val = eval_const_expr(val_expr, &self.consts.const_strs, &self.consts.const_ints)
            .unwrap_or_default();
        let const_doc = if let Expr::Path(ep) = val_expr
            && let Some(ident) = ep.path.segments.last().map(|s| s.ident.to_string())
        {
            self.consts
                .const_docs
                .get(&ident)
                .cloned()
                .unwrap_or_default()
        } else {
            String::new()
        };

        // Check if this is a conditional flag guarded by `if self.bool_field { push(key, 1) }`
        if conditional
            && let Some(gf) = _guard_field
            && let Some(fi) = self.fields.get(gf)
            && fi.ty_str == "bool"
            && (lit_val == "1" || lit_val == "true")
        {
            out.push(RawParam {
                name: key.to_owned(),
                location: base_loc,
                field_name: Some(fi.name.clone()),
                ty: "bool".to_owned(),
                encoding: "plain".to_owned(),
                required: false,
                source: ValueSource::UserInput,
                example: lit_val,
                description: fi.doc_summary.clone(),
                conditional_branch: true,
            });
            return;
        }

        let loc = if is_query && !conditional {
            ParamLocation::FixedQuery
        } else {
            base_loc
        };
        let encoding = if lit_val.contains(',')
            && lit_val
                .split(',')
                .all(|seg| !seg.is_empty() && seg.bytes().all(|b| b.is_ascii_digit()))
        {
            "csv_list".to_owned()
        } else {
            "plain".to_owned()
        };
        let source =
            resolve_const_ref_by_key_val(key, &lit_val, self.consts).unwrap_or_else(|| {
                ValueSource::Constant {
                    value: lit_val.clone(),
                }
            });
        out.push(RawParam {
            name: key.to_owned(),
            location: loc,
            field_name: None,
            ty: "str".to_owned(),
            encoding,
            required: !conditional,
            source,
            example: lit_val,
            description: const_doc,
            conditional_branch: conditional,
        });
    }

    fn find_alias_in_tokens(&self, tokens: &str) -> Option<String> {
        self.local_field_aliases
            .iter()
            .find(|(alias, _)| ident_in_tokens(tokens, alias))
            .map(|(_, field)| field.clone())
    }

    fn extract_field_ref(&self, expr: &Expr) -> Option<String> {
        match expr {
            Expr::Field(ef) => {
                if let Expr::Path(ep) = &*ef.base
                    && ep.path.is_ident("self")
                    && let syn::Member::Named(id) = &ef.member
                {
                    return Some(id.to_string());
                }
                None
            }
            Expr::Reference(r) => self.extract_field_ref(&r.expr),
            Expr::Paren(p) => self.extract_field_ref(&p.expr),
            Expr::Cast(c) => self.extract_field_ref(&c.expr),
            Expr::Try(t) => self.extract_field_ref(&t.expr),
            Expr::Index(idx) => self.extract_field_ref(&idx.expr),
            Expr::MethodCall(mc) => self.extract_field_ref(&mc.receiver),
            Expr::Call(call) => {
                for arg in &call.args {
                    if let Some(f) = self.extract_field_ref(arg) {
                        return Some(f);
                    }
                }
                None
            }
            Expr::Macro(ExprMacro { mac, .. }) => {
                let ts = mac.tokens.to_string();
                find_self_fields_in_tokens(&ts)
                    .into_iter()
                    .next()
                    .or_else(|| self.find_alias_in_tokens(&ts))
            }
            Expr::Path(ep) => {
                let ident = ep.path.segments.last()?.ident.to_string();
                self.local_field_aliases.get(&ident).cloned()
            }
            _ => None,
        }
    }

    fn try_eval_enum_variant(&self, expr: &Expr) -> Option<(String, String)> {
        let Expr::Path(ep) = expr else {
            return None;
        };
        if ep.path.segments.len() < 2 {
            return None;
        }
        let len = ep.path.segments.len();
        let enum_name = ep.path.segments[len - 2].ident.to_string();
        let variant_name = ep.path.segments[len - 1].ident.to_string();
        self.consts
            .enum_variants
            .get(&(enum_name, variant_name))
            .cloned()
    }
}

fn infer_encoding_for_field(
    wire_name: &str,
    fi: &FieldInfo,
    type_to_encoding: &HashMap<String, String>,
) -> String {
    if let Some(ref inner) = fi.inner_ident
        && let Some(enc_id) = type_to_encoding.get(inner)
    {
        return enc_id.clone();
    }
    if fi.inner_ident.as_deref() == Some("FileMetasSelector") {
        return "json_in_form".to_owned();
    }
    let doc_lower = fi.doc_summary.to_ascii_lowercase();
    if doc_lower.contains("comma-separated") {
        return "csv_list".to_owned();
    }
    if fi.inner_ident.as_deref() == Some("String")
        && (matches!(
            wire_name,
            "key" | "key_word" | "query" | "source_url" | "item_url" | "sekey" | "randsk" | "url"
        ) || doc_lower.contains("percent-encoded")
            || doc_lower.contains("utf-8"))
    {
        return "url_percent_utf8".to_owned();
    }
    "plain".to_owned()
}

fn infer_dynamic_source(key: &str, fi: &FieldInfo, mod_short: &str) -> ValueSource {
    match key {
        "bdstoken" => {
            return ValueSource::Token {
                token_id: "bdstoken".into(),
            };
        }
        "vip" | "vip_type" => {
            return ValueSource::Token {
                token_id: "vip".into(),
            };
        }
        "uploadid" => {
            return ValueSource::Token {
                token_id: "uploadid".into(),
            };
        }
        "sekey" | "randsk" => {
            return ValueSource::Token {
                token_id: "randsk".into(),
            };
        }
        "priviledge_id" => {
            return ValueSource::Token {
                token_id: "priviledge_id".into(),
            };
        }
        "device_id" | "device_token" => {
            return ValueSource::Token {
                token_id: "device_id".into(),
            };
        }
        "bduss" => {
            return ValueSource::Token {
                token_id: "bduss".into(),
            };
        }
        "ptoken" => {
            return ValueSource::Token {
                token_id: "ptoken".into(),
            };
        }
        _ => {}
    }
    if matches!(mod_short, "upload" | "ostp" | "enterprise")
        && (matches!(key, "slice-md5" | "block_list")
            || fi.name == "part_info"
            || fi.doc_summary.contains("compute_slice_md5")
            || fi.doc_summary.contains("upload_chunk_size"))
    {
        return ValueSource::ComputedBy {
            algorithm_id: "upload_chunk_size".into(),
        };
    }
    ValueSource::UserInput
}

fn resolve_const_ref_by_key_val(
    key: &str,
    val: &str,
    consts: &DiscoveredConstants,
) -> Option<ValueSource> {
    let target_ty = match key {
        "app_id" | "appid" | "tkappid" => "AppId",
        "type" => "PrivilegeType",
        _ => return None,
    };
    consts
        .specs
        .iter()
        .find(|c| c.ty == target_ty && c.value == val)
        .map(|c| ValueSource::ConstRef {
            const_id: c.id.clone(),
        })
}

#[allow(clippy::too_many_arguments)]
fn finalize_params(
    raw_params: Vec<RawParam>,
    fields: &BTreeMap<String, FieldInfo>,
    doc_params: &BTreeMap<String, String>,
    consts: &DiscoveredConstants,
    profiles: &DiscoveredProfiles,
    profile_id: &str,
    type_to_encoding: &HashMap<String, String>,
    mod_short: &str,
    cfg: &ApidocConfig,
) -> Vec<ParamSpec> {
    // 1. Merge multi-key branches bound to the exact same struct field (e.g., `target / fsids`,
    //    `switch_on / switch_off`, `fid / fidlist`).
    let mut merged: Vec<RawParam> = Vec::new();
    let mut by_field_loc: HashMap<(String, ParamLocation), usize> = HashMap::new();

    for rp in raw_params {
        if let Some(ref fn_) = rp.field_name
            && rp.conditional_branch
        {
            // Check if another branch already emitted a different wire key for this exact field.
            let key = (fn_.clone(), rp.location);
            if let Some(&idx) = by_field_loc.get(&key) {
                let existing = &mut merged[idx];
                if existing.name != rp.name {
                    existing.name = format!("{} / {}", existing.name, rp.name);
                    existing.required = fields.get(fn_).is_some_and(|fi| !fi.is_option);
                    if rp.encoding == "json_in_form" || rp.encoding == "json_in_query" {
                        existing.encoding = rp.encoding;
                    }
                    continue;
                }
            } else {
                by_field_loc.insert(key, merged.len());
            }
        }
        // Skip deduplicated exact same (name, location)
        if merged
            .iter()
            .any(|m| m.name == rp.name && m.location == rp.location)
        {
            continue;
        }
        merged.push(rp);
    }

    // Drop conditional `method=batch` fixed helper when paired with `fid / fidlist`.
    if merged.iter().any(|p| p.name == "fid / fidlist") {
        merged.retain(|p| !(p.name == "method" && p.conditional_branch && p.example == "batch"));
    }

    // 2. Partition `FixedQuery` first, then dynamic params, filling examples & descriptions.
    let (mut fixed, mut rest): (Vec<RawParam>, Vec<RawParam>) = merged
        .into_iter()
        .partition(|p| p.location == ParamLocation::FixedQuery);
    fixed.append(&mut rest);

    let mut out = Vec::with_capacity(fixed.len());
    for mut rp in fixed {
        // Fill fallback example value if empty
        if rp.example.is_empty() {
            rp.example =
                synthesize_param_example(&rp, fields, consts, profiles, profile_id, mod_short);
        }
        // Ensure encoding is accurate if type matches registered newtype
        if rp.encoding == "plain"
            && let Some(ref fn_) = rp.field_name
            && let Some(fi) = fields.get(fn_)
            && let Some(ref inner) = fi.inner_ident
            && let Some(enc_id) = type_to_encoding.get(inner)
        {
            rp.encoding = enc_id.clone();
        }
        // Fill missing description from doc_params -> apidoc.toml [param_docs] -> generic fallback
        if rp.description.is_empty()
            && let Some(d) = doc_params.get(&rp.name)
        {
            rp.description = d.clone();
        }
        if rp.description.is_empty() {
            let exact = format!("{}={}", rp.name, rp.example);
            if let Some(d) = cfg
                .param_docs
                .get(&exact)
                .or_else(|| cfg.param_docs.get(&rp.name))
            {
                rp.description = d.clone();
            }
        }
        if rp.description.is_empty() {
            rp.description = default_param_description(&rp);
        }

        out.push(ParamSpec {
            name: rp.name,
            location: rp.location,
            ty: rp.ty,
            encoding: rp.encoding,
            required: rp.required,
            source: rp.source,
            example: rp.example,
            description: rp.description,
        });
    }

    out
}

fn default_param_description(rp: &RawParam) -> String {
    match (rp.name.as_str(), rp.example.as_str()) {
        ("method", val) if !val.is_empty() => {
            format!("Fixed RPC method discriminator (`method={val}`).")
        }
        ("scene", val) if !val.is_empty() => {
            format!("Fixed UI/feature invocation scene (`scene={val}`).")
        }
        (name, val) if !val.is_empty() && matches!(rp.source, ValueSource::Constant { .. }) => {
            format!("Fixed parameter (`{name}={val}`).")
        }
        (name, _) => format!("Request parameter (`{name}`)."),
    }
}

fn synthesize_param_example(
    rp: &RawParam,
    fields: &BTreeMap<String, FieldInfo>,
    consts: &DiscoveredConstants,
    _profiles: &DiscoveredProfiles,
    _profile_id: &str,
    _mod_short: &str,
) -> String {
    if let ValueSource::ConstRef { ref const_id } = rp.source
        && let Some(c) = consts.specs.iter().find(|c| c.id == *const_id)
    {
        return c.value.clone();
    }
    if let ValueSource::Token { ref token_id } = rp.source {
        return match token_id.as_str() {
            "bduss" => "EXAMPLE_BDUSS_VALUE".into(),
            "stoken" => "EXAMPLE_STOKEN_VALUE".into(),
            "ptoken" => "EXAMPLE_PTOKEN".into(),
            "bdstoken" => "EXAMPLE_BDSTOKEN".into(),
            "uk" => "1234567890".into(),
            "sign_key" => "example_session_sign_key".into(),
            "vip" => "0".into(),
            "vip_level" => "0".into(),
            "uploadid" => "UPLOAD_ID_123".into(),
            "device_id" => "dev_987654".into(),
            "randsk" => "3f2a...==".into(),
            "priviledge_id" => "123456789".into(),
            other => format!("<{other}>"),
        };
    }
    if let Some(ref fn_) = rp.field_name
        && let Some(fi) = fields.get(fn_)
    {
        if let Some(ref inner) = fi.inner_ident
            && let Some(variants) = consts.enum_by_name.get(inner)
            && let Some((_, _, val, _)) = variants
                .iter()
                .find(|(_, _, _, is_def)| *is_def)
                .or_else(|| variants.first())
        {
            return val.clone();
        }
        if fi.ty_str.contains("RemotePath") {
            return if rp.name == "dir" {
                "/My Docs".into()
            } else {
                "/My Docs/report.pdf".into()
            };
        }
        if fi.ty_str.contains("HexMd5Lower") {
            return "d41d8cd98f00b204e9800998ecf8427e".into();
        }
        if fi.ty_str.contains("bool") {
            return "1".into();
        }
        if fi.is_vec {
            return if rp.encoding == "csv_list" {
                "100200300".into()
            } else {
                "[...]".into()
            };
        }
        if matches!(
            fi.inner_ident.as_deref(),
            Some("u8" | "u16" | "u32" | "u64" | "usize" | "i32" | "i64")
        ) {
            return match rp.name.as_str() {
                "uk" | "item_uk" | "fx_uk" => "1234567890".into(),
                "fsid" | "fs_id" | "fid" => "100200300".into(),
                "time" | "timestamp" | "st" | "t" => "1700000000".into(),
                _ => "0".into(),
            };
        }
    }
    String::new()
}

fn build_wire_example(
    method: &str,
    host: &str,
    path: &str,
    params: &[ParamSpec],
    profile_id: &str,
    profiles: &DiscoveredProfiles,
    consts: &DiscoveredConstants,
) -> WireExample {
    let base = host.trim_end_matches('/');
    let query_pairs: Vec<String> = params
        .iter()
        .filter(|p| {
            matches!(p.location, ParamLocation::FixedQuery | ParamLocation::Query)
                && (p.required || !p.example.is_empty())
        })
        .map(|p| format!("{}={}", p.name, percent_encode_utf8(&p.example)))
        .collect();

    let logical_url = if query_pairs.is_empty() {
        format!("{base}{path}")
    } else {
        format!("{base}{path}?{}", query_pairs.join("&"))
    };

    let prof = profiles.specs.iter().find(|p| p.id == profile_id);
    let mut full_pairs = query_pairs.clone();
    if let Some(p) = prof {
        for tmpl in &p.auto_query_params {
            if tmpl.starts_with('[') && tmpl.ends_with(']') {
                continue;
            }
            let resolved = resolve_template_example(tmpl, profiles, consts);
            full_pairs.push(resolved);
        }
    }
    let full_url = if full_pairs.is_empty() {
        format!("{base}{path}")
    } else {
        format!("{base}{path}?{}", full_pairs.join("&"))
    };

    let mut headers = Vec::new();
    if let Some(p) = prof {
        headers.push(("User-Agent".to_owned(), p.user_agent_example.clone()));
    }
    headers.push(("Accept".to_owned(), "*/*".to_owned()));
    headers.push(("Accept-Language".to_owned(), "zh-CN".to_owned()));
    if let Some(p) = prof
        && p.cookies != "None"
    {
        let cookie_val = p
            .cookies
            .strip_prefix("Cookie: ")
            .unwrap_or(&p.cookies)
            .replace("<bduss>", "EXAMPLE_BDUSS_VALUE")
            .replace("<stoken>", "EXAMPLE_STOKEN_VALUE");
        headers.push(("Cookie".to_owned(), cookie_val));
    }
    for hp in params
        .iter()
        .filter(|p| p.location == ParamLocation::Header)
    {
        headers.push((hp.name.clone(), hp.example.clone()));
    }

    let form_params: Vec<&ParamSpec> = params
        .iter()
        .filter(|p| p.location == ParamLocation::Form && (p.required || !p.example.is_empty()))
        .collect();
    let json_params: Vec<&ParamSpec> = params
        .iter()
        .filter(|p| p.location == ParamLocation::JsonBody)
        .collect();
    let has_raw = params.iter().any(|p| p.location == ParamLocation::RawBytes);

    let (body_content_type, body_preview) = if has_raw {
        headers.push(("Content-Type".into(), "application/octet-stream".into()));
        (
            Some("application/octet-stream".to_owned()),
            Some("<raw binary payload>".to_owned()),
        )
    } else if !form_params.is_empty() {
        headers.push((
            "Content-Type".into(),
            "application/x-www-form-urlencoded".into(),
        ));
        let body = form_params
            .iter()
            .map(|p| {
                format!(
                    "{}={}",
                    percent_encode_utf8(&p.name),
                    percent_encode_utf8(&p.example)
                )
            })
            .collect::<Vec<_>>()
            .join("&");
        (
            Some("application/x-www-form-urlencoded".to_owned()),
            Some(body),
        )
    } else if !json_params.is_empty() {
        headers.push(("Content-Type".into(), "application/json".into()));
        let mut obj = serde_json::Map::new();
        for p in json_params {
            obj.insert(p.name.clone(), serde_json::Value::String(p.example.clone()));
        }
        let preview = serde_json::to_string_pretty(&serde_json::Value::Object(obj)).ok();
        (Some("application/json".to_owned()), preview)
    } else {
        (None, None)
    };

    WireExample {
        method: method.to_owned(),
        logical_url,
        full_url,
        headers,
        body_content_type,
        body_preview,
    }
}

fn resolve_template_example(
    tmpl: &str,
    profiles: &DiscoveredProfiles,
    consts: &DiscoveredConstants,
) -> String {
    let app_ver = consts
        .const_strs
        .get("DEFAULT_APP_VER")
        .map(String::as_str)
        .unwrap_or("8.11.2.101");
    let platform = profiles
        .config_defaults
        .get("platform")
        .map(String::as_str)
        .unwrap_or("Windows");
    let os_ver = profiles
        .config_defaults
        .get("os_ver")
        .map(String::as_str)
        .unwrap_or("10.0.22631");
    let channel_id = profiles
        .config_defaults
        .get("channel_id")
        .map(String::as_str)
        .unwrap_or("00000000000000000000000040000001");
    tmpl.replace("<platform>", platform)
        .replace("<os_ver>", os_ver)
        .replace("<channel_id>", channel_id)
        .replace("<app_ver>", app_ver)
        .replace(
            "<devuid>",
            "BDIMXV2-O_A1B2C3D4E5F64789901234567AE1AFD8-C_0-D_0-M_001122334455-V_1A2B3C4D",
        )
        .replace("<unix_secs>", "1700000000")
        .replace("<desktop_rand>", "fe41e1f626ddd73b6b1a354f4ea5ecbafa8b6c99")
        .replace(
            "<desktop_rand2>",
            "e31df5cc884c567c96cf01334821a2d871e20703",
        )
        .replace("<kernel_rand>", "e1d9c7826be9d9bbb033d4db78702ac4b37e3e6b")
        .replace("<logid>", "MTcwMDAwMDAwMCwxMjM0NTY%3D")
        .replace("<vip>", "0")
        .replace("<vip_level>", "0")
}

fn pat_first_ident(pat: &Pat) -> Option<String> {
    match pat {
        Pat::Ident(pi) => Some(pi.ident.to_string()),
        Pat::Reference(r) => pat_first_ident(&r.pat),
        Pat::Type(pt) => pat_first_ident(&pt.pat),
        Pat::TupleStruct(ts) => ts.elems.first().and_then(pat_first_ident),
        Pat::Struct(ps) => ps.fields.first().and_then(|fp| pat_first_ident(&fp.pat)),
        _ => None,
    }
}

fn find_self_fields_in_tokens(tokens: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = tokens.as_bytes();
    let mut i = 0;
    while i + 4 <= bytes.len() {
        let prev_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
        if prev_ok && &bytes[i..i + 4] == b"self" {
            let mut j = i + 4;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'.' {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                let start = j;
                while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                    j += 1;
                }
                if j > start {
                    let name = &tokens[start..j];
                    if !out.contains(&name.to_owned()) {
                        out.push(name.to_owned());
                    }
                    i = j;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

fn ident_in_tokens(tokens: &str, ident: &str) -> bool {
    if ident.is_empty() {
        return false;
    }
    let bytes = tokens.as_bytes();
    let needle = ident.as_bytes();
    let mut start = 0;
    while let Some(pos) = tokens[start..].find(ident) {
        let abs = start + pos;
        let end = abs + needle.len();
        let prev_ok =
            abs == 0 || !(bytes[abs - 1].is_ascii_alphanumeric() || bytes[abs - 1] == b'_');
        let next_ok =
            end == bytes.len() || !(bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_');
        if prev_ok && next_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

fn extract_cow_or_str_literal(expr: &Expr) -> Option<String> {
    if let Some(s) = extract_str_literal(expr) {
        return Some(s);
    }
    if let Expr::Call(call) = expr
        && let Some(arg) = call.args.first()
    {
        return extract_str_literal(arg);
    }
    None
}

fn eval_json_macro_literal(expr: &Expr, consts: &DiscoveredConstants) -> Option<String> {
    if let Some(s) = eval_const_expr(expr, &consts.const_strs, &consts.const_ints) {
        return Some(s);
    }
    if let Expr::Macro(ExprMacro { mac, .. }) = expr
        && mac.path.segments.last().is_some_and(|s| s.ident == "json")
    {
        return parse_json_rhs_literal(&mac.tokens.to_string());
    }
    None
}

fn parse_json_rhs_literal(rhs: &str) -> Option<String> {
    let trimmed = rhs.trim();
    if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
        return Some(trimmed[1..trimmed.len() - 1].to_owned());
    }
    if matches!(trimmed, "true" | "false") {
        return Some(trimmed.to_owned());
    }
    if !trimmed.is_empty() && trimmed.parse::<i128>().is_ok() {
        return Some(trimmed.to_owned());
    }
    None
}

fn struct_derives_default(attrs: &[syn::Attribute]) -> bool {
    for attr in attrs {
        if !attr.path().is_ident("derive") {
            continue;
        }
        let mut found = false;
        let _ = attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("Default") {
                found = true;
            }
            Ok(())
        });
        if found {
            return true;
        }
    }
    false
}

fn synthesize_responses(schema: Option<&serde_json::Value>) -> Vec<ResponseCodeDoc> {
    let title = schema
        .and_then(|s| s.get("title"))
        .and_then(serde_json::Value::as_str);
    if title == Some("BinaryStreamResponse") {
        return vec![
            ResponseCodeDoc {
                code: "200".to_owned(),
                description: "Raw binary response stream.".to_owned(),
            },
            ResponseCodeDoc {
                code: "JSON error".to_owned(),
                description: "PCS/API JSON error envelope (`error_code`/`errno`).".to_owned(),
            },
        ];
    }
    vec![
        ResponseCodeDoc {
            code: "0".to_owned(),
            description: "Success.".to_owned(),
        },
        ResponseCodeDoc {
            code: "!= 0".to_owned(),
            description: "Non-zero server error code.".to_owned(),
        },
    ]
}

#[allow(clippy::too_many_arguments)]
fn synthesize_rust_snippet(
    mod_short: &str,
    struct_name: &str,
    fields: &BTreeMap<String, FieldInfo>,
    params: &[ParamSpec],
    derives_default: bool,
    is_unit_struct: bool,
    response_schema: Option<&serde_json::Value>,
    consts: &DiscoveredConstants,
) -> String {
    let is_binary = response_schema
        .and_then(|s| s.get("title"))
        .and_then(serde_json::Value::as_str)
        == Some("BinaryStreamResponse");
    let call_fn = if is_binary {
        "client.execute_bytes"
    } else {
        "client.execute"
    };

    if is_unit_struct {
        return format!("let res = {call_fn}(&{mod_short}::{struct_name}).await?;");
    }
    if fields.is_empty() {
        return format!("let res = {call_fn}(&{mod_short}::{struct_name} {{}}).await?;");
    }
    if derives_default
        && fields
            .values()
            .all(|f| f.is_option || f.is_vec || f.ty_str.contains("Map"))
    {
        return format!("let res = {call_fn}(&{mod_short}::{struct_name}::default()).await?;");
    }

    let required_fields: Vec<&FieldInfo> = fields.values().filter(|f| !f.is_option).collect();
    let use_default_tail = derives_default && required_fields.len() < fields.len();
    let chosen: Vec<&FieldInfo> = if use_default_tail {
        required_fields
    } else {
        fields.values().collect()
    };

    if chosen.is_empty() && derives_default {
        return format!("let res = {call_fn}(&{mod_short}::{struct_name}::default()).await?;");
    }

    let mut lines = vec![format!(
        "let res = {call_fn}(&{mod_short}::{struct_name} {{"
    )];
    for fi in chosen {
        let val = sample_rust_value(fi, params, consts);
        lines.push(format!("    {}: {val},", fi.name));
    }
    if use_default_tail {
        lines.push("    ..Default::default()".to_owned());
    }
    lines.push("}).await?;".to_owned());
    lines.join("\n")
}

fn sample_rust_value(fi: &FieldInfo, params: &[ParamSpec], consts: &DiscoveredConstants) -> String {
    if fi.is_option {
        return "None".to_owned();
    }
    if fi.is_vec {
        return "vec![]".to_owned();
    }
    let ty = fi.ty_str.as_str();
    if ty.contains("BTreeMap") || ty.contains("HashMap") {
        return "Default::default()".to_owned();
    }
    if ty.contains("serde_json::Value") {
        return "serde_json::json!({})".to_owned();
    }
    if ty.contains("RemotePath") {
        let ex = params
            .iter()
            .find(|p| p.name == fi.name && p.example.starts_with('/'))
            .map(|p| p.example.as_str())
            .unwrap_or("/My Docs/report.pdf");
        return format!("RemotePath::new(\"{ex}\")?");
    }
    if ty.contains("HexMd5Lower") {
        return "HexMd5Lower::new(\"d41d8cd98f00b204e9800998ecf8427e\")?".to_owned();
    }
    if ty == "bool" {
        return "false".to_owned();
    }
    if matches!(
        ty,
        "u8" | "u16" | "u32" | "u64" | "usize" | "i8" | "i16" | "i32" | "i64" | "isize"
    ) {
        let ex = params
            .iter()
            .find(|p| p.name == fi.name && p.example.parse::<i64>().is_ok())
            .map(|p| p.example.as_str())
            .unwrap_or("0");
        return ex.to_owned();
    }
    if matches!(ty, "f32" | "f64") {
        return "0.0".to_owned();
    }
    if let Some(ref ident) = fi.inner_ident
        && let Some(variants) = consts.enum_by_name.get(ident)
        && let Some((vname, _, _, _)) = variants
            .iter()
            .find(|(_, _, _, is_def)| *is_def)
            .or_else(|| variants.first())
    {
        return format!("{ident}::{vname}");
    }
    if ty == "String" {
        let ex = fi
            .doc_example
            .as_deref()
            .filter(|s| !s.is_empty() && !s.contains('\n'))
            .or_else(|| {
                params
                    .iter()
                    .find(|p| p.name == fi.name && !p.example.is_empty())
                    .map(|p| p.example.as_str())
            })
            .unwrap_or("");
        let escaped = ex.replace('\\', "\\\\").replace('"', "\\\"");
        return format!("\"{escaped}\".into()");
    }
    "Default::default()".to_owned()
}

fn extract_block_str_lit(block: &syn::Block) -> Option<String> {
    if let Some(Stmt::Expr(expr, _)) = block.stmts.last() {
        return extract_str_literal(expr);
    }
    None
}

fn extract_expr_or_block_str_lit(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Block(b) => extract_block_str_lit(&b.block),
        other => extract_str_literal(other),
    }
}

/// Parse top-level `"key": value_expr` pairs from a `serde_json::json!({ ... })` token stream.
fn parse_json_macro_object(tokens: &proc_macro2::TokenStream) -> Option<Vec<(String, String)>> {
    let first = tokens.clone().into_iter().next()?;
    let TokenTree::Group(group) = first else {
        return None;
    };
    if group.delimiter() != Delimiter::Brace {
        return None;
    }

    let mut entries = Vec::new();
    let mut items = group.stream().into_iter().peekable();
    while let Some(tt) = items.next() {
        let TokenTree::Literal(lit) = tt else {
            continue;
        };
        let Ok(Lit::Str(key_lit)) = syn::parse_str::<Lit>(&lit.to_string()) else {
            continue;
        };
        let key = key_lit.value();
        // Expect `:`
        match items.next() {
            Some(TokenTree::Punct(p)) if p.as_char() == ':' => {}
            _ => continue,
        }
        // Collect tokens until top-level `,`
        let mut rhs = String::new();
        for tok in items.by_ref() {
            if let TokenTree::Punct(p) = &tok
                && p.as_char() == ','
            {
                break;
            }
            rhs.push_str(&tok.to_string());
        }
        entries.push((key, rhs));
    }
    Some(entries)
}
