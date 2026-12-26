//! Astro-style multi-page static HTML (MPA) renderer with full zero-JS readability,
//! semantic `<details>`/`<summary>` interactivity, pure-CSS radio tabs, and server-side
//! syntax highlighting. Progressive enhancement attaches via `assets/app.js`.

use crate::highlight::{
    escape_html, highlight_curl, highlight_formula, highlight_http, highlight_json, highlight_rust,
    highlight_signing, highlight_url, highlight_value,
};
use crate::spec::{
    AlgorithmSpec, CategoryMeta, ConstSpec, EncodingSpec, EndpointSpec, ParamLocation, ParamSpec,
    ProfileSpec, ProtocolSpec, TokenSpec, TypeSchemaSpec, ValueSource,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;

const DEFAULT_IGNORED_VARS: &[&str] = &[
    "errno",
    "errmsg",
    "error_code",
    "error_msg",
    "request_id",
    "show_msg",
    "data",
    "list",
    "info",
    "result",
    "has_more",
    "total",
    "count",
    "method",
    "action",
    "type",
    "page",
    "num",
    "start",
    "limit",
    "order",
    "desc",
    "from",
    "status",
    "key",
    "st",
    "sign",
    "timestamp",
    "time",
    "size",
    "mtime",
    "extra",
    "guid",
    "product_id",
    "payload",
    "param",
    "query",
];

const RPC_DISCRIMINATORS: &[&str] = &["method", "a", "opera", "do"];

#[derive(Clone)]
struct CategoryGroup<'a> {
    num: u32,
    slug: String,
    name: String,
    full_label: String,
    short_label: String,
    group: String,
    description: String,
    endpoints: Vec<&'a EndpointSpec>,
    typed_count: usize,
}

#[derive(Clone)]
struct VarProducer<'a> {
    endpoint: &'a EndpointSpec,
    field: String,
}

#[derive(Clone)]
struct VarConsumer<'a> {
    endpoint: &'a EndpointSpec,
    param: String,
    location: ParamLocation,
}

#[derive(Clone)]
struct VarSchemaRef<'a> {
    schema: &'a TypeSchemaSpec,
    field: String,
}

struct SharedVar<'a> {
    id: String,
    aliases: Vec<String>,
    producers: Vec<VarProducer<'a>>,
    consumers: Vec<VarConsumer<'a>>,
    schemas: Vec<VarSchemaRef<'a>>,
    has_flow: bool,
    endpoint_count: usize,
    token_id: Option<String>,
}

struct StaticIndex<'a> {
    spec: &'a ProtocolSpec,
    brand: String,
    crate_label: String,
    show_typed: bool,
    typed_count: usize,
    categories: Vec<CategoryGroup<'a>>,
    cat_by_raw: BTreeMap<String, usize>,
    ep_by_id: BTreeMap<&'a str, &'a EndpointSpec>,
    ep_by_name: BTreeMap<&'a str, &'a str>,
    prof_by_id: BTreeMap<&'a str, &'a ProfileSpec>,
    prof_stats: BTreeMap<&'a str, (usize, usize)>,
    tok_by_id: BTreeMap<&'a str, &'a TokenSpec>,
    const_by_id: BTreeMap<&'a str, &'a ConstSpec>,
    const_by_name: BTreeMap<&'a str, &'a str>,
    enum_by_ty: BTreeMap<&'a str, Vec<&'a ConstSpec>>,
    enc_by_id: BTreeMap<&'a str, &'a EncodingSpec>,
    enc_by_type: BTreeMap<String, &'a str>,
    schema_by_id: BTreeMap<&'a str, &'a TypeSchemaSpec>,
    schema_by_name: BTreeMap<&'a str, &'a str>,
    schema_usage: BTreeMap<&'a str, Vec<&'a EndpointSpec>>,
    algo_by_id: BTreeMap<&'a str, &'a AlgorithmSpec>,
    algo_by_rust_name: BTreeMap<String, &'a str>,
    shared_vars: Vec<SharedVar<'a>>,
    var_by_alias: BTreeMap<String, String>,
    ordered_endpoints: Vec<&'a EndpointSpec>,
}

impl<'a> StaticIndex<'a> {
    fn build(spec: &'a ProtocolSpec) -> Self {
        let mut cat_meta_map: BTreeMap<String, &CategoryMeta> = BTreeMap::new();
        let mut has_explicit_groups = false;
        for m in &spec.category_meta {
            cat_meta_map.insert(m.match_key.clone(), m);
            if !m.group.is_empty() {
                has_explicit_groups = true;
            }
        }

        let mut raw_groups: BTreeMap<String, CategoryGroup<'a>> = BTreeMap::new();
        for ep in &spec.endpoints {
            let entry = raw_groups.entry(ep.category.clone()).or_insert_with(|| {
                let (num, clean_full, slug, meta_key) = parse_category_key(&ep.category);
                let meta = meta_key
                    .as_deref()
                    .and_then(|k| cat_meta_map.get(k).copied())
                    .or_else(|| cat_meta_map.get(&ep.category).copied())
                    .or_else(|| cat_meta_map.get(&clean_full).copied());
                let full_label = if num != 999 {
                    format!("{num}. {clean_full}")
                } else {
                    clean_full.clone()
                };
                CategoryGroup {
                    num,
                    slug,
                    name: clean_full.clone(),
                    full_label,
                    short_label: meta
                        .map(|m| m.short_label.clone())
                        .filter(|s| !s.is_empty())
                        .unwrap_or(clean_full),
                    group: meta
                        .map(|m| m.group.clone())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| {
                            if has_explicit_groups {
                                "extra".to_owned()
                            } else {
                                "core".to_owned()
                            }
                        }),
                    description: meta.map(|m| m.description.clone()).unwrap_or_default(),
                    endpoints: Vec::new(),
                    typed_count: 0,
                }
            });
            entry.endpoints.push(ep);
            if ep.status == "typed" {
                entry.typed_count += 1;
            }
        }

        let mut categories: Vec<CategoryGroup<'a>> = raw_groups.into_values().collect();
        categories.sort_by(|a, b| a.num.cmp(&b.num).then_with(|| a.name.cmp(&b.name)));
        for cat in &mut categories {
            cat.endpoints.sort_by(endpoint_sort_cmp);
        }

        let mut cat_by_raw = BTreeMap::new();
        let mut ordered_endpoints = Vec::with_capacity(spec.endpoints.len());
        for (idx, cat) in categories.iter().enumerate() {
            for ep in &cat.endpoints {
                cat_by_raw.entry(ep.category.clone()).or_insert(idx);
                ordered_endpoints.push(*ep);
            }
        }

        let mut ep_by_id = BTreeMap::new();
        let mut ep_by_name = BTreeMap::new();
        let mut typed_count = 0usize;
        for ep in &spec.endpoints {
            ep_by_id.insert(ep.id.as_str(), ep);
            if ep.status == "typed" {
                typed_count += 1;
                ep_by_name.insert(ep.name.as_str(), ep.id.as_str());
            }
        }

        let mut prof_by_id = BTreeMap::new();
        let mut prof_stats = BTreeMap::new();
        for p in &spec.profiles {
            prof_by_id.insert(p.id.as_str(), p);
            prof_stats.insert(p.id.as_str(), (0usize, 0usize));
        }
        for ep in &spec.endpoints {
            let st = prof_stats.entry(ep.profile.as_str()).or_insert((0, 0));
            st.0 += 1;
            if ep.status == "typed" {
                st.1 += 1;
            }
        }

        let mut tok_by_id = BTreeMap::new();
        for t in &spec.tokens {
            tok_by_id.insert(t.id.as_str(), t);
        }

        let mut const_by_id = BTreeMap::new();
        let mut const_by_name = BTreeMap::new();
        let mut enum_by_ty: BTreeMap<&'a str, Vec<&'a ConstSpec>> = BTreeMap::new();
        for c in &spec.constants {
            const_by_id.insert(c.id.as_str(), c);
            const_by_name.insert(c.name.as_str(), c.id.as_str());
            if c.name.contains("::") {
                enum_by_ty.entry(c.ty.as_str()).or_default().push(c);
            }
        }

        let mut enc_by_id = BTreeMap::new();
        let mut enc_by_type = BTreeMap::new();
        for e in &spec.encodings {
            enc_by_id.insert(e.id.as_str(), e);
            let ty_key = e
                .rust_type
                .split('<')
                .next()
                .unwrap_or(&e.rust_type)
                .split('(')
                .next()
                .unwrap_or(&e.rust_type)
                .trim()
                .to_owned();
            enc_by_type.insert(ty_key, e.id.as_str());
        }

        let mut schema_by_id = BTreeMap::new();
        let mut schema_by_name = BTreeMap::new();
        for s in &spec.schemas {
            schema_by_id.insert(s.id.as_str(), s);
            schema_by_name.insert(s.name.as_str(), s.id.as_str());
        }

        let mut schema_usage: BTreeMap<&'a str, Vec<&'a EndpointSpec>> = BTreeMap::new();
        for ep in &spec.endpoints {
            for pm in &ep.params {
                let inner = unwrap_inner_type(&pm.ty);
                if let Some(&sid) = schema_by_name.get(inner) {
                    let list = schema_usage.entry(sid).or_default();
                    if !list.iter().any(|x| x.id == ep.id) {
                        list.push(ep);
                    }
                }
            }
        }

        let mut algo_by_id = BTreeMap::new();
        let mut algo_by_rust_name = BTreeMap::new();
        for a in &spec.algorithms {
            algo_by_id.insert(a.id.as_str(), a);
            if !a.rust_name.is_empty() {
                algo_by_rust_name.insert(a.rust_name.clone(), a.id.as_str());
                if let Some(short) = a.rust_name.rsplit("::").next() {
                    algo_by_rust_name
                        .entry(short.to_owned())
                        .or_insert(a.id.as_str());
                }
            }
        }

        let (shared_vars, var_by_alias) = build_shared_vars(spec, &tok_by_id);

        let brand = if spec.brand.is_empty() {
            spec.title.clone()
        } else {
            spec.brand.clone()
        };
        let crate_label = if spec.crate_name.is_empty() {
            brand.clone()
        } else {
            spec.crate_name.clone()
        };

        Self {
            spec,
            brand,
            crate_label,
            show_typed: spec.show_typed_status,
            typed_count,
            categories,
            cat_by_raw,
            ep_by_id,
            ep_by_name,
            prof_by_id,
            prof_stats,
            tok_by_id,
            const_by_id,
            const_by_name,
            enum_by_ty,
            enc_by_id,
            enc_by_type,
            schema_by_id,
            schema_by_name,
            schema_usage,
            algo_by_id,
            algo_by_rust_name,
            shared_vars,
            var_by_alias,
            ordered_endpoints,
        }
    }

    fn resolve_var_id(&self, raw: &str) -> Option<&str> {
        for part in raw.split('/') {
            let leaf = var_leaf(part);
            if let Some(id) = self.var_by_alias.get(&leaf) {
                return Some(id.as_str());
            }
        }
        None
    }

    fn resolve_ref_href(&self, raw: &str, base: &str) -> Option<String> {
        let key = raw.trim();
        let short = key.rsplit("::").next().unwrap_or(key);
        if let Some(target) = self
            .spec
            .ref_aliases
            .get(key)
            .or_else(|| self.spec.ref_aliases.get(short))
        {
            return Some(self.href_for_tip(target, base));
        }
        if self.ep_by_id.contains_key(key) {
            return Some(format!("{base}/endpoint/{key}/index.html"));
        }
        if let Some(&id) = self.ep_by_name.get(key) {
            return Some(format!("{base}/endpoint/{id}/index.html"));
        }
        if self.algo_by_id.contains_key(key) {
            return Some(format!(
                "{base}/algorithms/index.html#item-algorithms-{key}"
            ));
        }
        if let Some(&id) = self.algo_by_rust_name.get(key) {
            return Some(format!("{base}/algorithms/index.html#item-algorithms-{id}"));
        }
        if self.tok_by_id.contains_key(key) {
            return Some(format!("{base}/tokens/index.html#item-tokens-{key}"));
        }
        if self.const_by_id.contains_key(key) {
            return Some(format!("{base}/constants/index.html#item-constants-{key}"));
        }
        if let Some(&id) = self.const_by_name.get(key) {
            return Some(format!("{base}/constants/index.html#item-constants-{id}"));
        }
        if self.enc_by_id.contains_key(key) {
            return Some(format!("{base}/encodings/index.html#item-encodings-{key}"));
        }
        if let Some(&id) = self.enc_by_type.get(key) {
            return Some(format!("{base}/encodings/index.html#item-encodings-{id}"));
        }
        if self.schema_by_id.contains_key(key) {
            return Some(format!("{base}/schemas/index.html#item-schemas-{key}"));
        }
        if let Some(&id) = self.schema_by_name.get(key) {
            return Some(format!("{base}/schemas/index.html#item-schemas-{id}"));
        }
        if self.prof_by_id.contains_key(key) {
            return Some(format!("{base}/profiles/index.html#item-profiles-{key}"));
        }
        if let Some(&id) = self.ep_by_name.get(short) {
            return Some(format!("{base}/endpoint/{id}/index.html"));
        }
        if let Some(&id) = self.algo_by_rust_name.get(short) {
            return Some(format!("{base}/algorithms/index.html#item-algorithms-{id}"));
        }
        if let Some(&id) = self.const_by_name.get(short) {
            return Some(format!("{base}/constants/index.html#item-constants-{id}"));
        }
        if let Some(variants) = self.enum_by_ty.get(short)
            && let Some(first) = variants.first()
        {
            return Some(format!(
                "{base}/constants/index.html#item-constants-{}",
                first.id
            ));
        }
        if let Some(&id) = self.enc_by_type.get(short) {
            return Some(format!("{base}/encodings/index.html#item-encodings-{id}"));
        }
        if let Some(&id) = self.schema_by_name.get(short) {
            return Some(format!("{base}/schemas/index.html#item-schemas-{id}"));
        }
        if let Some(vid) = self.resolve_var_id(short) {
            return Some(format!("{base}/variables/{vid}/index.html"));
        }
        None
    }

    fn href_for_tip(&self, tip: &str, base: &str) -> String {
        let Some((kind, key)) = tip.split_once(':') else {
            return format!("{base}/index.html");
        };
        match kind {
            "endpoint" => format!("{base}/endpoint/{key}/index.html"),
            "token" => format!("{base}/tokens/index.html#item-tokens-{key}"),
            "var" => format!("{base}/variables/{key}/index.html"),
            "const" => format!("{base}/constants/index.html#item-constants-{key}"),
            "algo" => format!("{base}/algorithms/index.html#item-algorithms-{key}"),
            "encoding" => format!("{base}/encodings/index.html#item-encodings-{key}"),
            "schema" => format!("{base}/schemas/index.html#item-schemas-{key}"),
            "enum" => self
                .enum_by_ty
                .get(key)
                .and_then(|v| v.first())
                .map_or_else(
                    || format!("{base}/constants/index.html"),
                    |first| format!("{base}/constants/index.html#item-constants-{}", first.id),
                ),
            _ => format!("{base}/profiles/index.html#item-profiles-{key}"),
        }
    }
}

fn parse_category_key(raw: &str) -> (u32, String, String, Option<String>) {
    let trimmed = raw.trim();
    if let Some((digits, rest)) = trimmed.split_once('.')
        && !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
    {
        let num = digits.parse::<u32>().unwrap_or(999);
        let clean = rest.trim().replace('`', "");
        return (num, clean, format!("cat-{num}"), Some(digits.to_owned()));
    }
    let clean = trimmed.replace('`', "");
    let slug = format!("cat-{}", slugify(&clean));
    (999, clean, slug, None)
}

fn slugify(s: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_end_matches('-').to_owned()
}

fn endpoint_sort_cmp(a: &&EndpointSpec, b: &&EndpointSpec) -> std::cmp::Ordering {
    match (a.status == "typed", b.status == "typed") {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.path.cmp(&b.path).then_with(|| a.id.cmp(&b.id)),
    }
}

fn unwrap_inner_type(ty: &str) -> &str {
    let mut inner = ty.trim();
    loop {
        if let Some(rest) = inner
            .strip_prefix("Option<")
            .and_then(|s| s.strip_suffix('>'))
        {
            inner = rest.trim();
        } else if let Some(rest) = inner.strip_prefix("Vec<").and_then(|s| s.strip_suffix('>')) {
            inner = rest.trim();
        } else {
            break;
        }
    }
    inner.rsplit("::").next().unwrap_or(inner)
}

fn var_leaf(raw: &str) -> String {
    raw.trim()
        .rsplit('.')
        .next()
        .unwrap_or(raw)
        .trim_end_matches("[]")
        .to_ascii_lowercase()
}

fn collect_schema_prop_names(
    node: &Value,
    defs: &BTreeMap<String, &Value>,
    out: &mut BTreeSet<String>,
    depth: usize,
) {
    if depth > 4 {
        return;
    }
    if let Some(r) = node.get("$ref").and_then(Value::as_str) {
        let key = r.trim_start_matches("#/definitions/");
        if let Some(target) = defs.get(key) {
            collect_schema_prop_names(target, defs, out, depth + 1);
        }
    }
    if let Some(props) = node.get("properties").and_then(Value::as_object) {
        for (k, v) in props {
            out.insert(k.clone());
            collect_schema_prop_names(v, defs, out, depth + 1);
        }
    }
    if let Some(items) = node.get("items") {
        collect_schema_prop_names(items, defs, out, depth + 1);
    }
    for key in ["anyOf", "oneOf"] {
        if let Some(arr) = node.get(key).and_then(Value::as_array) {
            for variant in arr {
                collect_schema_prop_names(variant, defs, out, depth + 1);
            }
        }
    }
}

fn extract_defs(schema: &Value) -> BTreeMap<String, &Value> {
    let mut defs = BTreeMap::new();
    if let Some(obj) = schema.get("definitions").and_then(Value::as_object) {
        for (k, v) in obj {
            defs.insert(k.clone(), v);
        }
    }
    defs
}

type SharedVarsBuild<'a> = (Vec<SharedVar<'a>>, BTreeMap<String, String>);

fn build_shared_vars<'a>(
    spec: &'a ProtocolSpec,
    tok_by_id: &BTreeMap<&'a str, &'a TokenSpec>,
) -> SharedVarsBuild<'a> {
    let mut ignored: BTreeSet<String> = DEFAULT_IGNORED_VARS
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    for s in &spec.ignored_vars {
        let clean = s.trim().to_ascii_lowercase();
        if !clean.is_empty() {
            ignored.insert(clean);
        }
    }

    let mut aliases_lower: BTreeMap<String, String> = BTreeMap::new();
    for (k, v) in &spec.var_aliases {
        aliases_lower.insert(k.to_ascii_lowercase(), v.to_ascii_lowercase());
    }

    let canonicalize = |raw: &str| -> String {
        let leaf = var_leaf(raw);
        aliases_lower.get(&leaf).cloned().unwrap_or(leaf)
    };

    struct Bucket<'a> {
        aliases: BTreeSet<String>,
        producers: BTreeMap<(String, String), VarProducer<'a>>,
        consumers: BTreeMap<(String, &'static str, String), VarConsumer<'a>>,
        schemas: BTreeMap<(String, String), VarSchemaRef<'a>>,
    }

    fn get_bucket<'b, 'c>(
        map: &'b mut BTreeMap<String, Bucket<'c>>,
        key: String,
    ) -> &'b mut Bucket<'c> {
        map.entry(key).or_insert_with(|| Bucket {
            aliases: BTreeSet::new(),
            producers: BTreeMap::new(),
            consumers: BTreeMap::new(),
            schemas: BTreeMap::new(),
        })
    }

    let mut buckets: BTreeMap<String, Bucket<'a>> = BTreeMap::new();

    for ep in &spec.endpoints {
        for pm in &ep.params {
            if matches!(
                pm.source,
                ValueSource::Constant { .. }
                    | ValueSource::ConstRef { .. }
                    | ValueSource::ComputedBy { .. }
            ) || unwrap_inner_type(&pm.ty) == "bool"
            {
                continue;
            }
            for part in pm.name.split('/') {
                let cleaned = part.trim();
                let canon = canonicalize(cleaned);
                if canon.len() < 2 || ignored.contains(&canon) {
                    continue;
                }
                let b = get_bucket(&mut buckets, canon);
                b.aliases.insert(cleaned.to_owned());
                let key = (ep.id.clone(), loc_key(pm.location), pm.name.clone());
                b.consumers.entry(key).or_insert(VarConsumer {
                    endpoint: ep,
                    param: pm.name.clone(),
                    location: pm.location,
                });
            }
        }

        let mut rfields = BTreeSet::new();
        for rf in &ep.response_fields {
            rfields.insert(rf.clone());
        }
        if let Some(schema) = &ep.response_schema {
            let defs = extract_defs(schema);
            collect_schema_prop_names(schema, &defs, &mut rfields, 0);
        }
        for rf in rfields {
            let leaf = rf
                .rsplit('.')
                .next()
                .unwrap_or(&rf)
                .trim_end_matches("[]")
                .to_owned();
            let canon = canonicalize(&leaf);
            if canon.len() < 2 || ignored.contains(&canon) {
                continue;
            }
            let b = get_bucket(&mut buckets, canon);
            b.aliases.insert(leaf.clone());
            b.producers
                .entry((ep.id.clone(), leaf.clone()))
                .or_insert(VarProducer {
                    endpoint: ep,
                    field: leaf,
                });
        }
    }

    for sc in &spec.schemas {
        let mut props = BTreeSet::new();
        let defs = extract_defs(&sc.schema);
        collect_schema_prop_names(&sc.schema, &defs, &mut props, 0);
        for prop in props {
            let canon = canonicalize(&prop);
            if canon.len() < 2 || ignored.contains(&canon) {
                continue;
            }
            let b = get_bucket(&mut buckets, canon);
            b.aliases.insert(prop.clone());
            b.schemas
                .entry((sc.id.clone(), prop.clone()))
                .or_insert(VarSchemaRef {
                    schema: sc,
                    field: prop,
                });
        }
    }

    let mut shared_vars = Vec::new();
    let mut var_by_alias = BTreeMap::new();
    for (id, b) in buckets {
        let prod_eps: BTreeSet<&str> = b
            .producers
            .values()
            .map(|p| p.endpoint.id.as_str())
            .collect();
        let cons_eps: BTreeSet<&str> = b
            .consumers
            .values()
            .map(|c| c.endpoint.id.as_str())
            .collect();
        let has_flow = !prod_eps.is_empty() && !cons_eps.is_empty();
        if !has_flow && cons_eps.len() < 2 {
            continue;
        }
        let mut all_eps: BTreeSet<&str> = prod_eps;
        all_eps.extend(cons_eps);

        let mut producers: Vec<VarProducer<'a>> = b.producers.into_values().collect();
        producers.sort_by(|a, z| {
            endpoint_sort_cmp(&a.endpoint, &z.endpoint).then_with(|| a.field.cmp(&z.field))
        });

        let mut consumers: Vec<VarConsumer<'a>> = b.consumers.into_values().collect();
        consumers.sort_by(|a, z| {
            endpoint_sort_cmp(&a.endpoint, &z.endpoint).then_with(|| a.param.cmp(&z.param))
        });

        let mut schemas: Vec<VarSchemaRef<'a>> = b.schemas.into_values().collect();
        schemas.sort_by(|a, z| {
            a.schema
                .name
                .cmp(&z.schema.name)
                .then_with(|| a.field.cmp(&z.field))
        });

        let aliases: Vec<String> = b.aliases.into_iter().collect();
        for al in &aliases {
            var_by_alias.insert(al.to_ascii_lowercase(), id.clone());
        }
        var_by_alias.insert(id.clone(), id.clone());

        let token_id = tok_by_id.contains_key(id.as_str()).then(|| id.clone());
        shared_vars.push(SharedVar {
            id,
            aliases,
            producers,
            consumers,
            schemas,
            has_flow,
            endpoint_count: all_eps.len(),
            token_id,
        });
    }

    shared_vars.sort_by(|a, b| {
        b.has_flow
            .cmp(&a.has_flow)
            .then_with(|| b.endpoint_count.cmp(&a.endpoint_count))
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut var_ids = BTreeSet::new();
    for v in &shared_vars {
        var_ids.insert(v.id.clone());
    }
    for (alias, target) in &aliases_lower {
        if var_ids.contains(target) {
            var_by_alias.insert(alias.clone(), target.clone());
        }
    }

    (shared_vars, var_by_alias)
}

fn loc_key(loc: ParamLocation) -> &'static str {
    match loc {
        ParamLocation::FixedQuery => "fixed_query",
        ParamLocation::Query => "query",
        ParamLocation::Header => "header",
        ParamLocation::Form => "form",
        ParamLocation::JsonBody => "json_body",
        ParamLocation::RawBytes => "raw_bytes",
    }
}

fn get_display_path(ep: &EndpointSpec) -> String {
    let fixed: Vec<&ParamSpec> = ep
        .params
        .iter()
        .filter(|p| p.location == ParamLocation::FixedQuery && !p.example.is_empty())
        .collect();
    let mut picks: Vec<&ParamSpec> = fixed
        .iter()
        .copied()
        .filter(|p| RPC_DISCRIMINATORS.contains(&p.name.as_str()))
        .collect();
    if picks.iter().any(|p| p.name == "method")
        && let Some(ty) = fixed.iter().copied().find(|p| p.name == "type")
    {
        picks.push(ty);
    }
    if picks.is_empty() {
        return ep.path.clone();
    }
    let sep = if ep.path.contains('?') { '&' } else { '?' };
    let suffix = picks
        .iter()
        .map(|p| format!("{}={}", p.name, p.example))
        .collect::<Vec<_>>()
        .join("&");
    format!("{}{sep}{suffix}", ep.path)
}

fn get_effective_host(idx: &StaticIndex<'_>, ep: &EndpointSpec) -> String {
    if let Some(w) = &ep.wire_example
        && let Some(h) = extract_origin(&w.logical_url)
    {
        return h.to_owned();
    }
    if let Some(h) = extract_origin(&ep.path) {
        return h.to_owned();
    }
    idx.prof_by_id
        .get(ep.profile.as_str())
        .map(|p| p.host.clone())
        .unwrap_or_default()
}

fn extract_origin(url: &str) -> Option<&str> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let scheme_len = url.len() - rest.len();
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    Some(&url[..scheme_len + end])
}

fn get_resource_prefix(ep: &EndpointSpec) -> String {
    let no_host = if let Some(origin) = extract_origin(&ep.path) {
        &ep.path[origin.len()..]
    } else {
        ep.path.as_str()
    };
    let clean = no_host
        .split('?')
        .next()
        .unwrap_or(no_host)
        .trim_start_matches('/');
    let segs: Vec<&str> = clean.split('/').filter(|s| !s.is_empty()).collect();
    if segs.is_empty() {
        "root".to_owned()
    } else if segs.len() == 1 {
        format!("/{}", segs[0])
    } else {
        let take = segs.len().saturating_sub(1).clamp(1, 2);
        format!("/{}", segs[..take].join("/"))
    }
}

fn method_badge_class(method: &str) -> &'static str {
    let up = method.to_ascii_uppercase();
    if up.contains('/') {
        "ssg-badge ssg-badge-multi"
    } else if up.starts_with("GET") {
        "ssg-badge ssg-badge-get"
    } else if up.starts_with("POST") {
        "ssg-badge ssg-badge-post"
    } else {
        "ssg-badge"
    }
}

fn method_dot_class(method: &str) -> &'static str {
    let up = method.to_ascii_uppercase();
    if up.contains('/') {
        "ssg-dot ssg-dot-multi"
    } else if up.starts_with("GET") {
        "ssg-dot ssg-dot-get"
    } else if up.starts_with("POST") {
        "ssg-dot ssg-dot-post"
    } else {
        "ssg-dot"
    }
}

fn inline_md(idx: &StaticIndex<'_>, text: &str, base: &str) -> String {
    inline_md_inner(Some((idx, base)), text)
}

fn inline_md_plain(text: &str) -> String {
    inline_md_inner(None, text)
}

fn inline_md_inner(ctx: Option<(&StaticIndex<'_>, &str)>, text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let next_intra = rest.find("[`");
        let next_tick = rest.find('`');
        let next_bold = rest.find("**");

        // Handle Rustdoc intra-doc link `[`ident`]` before plain `` `code` ``.
        if let Some(ii) = next_intra
            && next_tick.is_none_or(|t| ii < t)
            && next_bold.is_none_or(|b| ii < b)
        {
            out.push_str(&escape_html(&rest[..ii]));
            let after = &rest[ii + 2..];
            if let Some(close) = after.find("`]") {
                let code = &after[..close];
                if let Some((idx, base)) = ctx
                    && let Some(href) = idx.resolve_ref_href(code, base)
                {
                    let _ = write!(
                        out,
                        "<a href=\"{}\" class=\"ssg-inline-code\">{}</a>",
                        escape_html(&href),
                        escape_html(code)
                    );
                } else {
                    let _ = write!(
                        out,
                        "<code class=\"ssg-inline-code\">{}</code>",
                        escape_html(code)
                    );
                }
                rest = &after[close + 2..];
                continue;
            }
            out.push('[');
            rest = &rest[ii + 1..];
            continue;
        }

        match (next_tick, next_bold) {
            (Some(ti), bi) if bi.is_none_or(|b| ti < b) => {
                out.push_str(&escape_html(&rest[..ti]));
                let after = &rest[ti + 1..];
                if let Some(close) = after.find('`') {
                    let code = &after[..close];
                    if let Some((idx, base)) = ctx
                        && let Some(href) = idx.resolve_ref_href(code, base)
                    {
                        let _ = write!(
                            out,
                            "<a href=\"{}\" class=\"ssg-inline-code\">{}</a>",
                            escape_html(&href),
                            escape_html(code)
                        );
                    } else {
                        let _ = write!(
                            out,
                            "<code class=\"ssg-inline-code\">{}</code>",
                            escape_html(code)
                        );
                    }
                    rest = &after[close + 1..];
                } else {
                    out.push('`');
                    rest = after;
                }
            }
            (_, Some(bi)) => {
                out.push_str(&escape_html(&rest[..bi]));
                let after = &rest[bi + 2..];
                if let Some(close) = after.find("**") {
                    let _ = write!(out, "<strong>{}</strong>", escape_html(&after[..close]));
                    rest = &after[close + 2..];
                } else {
                    out.push_str("**");
                    rest = after;
                }
            }
            _ => {
                out.push_str(&escape_html(rest));
                break;
            }
        }
    }
    out
}

fn block_md(idx: &StaticIndex<'_>, text: &str, base: &str) -> String {
    let mut out = String::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        if let Some(lang) = trimmed.strip_prefix("```") {
            let lang_clean = lang.trim().to_ascii_lowercase();
            let mut body_lines = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                body_lines.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }
            let raw = body_lines.join("\n");
            let highlighted = if lang_clean == "json" {
                highlight_json(&raw)
            } else if lang_clean == "rust" || lang_clean == "rs" {
                highlight_rust(&raw)
            } else {
                escape_html(&raw)
            };
            let label = if lang_clean.is_empty() {
                "text"
            } else {
                &lang_clean
            };
            let _ = write!(
                out,
                "<div class=\"ssg-code\"><div class=\"ssg-code-hdr\"><span>{}</span></div><pre class=\"ssg-pre\">{highlighted}</pre></div>",
                escape_html(label)
            );
            continue;
        }
        if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
            out.push_str("<ul class=\"ssg-md-list\">");
            while i < lines.len() {
                let t = lines[i].trim();
                if let Some(item) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
                    let _ = write!(out, "<li>{}</li>", inline_md(idx, item, base));
                    i += 1;
                } else {
                    break;
                }
            }
            out.push_str("</ul>");
            continue;
        }
        let mut para = Vec::new();
        while i < lines.len() {
            let t = lines[i].trim();
            if t.is_empty() || t.starts_with("```") || t.starts_with("- ") || t.starts_with("* ") {
                break;
            }
            para.push(t);
            i += 1;
        }
        let _ = write!(
            out,
            "<p class=\"ssg-text\">{}</p>",
            inline_md(idx, &para.join(" "), base)
        );
    }
    out
}

fn describe_schema_node(node: &Value) -> (String, Option<&Value>) {
    if let Some(r) = node.get("$ref").and_then(Value::as_str) {
        return (
            r.trim_start_matches("#/definitions/").to_owned(),
            Some(node),
        );
    }
    for key in ["anyOf", "oneOf"] {
        if let Some(arr) = node.get(key).and_then(Value::as_array) {
            let has_null = arr
                .iter()
                .any(|v| v.get("type").and_then(Value::as_str) == Some("null"));
            let non_null: Vec<&Value> = arr
                .iter()
                .filter(|v| v.get("type").and_then(Value::as_str) != Some("null"))
                .collect();
            if non_null.len() == 1 {
                let (inner, nested) = describe_schema_node(non_null[0]);
                return (
                    if has_null {
                        format!("{inner} | null")
                    } else {
                        inner
                    },
                    nested,
                );
            }
            let joined = arr
                .iter()
                .map(|v| describe_schema_node(v).0)
                .collect::<Vec<_>>()
                .join(" | ");
            return (joined, None);
        }
    }
    if let Some(ty) = node.get("type") {
        let is_array = ty.as_str() == Some("array")
            || ty
                .as_array()
                .is_some_and(|a| a.iter().any(|x| x.as_str() == Some("array")));
        if is_array {
            let nullable = ty
                .as_array()
                .is_some_and(|a| a.iter().any(|x| x.as_str() == Some("null")));
            let (item_lbl, item_nested) = node
                .get("items")
                .map_or_else(|| ("any".to_owned(), None), describe_schema_node);
            let nested = item_nested.or_else(|| {
                node.get("items")
                    .filter(|it| it.get("properties").is_some())
            });
            return (
                format!("{item_lbl}[]{}", if nullable { " | null" } else { "" }),
                nested,
            );
        }
        let base_lbl = if let Some(s) = ty.as_str() {
            s.to_owned()
        } else if let Some(arr) = ty.as_array() {
            arr.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" | ")
        } else {
            "any".to_owned()
        };
        let label = match node.get("format").and_then(Value::as_str) {
            Some(fmt) => format!("{base_lbl} ({fmt})"),
            None => base_lbl,
        };
        return (label, node.get("properties").is_some().then_some(node));
    }
    if let Some(ap) = node.get("additionalProperties").filter(|v| v.is_object()) {
        let (lbl, nested) = describe_schema_node(ap);
        return (format!("Map<string, {lbl}>"), nested);
    }
    ("any".to_owned(), None)
}

fn render_schema_tree(
    idx: &StaticIndex<'_>,
    schema: &Value,
    defs: &BTreeMap<String, &Value>,
    base: &str,
    depth: usize,
) -> String {
    if depth > 4 {
        return String::new();
    }
    let resolved = if let Some(r) = schema.get("$ref").and_then(Value::as_str) {
        let key = r.trim_start_matches("#/definitions/");
        defs.get(key).copied().unwrap_or(schema)
    } else {
        schema
    };
    let Some(props) = resolved.get("properties").and_then(Value::as_object) else {
        return "<div class=\"ssg-text\" style=\"padding:0.5rem 0\">No structured properties.</div>"
            .to_owned();
    };
    let required_set: BTreeSet<&str> = resolved
        .get("required")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();

    let mut sorted_keys: Vec<&String> = props.keys().collect();
    sorted_keys.sort();

    let mut out = String::new();
    for k in sorted_keys {
        let v = &props[k];
        let (ty_lbl, nested) = describe_schema_node(v);
        let desc = v.get("description").and_then(Value::as_str).unwrap_or("");
        let is_req = required_set.contains(k.as_str());
        out.push_str("<div class=\"ssg-schema-row\">");
        out.push_str("<div class=\"ssg-row\">");
        if let Some(vid) = idx.resolve_var_id(k) {
            let _ = write!(
                out,
                "<a href=\"{base}/variables/{vid}/index.html\" class=\"ssg-inline-code\">{}</a>",
                escape_html(k)
            );
        } else {
            let _ = write!(
                out,
                "<code class=\"ssg-param-name\" style=\"font-size:0.78rem\">{}</code>",
                escape_html(k)
            );
        }
        let _ = write!(
            out,
            "<span class=\"ssg-badge\">{}</span>",
            escape_html(&ty_lbl)
        );
        if is_req {
            out.push_str("<span class=\"ssg-req\">required</span>");
        }
        out.push_str("</div>");
        if !desc.is_empty() {
            let _ = write!(
                out,
                "<div class=\"ssg-text\" style=\"font-size:0.78rem\">{}</div>",
                inline_md(idx, desc, base)
            );
        }
        if let Some(n) = nested
            && depth < 4
        {
            let inner_html = render_schema_tree(idx, n, defs, base, depth + 1);
            if !inner_html.is_empty() {
                let _ = write!(
                    out,
                    "<details class=\"ssg-details ssg-schema-nested\"{}><summary>▸ Nested fields</summary><div class=\"ssg-details-body\">{inner_html}</div></details>",
                    if depth == 0 { " open" } else { "" }
                );
            }
        }
        out.push_str("</div>");
    }
    out
}

fn render_request_tabs(
    uid: &str,
    http_html: Option<&str>,
    curl_html: Option<&str>,
    rust_html: Option<&str>,
) -> String {
    let mut tabs: Vec<(&str, &str)> = Vec::new();
    if let Some(h) = http_html {
        tabs.push(("HTTP", h));
    }
    if let Some(c) = curl_html {
        tabs.push(("cURL", c));
    }
    if let Some(r) = rust_html {
        tabs.push(("Rust", r));
    }
    if tabs.is_empty() {
        return String::new();
    }
    let mut out = String::from("<div class=\"ssg-tabs\">");
    for (i, _) in tabs.iter().enumerate() {
        let n = i + 1;
        let _ = write!(
            out,
            "<input class=\"ssg-t{n}\" type=\"radio\" name=\"tabs-{uid}\" id=\"t-{uid}-{n}\"{}>",
            if i == 0 { " checked" } else { "" }
        );
    }
    out.push_str("<div class=\"ssg-tab-bar\">");
    for (i, (label, _)) in tabs.iter().enumerate() {
        let n = i + 1;
        let _ = write!(
            out,
            "<label class=\"ssg-tab-lbl\" for=\"t-{uid}-{n}\" data-tab=\"{n}\">{}</label>",
            escape_html(label)
        );
    }
    out.push_str("</div><div class=\"ssg-tab-panels\">");
    for (i, (_, body)) in tabs.iter().enumerate() {
        let n = i + 1;
        let _ = write!(
            out,
            "<div class=\"ssg-tab-panel ssg-p{n}\"><pre class=\"ssg-pre\">{body}</pre></div>"
        );
    }
    out.push_str("</div></div>");
    out
}

fn render_sidebar_inner(
    idx: &StaticIndex<'_>,
    base: &str,
    active_route: &str,
    active_cat_slug: Option<&str>,
    active_ep_id: Option<&str>,
) -> String {
    let mut out = String::from("<nav class=\"ssg-nav\" aria-label=\"Documentation\">");

    // Start group
    out.push_str("<div><div class=\"ssg-nav-group-label\">Start</div><div class=\"ssg-nav-list\">");
    out.push_str(&nav_link(
        &format!("{base}/index.html"),
        "Overview",
        None,
        active_route == "overview",
    ));
    out.push_str(&nav_link(
        &format!("{base}/quickstart/index.html"),
        "Quickstart",
        None,
        active_route == "quickstart",
    ));
    out.push_str(&nav_link(
        &format!("{base}/workflows/index.html"),
        "Workflows",
        Some(idx.spec.workflows.len()),
        active_route == "workflows",
    ));
    out.push_str("</div></div>");

    // Endpoints group
    out.push_str(
        "<div><div class=\"ssg-nav-group-label\">Endpoints</div><div class=\"ssg-nav-list\">",
    );
    out.push_str(&nav_link(
        &format!("{base}/endpoints/index.html"),
        "All Endpoints",
        Some(idx.spec.endpoints.len()),
        active_route == "endpoints",
    ));
    if idx.show_typed {
        out.push_str(&nav_link(
            &format!("{base}/typed/index.html"),
            "Typed in Rust",
            Some(idx.typed_count),
            active_route == "typed",
        ));
    }

    let core_cats: Vec<&CategoryGroup<'_>> = idx
        .categories
        .iter()
        .filter(|c| c.group == "core")
        .collect();
    let extra_cats: Vec<&CategoryGroup<'_>> = idx
        .categories
        .iter()
        .filter(|c| c.group != "core")
        .collect();

    for cat in &core_cats {
        out.push_str(&render_sidebar_cat(
            idx,
            cat,
            base,
            active_cat_slug,
            active_ep_id,
        ));
    }

    if !extra_cats.is_empty() {
        out.push_str("<details class=\"ssg-nav-more\" open><summary><span class=\"ssg-chev\">▸</span><span>More Categories</span></summary><div class=\"ssg-nav-list\">");
        for cat in &extra_cats {
            out.push_str(&render_sidebar_cat(
                idx,
                cat,
                base,
                active_cat_slug,
                active_ep_id,
            ));
        }
        out.push_str("</div></details>");
    }
    out.push_str("</div></div>");

    // Reference group
    out.push_str(
        "<div><div class=\"ssg-nav-group-label\">Reference</div><div class=\"ssg-nav-list\">",
    );
    out.push_str(&nav_link(
        &format!("{base}/profiles/index.html"),
        "Transport Profiles",
        Some(idx.spec.profiles.len()),
        active_route == "profiles",
    ));
    out.push_str(&nav_link(
        &format!("{base}/tokens/index.html"),
        "Tokens & Auth DAG",
        Some(idx.spec.tokens.len()),
        active_route == "tokens",
    ));
    out.push_str(&nav_link(
        &format!("{base}/variables/index.html"),
        "Shared Variables",
        Some(idx.shared_vars.len()),
        active_route == "variables" || active_route.starts_with("variables/"),
    ));
    out.push_str(&nav_link(
        &format!("{base}/constants/index.html"),
        "Constants & Enums",
        Some(idx.spec.constants.len()),
        active_route == "constants",
    ));
    out.push_str(&nav_link(
        &format!("{base}/encodings/index.html"),
        "Wire Encodings",
        Some(idx.spec.encodings.len()),
        active_route == "encodings",
    ));
    out.push_str(&nav_link(
        &format!("{base}/schemas/index.html"),
        "Schemas",
        Some(idx.spec.schemas.len()),
        active_route == "schemas",
    ));
    out.push_str(&nav_link(
        &format!("{base}/algorithms/index.html"),
        "Algorithms",
        Some(idx.spec.algorithms.len()),
        active_route == "algorithms",
    ));
    out.push_str("</div></div>");

    out.push_str("</nav>");
    out
}

fn render_sidebar_cat(
    idx: &StaticIndex<'_>,
    cat: &CategoryGroup<'_>,
    base: &str,
    active_cat_slug: Option<&str>,
    active_ep_id: Option<&str>,
) -> String {
    let is_active_cat = active_cat_slug == Some(cat.slug.as_str());
    let count_label = if idx.show_typed && cat.typed_count > 0 {
        format!("{}/{}", cat.typed_count, cat.endpoints.len())
    } else {
        cat.endpoints.len().to_string()
    };
    if !is_active_cat {
        return format!(
            "<a href=\"{base}/category/{}/index.html\" class=\"ssg-nav-link\" title=\"{}\"><span class=\"ssg-nav-label\">{}</span><span class=\"ssg-nav-count\">{count_label}</span></a>",
            cat.slug,
            escape_html(&cat.full_label),
            escape_html(&cat.short_label)
        );
    }

    let mut out = String::new();
    let _ = write!(
        out,
        "<details class=\"ssg-nav-cat\" open><summary><span class=\"ssg-chev\">▸</span><a href=\"{base}/category/{}/index.html\" style=\"flex:1;min-width:0;display:flex;align-items:center;justify-content:space-between;gap:0.4rem\"><span class=\"ssg-nav-label\">{}</span><span class=\"ssg-nav-count\">{count_label}</span></a></summary><div class=\"ssg-nav-tree\">",
        cat.slug,
        escape_html(&cat.short_label)
    );
    if cat.endpoints.len() > 15 {
        let mut by_prefix: BTreeMap<String, Vec<&EndpointSpec>> = BTreeMap::new();
        for ep in &cat.endpoints {
            by_prefix
                .entry(get_resource_prefix(ep))
                .or_default()
                .push(*ep);
        }
        for (prefix, list) in by_prefix {
            let _ = write!(
                out,
                "<div class=\"ssg-nav-prefix\">{}</div>",
                escape_html(&prefix)
            );
            for ep in list {
                let active = active_ep_id == Some(ep.id.as_str());
                let label = if ep.status == "typed" {
                    ep.name.clone()
                } else {
                    get_display_path(ep)
                };
                let _ = write!(
                    out,
                    "<a href=\"{base}/endpoint/{}/index.html\" class=\"ssg-nav-ep{}\"><span class=\"{}\"></span><span class=\"ssg-nav-label\">{}</span></a>",
                    ep.id,
                    if active { " ssg-nav-active" } else { "" },
                    method_dot_class(&ep.method),
                    escape_html(&label)
                );
            }
        }
    } else {
        for ep in &cat.endpoints {
            let active = active_ep_id == Some(ep.id.as_str());
            let label = if ep.status == "typed" {
                ep.name.clone()
            } else {
                get_display_path(ep)
            };
            let _ = write!(
                out,
                "<a href=\"{base}/endpoint/{}/index.html\" class=\"ssg-nav-ep{}\"><span class=\"{}\"></span><span class=\"ssg-nav-label\">{}</span></a>",
                ep.id,
                if active { " ssg-nav-active" } else { "" },
                method_dot_class(&ep.method),
                escape_html(&label)
            );
        }
    }
    out.push_str("</div></details>");
    out
}

fn nav_link(href: &str, label: &str, count: Option<usize>, active: bool) -> String {
    let count_html = count
        .map(|c| format!("<span class=\"ssg-nav-count\">{c}</span>"))
        .unwrap_or_default();
    format!(
        "<a href=\"{}\" class=\"ssg-nav-link{}\"><span class=\"ssg-nav-label\">{}</span>{count_html}</a>",
        escape_html(href),
        if active { " ssg-nav-active" } else { "" },
        escape_html(label)
    )
}

fn logo_mime(path: &str) -> Option<&'static str> {
    let ext = Path::new(path).extension()?.to_str()?;
    match ext.to_ascii_lowercase().as_str() {
        "svg" => Some("image/svg+xml"),
        "png" => Some("image/png"),
        "ico" => Some("image/x-icon"),
        "webp" => Some("image/webp"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        _ => None,
    }
}

fn is_safe_warning_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return false;
    }
    if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("mailto:")
        || trimmed.starts_with('#')
    {
        return true;
    }
    !trimmed.contains(':')
}

fn render_warning_inline_md(idx: &StaticIndex<'_>, text: &str, base: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let Some(open) = rest.find('[') else {
            out.push_str(&inline_md(idx, rest, base));
            break;
        };
        out.push_str(&inline_md(idx, &rest[..open], base));
        let after_open = &rest[open + 1..];
        let Some(close_bracket) = after_open.find("](") else {
            out.push('[');
            rest = after_open;
            continue;
        };
        let label = &after_open[..close_bracket];
        let after_paren = &after_open[close_bracket + 2..];
        let Some(close_paren) = after_paren.find(')') else {
            out.push('[');
            rest = after_open;
            continue;
        };
        let url = after_paren[..close_paren].trim();
        if is_safe_warning_url(url) {
            let ext_attrs = if url.starts_with("http://") || url.starts_with("https://") {
                " target=\"_blank\" rel=\"noopener noreferrer\""
            } else {
                ""
            };
            let _ = write!(
                out,
                "<a href=\"{}\" class=\"ssg-warn-link\"{ext_attrs}>{}</a>",
                escape_html(url),
                inline_md_plain(label)
            );
        } else {
            out.push_str(&inline_md_plain(label));
        }
        rest = &after_paren[close_paren + 1..];
    }
    out
}

fn warning_icon_svg(level: &str) -> &'static str {
    match level {
        "important" => {
            "<svg class=\"ssg-warn-icon\" width=\"16\" height=\"16\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><circle cx=\"12\" cy=\"12\" r=\"10\"/><line x1=\"12\" y1=\"8\" x2=\"12\" y2=\"12\"/><line x1=\"12\" y1=\"16\" x2=\"12.01\" y2=\"16\"/></svg>"
        }
        "danger" => {
            "<svg class=\"ssg-warn-icon\" width=\"16\" height=\"16\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><polygon points=\"7.86 2 16.14 2 22 7.86 22 16.14 16.14 22 7.86 22 2 16.14 2 7.86 7.86 2\"/><line x1=\"12\" y1=\"8\" x2=\"12\" y2=\"12\"/><line x1=\"12\" y1=\"16\" x2=\"12.01\" y2=\"16\"/></svg>"
        }
        "info" => {
            "<svg class=\"ssg-warn-icon\" width=\"16\" height=\"16\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><circle cx=\"12\" cy=\"12\" r=\"10\"/><line x1=\"12\" y1=\"16\" x2=\"12\" y2=\"12\"/><line x1=\"12\" y1=\"8\" x2=\"12.01\" y2=\"8\"/></svg>"
        }
        _ => {
            "<svg class=\"ssg-warn-icon\" width=\"16\" height=\"16\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><path d=\"m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3Z\"/><line x1=\"12\" y1=\"9\" x2=\"12\" y2=\"13\"/><line x1=\"12\" y1=\"17\" x2=\"12.01\" y2=\"17\"/></svg>"
        }
    }
}

fn render_site_warnings(idx: &StaticIndex<'_>, base: &str) -> String {
    if idx.spec.warnings.is_empty() {
        return String::new();
    }
    let mut out =
        String::from("<div class=\"ssg-warnings\" role=\"region\" aria-label=\"Site notices\">");
    for (i, w) in idx.spec.warnings.iter().enumerate() {
        let level = match w.level.trim().to_ascii_lowercase().as_str() {
            "important" => "important",
            "danger" | "caution" | "error" => "danger",
            "info" | "note" => "info",
            _ => "warning",
        };
        let mut msg_html = String::new();
        for line in w.message.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let _ = write!(
                msg_html,
                "<p>{}</p>",
                render_warning_inline_md(idx, trimmed, base)
            );
        }
        let title_html = if w.title.trim().is_empty() {
            String::new()
        } else {
            format!(
                "<div class=\"ssg-warn-title\">{}</div>",
                escape_html(w.title.trim())
            )
        };
        let icon = warning_icon_svg(level);
        if w.dismissible {
            let _ = write!(
                out,
                "<div class=\"ssg-warn-item\"><input type=\"checkbox\" id=\"ssg-warn-dismiss-{i}\" class=\"ssg-warn-toggle\" aria-hidden=\"true\" /><div class=\"ssg-warn ssg-warn-{level}\" role=\"alert\">{icon}<div class=\"ssg-warn-body\">{title_html}<div class=\"ssg-warn-msg\">{msg_html}</div></div><label for=\"ssg-warn-dismiss-{i}\" class=\"ssg-warn-close\" title=\"Dismiss\" aria-label=\"Dismiss notice\">×</label></div></div>"
            );
        } else {
            let _ = write!(
                out,
                "<div class=\"ssg-warn ssg-warn-{level}\" role=\"alert\">{icon}<div class=\"ssg-warn-body\">{title_html}<div class=\"ssg-warn-msg\">{msg_html}</div></div></div>"
            );
        }
    }
    out.push_str("</div>");
    out
}

fn is_github_url(url: &str) -> bool {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"));
    let Some(rest) = rest else {
        return false;
    };
    let host = rest
        .split(['/', '?', '#', ':'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    host == "github.com" || host.ends_with(".github.com")
}

fn repo_icon_svg(is_github: bool) -> &'static str {
    if is_github {
        "<svg viewBox=\"0 0 24 24\" width=\"16\" height=\"16\" fill=\"currentColor\" aria-hidden=\"true\"><path d=\"M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12\"/></svg>"
    } else {
        "<svg viewBox=\"0 0 24 24\" width=\"16\" height=\"16\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><path d=\"M15 3h6v6\"/><path d=\"M10 14 21 3\"/><path d=\"M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6\"/></svg>"
    }
}

#[allow(clippy::too_many_arguments)]
fn render_page(
    idx: &StaticIndex<'_>,
    base: &str,
    route: &str,
    title: &str,
    description: &str,
    active_cat_slug: Option<&str>,
    active_ep_id: Option<&str>,
    has_extra_js: bool,
    main_html: &str,
) -> String {
    let sidebar = render_sidebar_inner(idx, base, route, active_cat_slug, active_ep_id);
    let (favicon_tag, brand_icon_html) = if let Some(ref logo) = idx.spec.logo {
        let escaped_logo = escape_html(&format!("{base}/{logo}"));
        let type_attr = logo_mime(logo)
            .map(|m| format!(" type=\"{m}\""))
            .unwrap_or_default();
        (
            format!("<link rel=\"icon\"{type_attr} href=\"{escaped_logo}\" />\n    "),
            format!(
                "<img src=\"{escaped_logo}\" alt=\"\" class=\"ssg-brand-logo\" width=\"24\" height=\"24\" />"
            ),
        )
    } else {
        let brand_mark: String = idx.brand.chars().take(2).collect();
        (
            String::new(),
            format!(
                "<span class=\"ssg-brand-mark\">{}</span>",
                escape_html(&brand_mark)
            ),
        )
    };
    let extra_script_tag = if has_extra_js {
        format!("<script defer src=\"{base}/assets/extra.js\"></script>\n    ")
    } else {
        String::new()
    };
    let ver_badge = if idx.spec.client_version.is_empty() {
        String::new()
    } else {
        format!(
            "<span class=\"ssg-ver\">v{}</span>",
            escape_html(&idx.spec.client_version)
        )
    };
    let page_title = if title.is_empty() {
        idx.spec.title.clone()
    } else {
        format!("{title} - {}", idx.spec.title)
    };
    let warnings_html = render_site_warnings(idx, base);
    let repo_btn_html = if let Some(ref repo_url) = idx.spec.repository {
        let gh = is_github_url(repo_url);
        let label = if gh {
            "View on GitHub"
        } else {
            "View repository"
        };
        format!(
            "<a href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\" class=\"ssg-icon-btn\" title=\"{label}\" aria-label=\"{label}\">{}</a>",
            escape_html(repo_url),
            repo_icon_svg(gh)
        )
    } else {
        String::new()
    };

    format!(
        "<!DOCTYPE html>\n\
<html lang=\"en\">\n\
  <head>\n\
    <meta charset=\"utf-8\" />\n\
    <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\" />\n\
    <title>{}</title>\n\
    <meta name=\"description\" content=\"{}\" />\n\
    {favicon_tag}<link rel=\"stylesheet\" href=\"{base}/assets/app.css\" />\n\
    <script>(function(){{try{{var t=localStorage.getItem(\"apidoc_theme\");if(t===\"dark\"||t===\"light\"){{document.documentElement.setAttribute(\"data-theme\",t);if(t===\"dark\")document.documentElement.classList.add(\"dark\");}}}}catch(e){{}}}})();</script>\n\
    {extra_script_tag}<script type=\"module\" src=\"{base}/assets/app.js\"></script>\n\
  </head>\n\
  <body>\n\
    <div id=\"root\" data-apidoc-base=\"{base}\" data-apidoc-route=\"{}\">\n\
      <div class=\"ssg-shell\">\n\
        <input type=\"checkbox\" id=\"ssg-nav-toggle\" class=\"ssg-nav-toggle\" aria-hidden=\"true\" />\n\
        <header class=\"ssg-header\">\n\
          <div class=\"ssg-header-left\">\n\
            <label for=\"ssg-nav-toggle\" class=\"ssg-nav-btn\" aria-label=\"Toggle navigation\">☰</label>\n\
            <a href=\"{base}/index.html\" class=\"ssg-brand\">\n\
              {brand_icon_html}\n\
              <span>{}</span>\n\
            </a>\n\
            {ver_badge}\n\
          </div>\n\
          <div class=\"ssg-header-right\">\n\
            <div class=\"ssg-header-links\">\n\
              <a href=\"{base}/endpoints/index.html\" class=\"ssg-header-link\">All Endpoints</a>\n\
              <a href=\"{base}/variables/index.html\" class=\"ssg-header-link\">Shared Variables</a>\n\
              <a href=\"{base}/openapi.json\" download=\"openapi.json\" class=\"ssg-header-link\">openapi.json</a>\n\
              <a href=\"{base}/spec.json\" download=\"spec.json\" class=\"ssg-header-link\">spec.json</a>\n\
            </div>\n\
            {repo_btn_html}\n\
          </div>\n\
        </header>\n\
        <div class=\"ssg-body\">\n\
          <aside class=\"ssg-sidebar\">{sidebar}</aside>\n\
          <main class=\"ssg-main\">{warnings_html}{main_html}</main>\n\
        </div>\n\
      </div>\n\
    </div>\n\
  </body>\n\
</html>\n",
        escape_html(&page_title),
        escape_html(description),
        escape_html(route),
        escape_html(&idx.brand),
    )
}

fn render_overview_page(idx: &StaticIndex<'_>, base: &str) -> String {
    let total = idx.spec.endpoints.len();
    let pct = if total > 0 {
        format!("{:.1}", (idx.typed_count as f64 / total as f64) * 100.0)
    } else {
        "0.0".to_owned()
    };

    let mut out = String::from("<div class=\"ssg-container\">");
    out.push_str("<section class=\"ssg-hero\"><div class=\"ssg-row\">");
    if !idx.spec.client_version.is_empty() {
        let _ = write!(
            out,
            "<span class=\"ssg-badge\">Client v{}</span>",
            escape_html(&idx.spec.client_version)
        );
    }
    if !idx.spec.sdk_version.is_empty() {
        let _ = write!(
            out,
            "<span class=\"ssg-badge\">SDK v{}</span>",
            escape_html(&idx.spec.sdk_version)
        );
    }
    if !idx.spec.kernel_version.is_empty() {
        let _ = write!(
            out,
            "<span class=\"ssg-badge\">Kernel v{}</span>",
            escape_html(&idx.spec.kernel_version)
        );
    }
    let _ = write!(
        out,
        "<span class=\"ssg-badge\">{}</span></div>",
        escape_html(&idx.crate_label)
    );

    let _ = write!(
        out,
        "<h1 class=\"ssg-h1\">{}</h1>\
         <p class=\"ssg-lead\">Generated via static AST analysis of <code class=\"ssg-inline-code\">{}</code> request structs, response schemas, and verified <code class=\"ssg-inline-code\">#[cfg(test)]</code> signing vectors. Fully readable without JavaScript.</p>\
         <div class=\"ssg-row\">\
           <a href=\"{base}/quickstart/index.html\" class=\"ssg-btn ssg-btn-primary\">Quickstart Guide</a>\
           <a href=\"{base}/endpoints/index.html\" class=\"ssg-btn\">Browse Endpoints →</a>\
           <a href=\"{base}/openapi.json\" download=\"openapi.json\" class=\"ssg-btn\">Download OpenAPI 3.1</a>\
         </div>",
        escape_html(&idx.spec.title),
        escape_html(&idx.crate_label),
    );

    let stats_cls = if idx.show_typed {
        "ssg-stats ssg-stats-6"
    } else {
        "ssg-stats"
    };
    let _ = write!(out, "<div class=\"{stats_cls}\">");
    let _ = write!(
        out,
        "<a href=\"{base}/endpoints/index.html\" class=\"ssg-stat\"><div class=\"ssg-stat-val\">{total}</div><div class=\"ssg-stat-lbl\">Endpoints</div></a>"
    );
    if idx.show_typed {
        let _ = write!(
            out,
            "<a href=\"{base}/typed/index.html\" class=\"ssg-stat\"><div class=\"ssg-stat-val\">{}</div><div class=\"ssg-stat-lbl\">Typed ({pct}%)</div></a>",
            idx.typed_count
        );
    }
    let _ = write!(
        out,
        "<a href=\"{base}/profiles/index.html\" class=\"ssg-stat\"><div class=\"ssg-stat-val\">{}</div><div class=\"ssg-stat-lbl\">Profiles</div></a>\
         <a href=\"{base}/tokens/index.html\" class=\"ssg-stat\"><div class=\"ssg-stat-val\">{}</div><div class=\"ssg-stat-lbl\">Tokens</div></a>\
         <a href=\"{base}/constants/index.html\" class=\"ssg-stat\"><div class=\"ssg-stat-val\">{}</div><div class=\"ssg-stat-lbl\">Constants</div></a>\
         <a href=\"{base}/algorithms/index.html\" class=\"ssg-stat\"><div class=\"ssg-stat-val\">{}</div><div class=\"ssg-stat-lbl\">Algorithms</div></a></div></section>",
        idx.spec.profiles.len(),
        idx.spec.tokens.len(),
        idx.spec.constants.len(),
        idx.spec.algorithms.len(),
    );

    if !idx.spec.workflows.is_empty() {
        let _ = write!(
            out,
            "<section class=\"ssg-section\"><div class=\"ssg-section-hdr\"><h2 class=\"ssg-h2\">Start with a Workflow</h2><a href=\"{base}/workflows/index.html\" class=\"ssg-text\">View all →</a></div><div class=\"ssg-card-list\">"
        );
        for w in &idx.spec.workflows {
            let _ = write!(
                out,
                "<a href=\"{base}/workflows/index.html#item-workflows-{}\" class=\"ssg-list-row\"><div style=\"min-width:0;flex:1\"><div class=\"ssg-h3\">{}</div><div class=\"ssg-text\">{}</div></div><span class=\"ssg-badge\">{} steps</span></a>",
                w.id,
                escape_html(&w.name),
                inline_md_plain(&w.summary),
                w.steps.len()
            );
        }
        out.push_str("</div></section>");
    }

    // Foundations grid
    let _ = write!(
        out,
        "<section class=\"ssg-section\"><h2 class=\"ssg-h2\">Protocol Foundations</h2><div class=\"ssg-grid-2\">\
         <a href=\"{base}/tokens/index.html\" class=\"ssg-card\"><div class=\"ssg-row-between\"><span class=\"ssg-h3\">Tokens &amp; Auth DAG</span><span class=\"ssg-badge\">{}</span></div><p class=\"ssg-text\">Acquisition order and provenance for device, session, and operation tokens.</p></a>\
         <a href=\"{base}/profiles/index.html\" class=\"ssg-card\"><div class=\"ssg-row-between\"><span class=\"ssg-h3\">Transport Profiles</span><span class=\"ssg-badge\">{}</span></div><p class=\"ssg-text\">Base hosts, User-Agent strings, cookie templates, and signed query suffixes.</p></a>\
         <a href=\"{base}/algorithms/index.html\" class=\"ssg-card\"><div class=\"ssg-row-between\"><span class=\"ssg-h3\">Crypto &amp; Algorithms</span><span class=\"ssg-badge\">{}</span></div><p class=\"ssg-text\">Verified Rust #[cfg(test)] signing and decoding vectors.</p></a>\
         <a href=\"{base}/encodings/index.html\" class=\"ssg-card\"><div class=\"ssg-row-between\"><span class=\"ssg-h3\">Wire Encodings</span><span class=\"ssg-badge\">{}</span></div><p class=\"ssg-text\">Exact serialization rules for paths, JSON-in-form fields, and checksums.</p></a>\
         </div></section>",
        idx.spec.tokens.len(),
        idx.spec.profiles.len(),
        idx.spec.algorithms.len(),
        idx.spec.encodings.len(),
    );

    // Categories grid
    out.push_str("<section class=\"ssg-section\"><h2 class=\"ssg-h2\">API Categories</h2><div class=\"ssg-grid-3\">");
    for cat in &idx.categories {
        let count_lbl = if idx.show_typed && cat.typed_count > 0 {
            format!("{}/{}", cat.typed_count, cat.endpoints.len())
        } else {
            cat.endpoints.len().to_string()
        };
        let _ = write!(
            out,
            "<a href=\"{base}/category/{}/index.html\" class=\"ssg-card\"><div class=\"ssg-row-between\"><span class=\"ssg-h3\">{}</span><span class=\"ssg-badge\">{count_lbl}</span></div><p class=\"ssg-text\" style=\"font-size:0.78rem\">{}</p></a>",
            cat.slug,
            escape_html(&cat.short_label),
            inline_md_plain(&cat.description)
        );
    }
    out.push_str("</div></section>");

    if !idx.spec.artifacts.is_empty() {
        out.push_str("<section class=\"ssg-section\"><details class=\"ssg-details ssg-card\"><summary>▸ Analyzed Binary Artifacts (");
        let _ = write!(
            out,
            "{})</summary><div class=\"ssg-details-body ssg-table-wrap\"><table class=\"ssg-table\"><thead><tr><th>Artifact</th><th>SHA-256</th></tr></thead><tbody>",
            idx.spec.artifacts.len()
        );
        for a in &idx.spec.artifacts {
            let _ = write!(
                out,
                "<tr><td class=\"ssg-mono\">{}</td><td class=\"ssg-mono ssg-muted ssg-break\">{}</td></tr>",
                escape_html(&a.name),
                escape_html(&a.sha256)
            );
        }
        out.push_str("</tbody></table></div></details></section>");
    }

    out.push_str("</div>");
    out
}

fn render_quickstart_page(idx: &StaticIndex<'_>, base: &str) -> String {
    let mut out = String::from("<div class=\"ssg-container ssg-container-narrow\">");
    let _ = write!(
        out,
        "<header class=\"ssg-page-hdr\">\
           <div class=\"ssg-crumbs\"><a href=\"{base}/index.html\">Overview</a><span>/</span><span>Quickstart</span></div>\
           <h1 class=\"ssg-h1\">Quickstart Guide</h1>\
           <p class=\"ssg-lead\">Authenticate, sign requests, bootstrap session state, and execute your first API call using <code class=\"ssg-inline-code\">{}</code> or raw HTTP.</p>\
         </header>",
        escape_html(&idx.crate_label)
    );

    // Step 1: Profiles
    out.push_str("<section class=\"ssg-section\"><div class=\"ssg-row\"><span class=\"ssg-step-num\">1</span><h2 class=\"ssg-h2\">Auth &amp; Signing Profiles</h2></div><div class=\"ssg-grid-2\">");
    for p in idx.spec.profiles.iter().take(4) {
        let host = p
            .host
            .strip_prefix("https://")
            .or_else(|| p.host.strip_prefix("http://"))
            .unwrap_or(&p.host);
        let _ = write!(
            out,
            "<a href=\"{base}/profiles/index.html#item-profiles-{}\" class=\"ssg-card\">\
               <div class=\"ssg-row-between\"><span class=\"ssg-mono\" style=\"font-weight:600;font-size:0.8rem\">{}</span><span class=\"ssg-badge\">{}</span></div>\
               <div class=\"ssg-mono ssg-muted\" style=\"font-size:0.72rem;word-break:break-word\">{}</div>\
               <div class=\"ssg-mono ssg-muted ssg-break\" style=\"font-size:0.7rem\">{}</div>\
             </a>",
            p.id,
            escape_html(&p.id),
            escape_html(host),
            highlight_signing(&p.signing_scheme),
            escape_html(&p.cookies)
        );
    }
    out.push_str("</div></section>");

    // Step 2: Token bootstrap stages
    let mut stages: BTreeMap<u8, (String, Vec<&TokenSpec>)> = BTreeMap::new();
    for t in &idx.spec.tokens {
        let entry = stages
            .entry(t.stage)
            .or_insert_with(|| (t.stage_label.clone(), Vec::new()));
        entry.1.push(t);
    }
    out.push_str("<section class=\"ssg-section\"><div class=\"ssg-row\"><span class=\"ssg-step-num\">2</span><h2 class=\"ssg-h2\">Token Acquisition Stages</h2></div><div class=\"ssg-card-list\">");
    for (stage, (label, items)) in &stages {
        out.push_str(
            "<div style=\"padding:0.85rem 1rem;display:flex;flex-direction:column;gap:0.5rem\">",
        );
        let _ = write!(
            out,
            "<div class=\"ssg-row-between\"><span style=\"font-size:0.85rem;font-weight:600\">Stage {stage}: {}</span><div class=\"ssg-row\">",
            escape_html(label)
        );
        for t in items {
            let _ = write!(
                out,
                "<a href=\"{base}/tokens/index.html#item-tokens-{}\" class=\"ssg-badge\">{}</a>",
                t.id,
                escape_html(&t.name)
            );
        }
        out.push_str("</div></div>");
        let _ = write!(
            out,
            "<details class=\"ssg-details\"><summary>▸ Show all {} source{}</summary><div class=\"ssg-details-body\" style=\"display:flex;flex-direction:column;gap:0.35rem\">",
            items.len(),
            if items.len() == 1 { "" } else { "s" }
        );
        for t in items {
            let _ = write!(
                out,
                "<div class=\"ssg-row\" style=\"font-size:0.76rem\"><a href=\"{base}/tokens/index.html#item-tokens-{}\" class=\"ssg-badge\">{}</a><span class=\"ssg-muted ssg-mono ssg-break\">{}</span></div>",
                t.id,
                escape_html(&t.name),
                escape_html(&t.produced_by)
            );
        }
        out.push_str("</div></details></div>");
    }
    out.push_str("</div></section>");

    // Step 3: Sample request
    let sample_ep = idx
        .spec
        .endpoints
        .iter()
        .find(|e| {
            e.method.eq_ignore_ascii_case("GET")
                && e.wire_example.is_some()
                && e.response_example.is_some()
                && (e.id.contains("uinfo")
                    || e.id.contains("quota")
                    || e.path.contains("uinfo")
                    || e.path.contains("quota"))
        })
        .or_else(|| {
            idx.spec
                .endpoints
                .iter()
                .find(|e| e.wire_example.is_some() && e.response_example.is_some())
        })
        .or_else(|| idx.spec.endpoints.first());

    if let Some(ep) = sample_ep {
        let http_html = ep.wire_example.as_ref().map(|w| highlight_http(w, false));
        let curl_html = ep.wire_example.as_ref().map(highlight_curl);
        let rust_html = ep.rust_snippet.as_deref().map(highlight_rust);
        let _ = write!(
            out,
            "<section class=\"ssg-section\">\
               <div class=\"ssg-row\"><span class=\"ssg-step-num\">3</span><h2 class=\"ssg-h2\">Make Your First Request</h2></div>\
               <div class=\"ssg-row\"><span class=\"{}\">{}</span><a href=\"{base}/endpoint/{}/index.html\" class=\"ssg-inline-code\">{}</a></div>\
               {}",
            method_badge_class(&ep.method),
            escape_html(&ep.method),
            ep.id,
            escape_html(&get_display_path(ep)),
            render_request_tabs(
                "qs",
                http_html.as_deref(),
                curl_html.as_deref(),
                rust_html.as_deref()
            )
        );
        if let Some(resp) = &ep.response_example {
            let pretty = serde_json::to_string_pretty(resp).unwrap_or_default();
            let _ = write!(
                out,
                "<div class=\"ssg-code\"><div class=\"ssg-code-hdr\"><span>Example Response JSON</span></div><pre class=\"ssg-pre\">{}</pre></div>",
                highlight_json(&pretty)
            );
        }
        out.push_str("</section>");
    }

    out.push_str("</div>");
    out
}

fn render_workflows_page(idx: &StaticIndex<'_>, base: &str) -> String {
    let mut out = String::from("<div class=\"ssg-container ssg-container-narrow\">");
    let _ = write!(
        out,
        "<header class=\"ssg-page-hdr\">\
           <div class=\"ssg-crumbs\"><a href=\"{base}/index.html\">Overview</a><span>/</span><span>Workflows</span></div>\
           <h1 class=\"ssg-h1\">Multi-Step Protocol Workflows</h1>\
           <p class=\"ssg-lead\">End-to-end call sequences showing how tokens, checksums, and session state flow across endpoints.</p>\
         </header><div class=\"ssg-row\">"
    );
    for w in &idx.spec.workflows {
        let _ = write!(
            out,
            "<a href=\"#item-workflows-{}\" class=\"ssg-pill\"><span>{}</span><span class=\"ssg-muted\">{}</span></a>",
            w.id,
            escape_html(&w.name),
            w.steps.len()
        );
    }
    out.push_str("</div>");

    for w in &idx.spec.workflows {
        let _ = write!(
            out,
            "<section id=\"item-workflows-{}\" class=\"ssg-card\">\
               <div class=\"ssg-row-between\"><h2 class=\"ssg-h2\">{}</h2><span class=\"ssg-badge\">{} steps</span></div>\
               <p class=\"ssg-text\">{}</p><ol class=\"ssg-steps\">",
            w.id,
            escape_html(&w.name),
            w.steps.len(),
            inline_md(idx, &w.summary, base)
        );
        for s in &w.steps {
            out.push_str("<li class=\"ssg-step\">");
            let _ = write!(out, "<span class=\"ssg-step-num\">{}</span>", s.order);
            out.push_str("<div class=\"ssg-step-body\"><div class=\"ssg-row-between\">");
            let _ = write!(
                out,
                "<strong style=\"font-size:0.85rem\">{}</strong>",
                escape_html(&s.title)
            );
            if let Some(ep_id) = &s.endpoint_id {
                if let Some(ep) = idx.ep_by_id.get(ep_id.as_str()) {
                    let _ = write!(
                        out,
                        "<a href=\"{base}/endpoint/{ep_id}/index.html\" class=\"ssg-row\" style=\"gap:0.35rem\"><span class=\"{}\">{}</span><code class=\"ssg-inline-code\">{}</code></a>",
                        method_badge_class(&ep.method),
                        escape_html(&ep.method),
                        escape_html(&get_display_path(ep))
                    );
                } else {
                    let _ = write!(
                        out,
                        "<a href=\"{base}/endpoint/{ep_id}/index.html\" class=\"ssg-badge\">{}</a>",
                        escape_html(ep_id)
                    );
                }
            } else {
                out.push_str("<span class=\"ssg-badge\">Local / CDN</span>");
            }
            let _ = write!(
                out,
                "</div><p class=\"ssg-text\" style=\"font-size:0.8rem\">{}</p>",
                inline_md(idx, &s.detail, base)
            );
            if !s.produces.is_empty() {
                out.push_str("<div class=\"ssg-row\" style=\"font-size:0.72rem\"><span class=\"ssg-muted\">Produces:</span>");
                for p in &s.produces {
                    if let Some(href) = idx.resolve_ref_href(p, base) {
                        let _ = write!(
                            out,
                            "<a href=\"{}\" class=\"ssg-badge\">{}</a>",
                            escape_html(&href),
                            escape_html(p)
                        );
                    } else {
                        let _ = write!(out, "<span class=\"ssg-badge\">{}</span>", escape_html(p));
                    }
                }
                out.push_str("</div>");
            }
            out.push_str("</div></li>");
        }
        out.push_str("</ol></section>");
    }

    out.push_str("</div>");
    out
}

fn render_profiles_page(idx: &StaticIndex<'_>, base: &str) -> String {
    let mut out = String::from("<div class=\"ssg-container ssg-container-narrow\">");
    let _ = write!(
        out,
        "<header class=\"ssg-page-hdr\">\
           <div class=\"ssg-crumbs\"><a href=\"{base}/index.html\">Overview</a><span>/</span><span>Transport Profiles</span></div>\
           <h1 class=\"ssg-h1\">Transport Profiles</h1>\
           <p class=\"ssg-lead\">Every endpoint binds to a transport profile declaring its base host, <code class=\"ssg-inline-code\">User-Agent</code>, cookies, and automatic query signing suffix.</p>\
         </header><div class=\"ssg-row\">"
    );
    for p in &idx.spec.profiles {
        let total = idx.prof_stats.get(p.id.as_str()).map_or(0, |s| s.0);
        let _ = write!(
            out,
            "<a href=\"#item-profiles-{}\" class=\"ssg-pill\"><span>{}</span><span class=\"ssg-muted\">{total}</span></a>",
            p.id,
            escape_html(&p.id)
        );
    }
    out.push_str("</div>");

    for p in &idx.spec.profiles {
        let total = idx.prof_stats.get(p.id.as_str()).map_or(0, |s| s.0);
        let _ = write!(
            out,
            "<section id=\"item-profiles-{}\" class=\"ssg-card\">\
               <div class=\"ssg-row-between\">\
                 <div style=\"min-width:0;flex:1\">\
                   <div class=\"ssg-row\"><h2 class=\"ssg-h2\">{}</h2><span class=\"ssg-badge\">{}</span></div>\
                   <p class=\"ssg-text\" style=\"margin-top:0.25rem\">{}</p>\
                 </div>\
                 <div class=\"ssg-row\"><span class=\"ssg-badge\">{}</span><span class=\"ssg-badge\">{total} endpoints</span></div>\
               </div>\
               <div class=\"ssg-kv\">\
                 <div class=\"ssg-kv-row\"><div class=\"ssg-kv-k\">User-Agent</div><div class=\"ssg-kv-v\">{}</div></div>\
                 <div class=\"ssg-kv-row\"><div class=\"ssg-kv-k\">Cookies</div><div class=\"ssg-kv-v\">{}</div></div>\
                 <div class=\"ssg-kv-row\"><div class=\"ssg-kv-k\">Signing</div><div class=\"ssg-kv-v\">{}</div></div>\
                 <div class=\"ssg-kv-row\"><div class=\"ssg-kv-k\">Auto Query</div><div class=\"ssg-kv-v\">{}</div></div>\
               </div>\
             </section>",
            p.id,
            escape_html(&p.name),
            escape_html(&p.id),
            inline_md(idx, &p.description, base),
            escape_html(&p.host),
            escape_html(&p.user_agent_example),
            escape_html(&p.cookies),
            highlight_signing(&p.signing_scheme),
            if p.auto_query_params.is_empty() {
                "<span class=\"ssg-muted\">none</span>".to_owned()
            } else {
                p.auto_query_params
                    .iter()
                    .map(|q| escape_html(q))
                    .collect::<Vec<_>>()
                    .join("&amp;")
            }
        );
    }

    out.push_str("</div>");
    out
}

fn render_tokens_page(idx: &StaticIndex<'_>, base: &str) -> String {
    let mut stages: BTreeMap<u8, (String, Vec<&TokenSpec>)> = BTreeMap::new();
    for t in &idx.spec.tokens {
        let e = stages
            .entry(t.stage)
            .or_insert_with(|| (t.stage_label.clone(), Vec::new()));
        e.1.push(t);
    }

    let mut out = String::from("<div class=\"ssg-container ssg-container-narrow\">");
    let _ = write!(
        out,
        "<header class=\"ssg-page-hdr\">\
           <div class=\"ssg-crumbs\"><a href=\"{base}/index.html\">Overview</a><span>/</span><span>Tokens &amp; Auth DAG</span></div>\
           <h1 class=\"ssg-h1\">Tokens &amp; Auth DAG</h1>\
           <p class=\"ssg-lead\">Dependency-ordered acquisition stages for device identifiers, session cookies, and operation tokens.</p>\
         </header><div class=\"ssg-row\">"
    );
    for (stage, (label, _)) in &stages {
        let _ = write!(
            out,
            "<a href=\"#stage-{stage}\" class=\"ssg-pill\">Stage {stage}: {}</a>",
            escape_html(label)
        );
    }
    out.push_str("</div>");

    for (stage, (label, tokens)) in &stages {
        let _ = write!(
            out,
            "<section id=\"stage-{stage}\" class=\"ssg-section\"><h2 class=\"ssg-h2\">Stage {stage}: {}</h2>",
            escape_html(label)
        );
        for t in tokens {
            let _ = write!(
                out,
                "<article id=\"item-tokens-{}\" class=\"ssg-card\">\
                   <div class=\"ssg-row-between\">\
                     <div class=\"ssg-row\"><h3 class=\"ssg-h3 ssg-mono\">{}</h3><span class=\"ssg-badge\">{}</span><span class=\"ssg-badge\">{}</span></div>\
                   </div>\
                   <p class=\"ssg-text\">{}</p>\
                   <div class=\"ssg-kv\">\
                     <div class=\"ssg-kv-row\"><div class=\"ssg-kv-k\">Produced by</div><div class=\"ssg-kv-v\">{}</div></div>\
                     <div class=\"ssg-kv-row\"><div class=\"ssg-kv-k\">Example</div><div class=\"ssg-kv-v\">{}</div></div>",
                t.id,
                escape_html(&t.name),
                escape_html(&t.ty),
                escape_html(&t.encoding),
                inline_md(idx, &t.description, base),
                if let Some(ep_id) = &t.produced_by_endpoint {
                    format!(
                        "<a href=\"{base}/endpoint/{ep_id}/index.html\" style=\"text-decoration:underline\">{}</a>",
                        escape_html(&t.produced_by)
                    )
                } else {
                    escape_html(&t.produced_by)
                },
                highlight_value(&t.example),
            );
            if !t.consumed_by.is_empty() {
                let items = t
                    .consumed_by
                    .iter()
                    .map(|c| {
                        if let Some(href) = idx.resolve_ref_href(c, base) {
                            format!(
                                "<a href=\"{}\" class=\"ssg-badge\">{}</a>",
                                escape_html(&href),
                                escape_html(c)
                            )
                        } else {
                            format!("<span class=\"ssg-badge\">{}</span>", escape_html(c))
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                let _ = write!(
                    out,
                    "<div class=\"ssg-kv-row\"><div class=\"ssg-kv-k\">Consumed by</div><div class=\"ssg-row\">{items}</div></div>"
                );
            }
            out.push_str("</div></article>");
        }
        out.push_str("</section>");
    }

    out.push_str("</div>");
    out
}

fn render_variables_index_page(idx: &StaticIndex<'_>, base: &str) -> String {
    let mut out = String::from("<div class=\"ssg-container\">");
    let _ = write!(
        out,
        "<header class=\"ssg-page-hdr\">\
           <div class=\"ssg-crumbs\"><a href=\"{base}/index.html\">Overview</a><span>/</span><span>Shared Variables</span></div>\
           <h1 class=\"ssg-h1\">Shared Variables &amp; Data Flow</h1>\
           <p class=\"ssg-lead\">Cross-endpoint variable graph linking response producers to request parameter consumers and reusable schemas.</p>\
         </header>\
         <div class=\"ssg-table-wrap\"><table class=\"ssg-table\">\
         <thead><tr><th>Variable</th><th>Kind</th><th>Producers</th><th>Consumers</th><th>Schemas</th></tr></thead><tbody>"
    );
    for v in &idx.shared_vars {
        let prod_count: BTreeSet<&str> =
            v.producers.iter().map(|p| p.endpoint.id.as_str()).collect();
        let cons_count: BTreeSet<&str> =
            v.consumers.iter().map(|c| c.endpoint.id.as_str()).collect();
        let kind_badge = if v.has_flow {
            "<span class=\"ssg-badge ssg-badge-get\">Data Flow</span>"
        } else {
            "<span class=\"ssg-badge\">Shared Input</span>"
        };
        let _ = write!(
            out,
            "<tr>\
               <td><a href=\"{base}/variables/{}/index.html\" class=\"ssg-inline-code\">{}</a></td>\
               <td>{kind_badge}</td>\
               <td class=\"ssg-mono\">{}</td>\
               <td class=\"ssg-mono\">{}</td>\
               <td class=\"ssg-mono\">{}</td>\
             </tr>",
            v.id,
            escape_html(&v.id),
            prod_count.len(),
            cons_count.len(),
            v.schemas.len()
        );
    }
    out.push_str("</tbody></table></div></div>");
    out
}

fn render_variable_detail_page(_idx: &StaticIndex<'_>, v: &SharedVar<'_>, base: &str) -> String {
    let mut out = String::from("<div class=\"ssg-container\">");
    let _ = write!(
        out,
        "<header class=\"ssg-page-hdr\">\
           <div class=\"ssg-crumbs\"><a href=\"{base}/index.html\">Overview</a><span>/</span><a href=\"{base}/variables/index.html\">Shared Variables</a><span>/</span><span class=\"ssg-mono\">{}</span></div>\
           <div class=\"ssg-row\">\
             <h1 class=\"ssg-h1 ssg-mono\">{}</h1>\
             {}\
           </div>",
        escape_html(&v.id),
        escape_html(&v.id),
        if v.has_flow {
            "<span class=\"ssg-badge ssg-badge-get\">Data Flow</span>"
        } else {
            "<span class=\"ssg-badge\">Shared Input</span>"
        }
    );
    if v.aliases.len() > 1 {
        let al = v
            .aliases
            .iter()
            .map(|a| format!("<code class=\"ssg-inline-code\">{}</code>", escape_html(a)))
            .collect::<Vec<_>>()
            .join(" ");
        let _ = write!(
            out,
            "<div class=\"ssg-text\" style=\"font-size:0.78rem\">Aliases: {al}</div>"
        );
    }
    if let Some(tid) = &v.token_id {
        let _ = write!(
            out,
            "<div class=\"ssg-row\"><a href=\"{base}/tokens/index.html#item-tokens-{tid}\" class=\"ssg-badge\">token: {tid}</a></div>"
        );
    }
    out.push_str("</header>");

    if !v.producers.is_empty() {
        let mut by_ep: BTreeMap<&str, (&EndpointSpec, Vec<&str>)> = BTreeMap::new();
        for p in &v.producers {
            let entry = by_ep
                .entry(p.endpoint.id.as_str())
                .or_insert_with(|| (p.endpoint, Vec::new()));
            if !entry.1.contains(&p.field.as_str()) {
                entry.1.push(p.field.as_str());
            }
        }
        let _ = write!(
            out,
            "<section class=\"ssg-section\"><h2 class=\"ssg-h2\">Returned By ({})</h2><div class=\"ssg-table-wrap\"><table class=\"ssg-table\"><thead><tr><th>Method</th><th>Endpoint</th><th>Fields</th></tr></thead><tbody>",
            by_ep.len()
        );
        for (ep, fields) in by_ep.values() {
            let f_html = fields
                .iter()
                .map(|f| format!("<code class=\"ssg-inline-code\">{}</code>", escape_html(f)))
                .collect::<Vec<_>>()
                .join(" ");
            let _ = write!(
                out,
                "<tr><td><span class=\"{}\">{}</span></td><td><a href=\"{base}/endpoint/{}/index.html\" class=\"ssg-mono\">{}</a></td><td>{f_html}</td></tr>",
                method_badge_class(&ep.method),
                escape_html(&ep.method),
                ep.id,
                escape_html(&get_display_path(ep))
            );
        }
        out.push_str("</tbody></table></div></section>");
    }

    if !v.consumers.is_empty() {
        type ConsumerGroup<'a> = (&'a EndpointSpec, Vec<(&'a str, ParamLocation)>);
        let mut by_ep: BTreeMap<&str, ConsumerGroup<'_>> = BTreeMap::new();
        for c in &v.consumers {
            let entry = by_ep
                .entry(c.endpoint.id.as_str())
                .or_insert_with(|| (c.endpoint, Vec::new()));
            if !entry.1.iter().any(|x| x.0 == c.param && x.1 == c.location) {
                entry.1.push((c.param.as_str(), c.location));
            }
        }
        let _ = write!(
            out,
            "<section class=\"ssg-section\"><h2 class=\"ssg-h2\">Accepted By ({})</h2><div class=\"ssg-table-wrap\"><table class=\"ssg-table\"><thead><tr><th>Method</th><th>Endpoint</th><th>Parameters</th></tr></thead><tbody>",
            by_ep.len()
        );
        for (ep, params) in by_ep.values() {
            let p_html = params
                .iter()
                .map(|(n, loc)| {
                    format!(
                        "<span class=\"ssg-badge\">{} ({})</span>",
                        escape_html(n),
                        loc_key(*loc)
                    )
                })
                .collect::<Vec<_>>()
                .join(" ");
            let _ = write!(
                out,
                "<tr><td><span class=\"{}\">{}</span></td><td><a href=\"{base}/endpoint/{}/index.html\" class=\"ssg-mono\">{}</a></td><td><div class=\"ssg-row\">{p_html}</div></td></tr>",
                method_badge_class(&ep.method),
                escape_html(&ep.method),
                ep.id,
                escape_html(&get_display_path(ep))
            );
        }
        out.push_str("</tbody></table></div></section>");
    }

    if !v.schemas.is_empty() {
        let _ = write!(
            out,
            "<section class=\"ssg-section\"><h2 class=\"ssg-h2\">Schemas ({})</h2><div class=\"ssg-card-list\">",
            v.schemas.len()
        );
        for sr in &v.schemas {
            let _ = write!(
                out,
                "<a href=\"{base}/schemas/index.html#item-schemas-{}\" class=\"ssg-list-row\"><span class=\"ssg-mono\" style=\"font-weight:600\">{}</span><code class=\"ssg-inline-code\">{}</code></a>",
                sr.schema.id,
                escape_html(&sr.schema.name),
                escape_html(&sr.field)
            );
        }
        out.push_str("</div></section>");
    }

    out.push_str("</div>");
    out
}

fn render_constants_page(idx: &StaticIndex<'_>, base: &str) -> String {
    let mut groups: BTreeMap<&str, Vec<&ConstSpec>> = BTreeMap::new();
    for c in &idx.spec.constants {
        groups.entry(c.group.as_str()).or_default().push(c);
    }

    let mut out = String::from("<div class=\"ssg-container\">");
    let _ = write!(
        out,
        "<header class=\"ssg-page-hdr\">\
           <div class=\"ssg-crumbs\"><a href=\"{base}/index.html\">Overview</a><span>/</span><span>Constants &amp; Enums</span></div>\
           <h1 class=\"ssg-h1\">Constants &amp; Enums</h1>\
           <p class=\"ssg-lead\">Verified static salts, protocol constants, and enum variant values extracted from <code class=\"ssg-inline-code\">{}</code>.</p>\
         </header><div class=\"ssg-row\">",
        escape_html(&idx.crate_label)
    );
    for (g, list) in &groups {
        let _ = write!(
            out,
            "<a href=\"#const-group-{}\" class=\"ssg-pill\"><span>{}</span><span class=\"ssg-muted\">{}</span></a>",
            slugify(g),
            escape_html(g),
            list.len()
        );
    }
    out.push_str("</div>");

    for (g, list) in &groups {
        let _ = write!(
            out,
            "<section id=\"const-group-{}\" class=\"ssg-section\"><h2 class=\"ssg-h2\">{}</h2><div class=\"ssg-table-wrap\"><table class=\"ssg-table\"><thead><tr><th>Name</th><th>Type</th><th>Value</th><th>Description</th></tr></thead><tbody>",
            slugify(g),
            escape_html(g)
        );
        for c in list {
            let _ = write!(
                out,
                "<tr id=\"item-constants-{}\">\
                   <td class=\"ssg-mono\" style=\"font-weight:500\">{}</td>\
                   <td><span class=\"ssg-badge\">{}</span></td>\
                   <td class=\"ssg-mono ssg-break\">{}</td>\
                   <td class=\"ssg-text\" style=\"font-size:0.78rem\">{}</td>\
                 </tr>",
                c.id,
                escape_html(&c.name),
                escape_html(&c.ty),
                highlight_value(&c.value),
                inline_md(idx, &c.description, base)
            );
        }
        out.push_str("</tbody></table></div></section>");
    }

    out.push_str("</div>");
    out
}

fn render_encodings_page(idx: &StaticIndex<'_>, base: &str) -> String {
    let mut out = String::from("<div class=\"ssg-container ssg-container-narrow\">");
    let _ = write!(
        out,
        "<header class=\"ssg-page-hdr\">\
           <div class=\"ssg-crumbs\"><a href=\"{base}/index.html\">Overview</a><span>/</span><span>Wire Encodings</span></div>\
           <h1 class=\"ssg-h1\">Wire Encodings</h1>\
           <p class=\"ssg-lead\">Serialization rules mapping strongly typed Rust wrappers to exact HTTP wire representations.</p>\
         </header>"
    );
    for e in &idx.spec.encodings {
        let _ = write!(
            out,
            "<section id=\"item-encodings-{}\" class=\"ssg-card\">\
               <div class=\"ssg-row-between\"><div class=\"ssg-row\"><h2 class=\"ssg-h2\">{}</h2><span class=\"ssg-badge\">{}</span><span class=\"ssg-badge ssg-badge-solid\">{}</span></div></div>\
               <p class=\"ssg-text\">{}</p>\
               <div class=\"ssg-kv\">\
                 <div class=\"ssg-kv-row\"><div class=\"ssg-kv-k\">Input</div><div class=\"ssg-kv-v\">{}</div></div>\
                 <div class=\"ssg-kv-row\"><div class=\"ssg-kv-k\">Wire</div><div class=\"ssg-kv-v\">{}</div></div>\
               </div>\
             </section>",
            e.id,
            escape_html(&e.name),
            escape_html(&e.id),
            escape_html(&e.rust_type),
            inline_md(idx, &e.rule, base),
            highlight_value(&e.example_input),
            escape_html(&e.example_wire)
        );
    }
    out.push_str("</div>");
    out
}

fn render_schemas_page(idx: &StaticIndex<'_>, base: &str) -> String {
    let mut out = String::from("<div class=\"ssg-container ssg-container-narrow\">");
    let _ = write!(
        out,
        "<header class=\"ssg-page-hdr\">\
           <div class=\"ssg-crumbs\"><a href=\"{base}/index.html\">Overview</a><span>/</span><span>Schemas</span></div>\
           <h1 class=\"ssg-h1\">Reusable Request &amp; Payload Schemas</h1>\
           <p class=\"ssg-lead\">JSON Schema definitions for shared structs embedded in request parameters.</p>\
         </header><div class=\"ssg-row\">"
    );
    for s in &idx.spec.schemas {
        let _ = write!(
            out,
            "<a href=\"#item-schemas-{}\" class=\"ssg-pill\">{}</a>",
            s.id,
            escape_html(&s.name)
        );
    }
    out.push_str("</div>");

    for s in &idx.spec.schemas {
        let defs = extract_defs(&s.schema);
        let used = idx
            .schema_usage
            .get(s.id.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let _ = write!(
            out,
            "<section id=\"item-schemas-{}\" class=\"ssg-card\">\
               <div class=\"ssg-row-between\"><h2 class=\"ssg-h2 ssg-mono\">{}</h2><span class=\"ssg-mono ssg-muted\" style=\"font-size:0.72rem\">{}</span></div>\
               {}<div style=\"border:1px solid var(--border);border-radius:0.5rem;padding:0.25rem 0.85rem;background:color-mix(in srgb, var(--muted) 20%, transparent)\">{}</div>",
            s.id,
            escape_html(&s.name),
            escape_html(&s.rust_path),
            if s.description.is_empty() {
                String::new()
            } else {
                format!(
                    "<p class=\"ssg-text\">{}</p>",
                    inline_md(idx, &s.description, base)
                )
            },
            render_schema_tree(idx, &s.schema, &defs, base, 0)
        );
        if !used.is_empty() {
            out.push_str("<div class=\"ssg-row\" style=\"font-size:0.75rem\"><span class=\"ssg-muted\">Used in:</span>");
            for ep in used {
                let _ = write!(
                    out,
                    "<a href=\"{base}/endpoint/{}/index.html\" class=\"ssg-badge\">{}</a>",
                    ep.id,
                    escape_html(&ep.name)
                );
            }
            out.push_str("</div>");
        }
        out.push_str("</section>");
    }

    out.push_str("</div>");
    out
}

fn render_algorithms_page(idx: &StaticIndex<'_>, base: &str) -> String {
    let mut out = String::from("<div class=\"ssg-container ssg-container-narrow\">");
    let _ = write!(
        out,
        "<header class=\"ssg-page-hdr\">\
           <div class=\"ssg-crumbs\"><a href=\"{base}/index.html\">Overview</a><span>/</span><span>Algorithms</span></div>\
           <h1 class=\"ssg-h1\">Crypto, Signing &amp; Framing</h1>\
           <p class=\"ssg-lead\">Test vectors extracted from verified <code class=\"ssg-inline-code\">#[cfg(test)]</code> unit tests in <code class=\"ssg-inline-code\">{}</code>.</p>\
         </header>\
         <noscript><div class=\"ssg-note\">Enable JavaScript to use the interactive signing &amp; decryption calculator. All formulas and verified test vectors are readable below.</div></noscript>\
         <div class=\"ssg-row\">",
        escape_html(&idx.crate_label)
    );
    for a in &idx.spec.algorithms {
        let _ = write!(
            out,
            "<a href=\"#item-algorithms-{}\" class=\"ssg-pill\">{}</a>",
            a.id,
            escape_html(&a.id)
        );
    }
    out.push_str("</div>");

    for a in &idx.spec.algorithms {
        let same_summary =
            a.summary.trim().trim_end_matches('.') == a.name.trim().trim_end_matches('.');
        let summary_html = if same_summary || a.summary.trim().is_empty() {
            String::new()
        } else {
            format!(
                "<p class=\"ssg-text\">{}</p>",
                inline_md(idx, &a.summary, base)
            )
        };
        let _ = write!(
            out,
            "<section id=\"item-algorithms-{}\" class=\"ssg-card\">\
               <div class=\"ssg-row-between\">\
                 <div class=\"ssg-row\"><h2 class=\"ssg-h2\">{}</h2><span class=\"ssg-badge\">{}</span>{}</div>\
                 <span class=\"ssg-mono ssg-muted\" style=\"font-size:0.7rem\">{}</span>\
               </div>\
               {}{}\
               <div class=\"ssg-code\"><div class=\"ssg-code-hdr\"><span>Formula</span></div><pre class=\"ssg-pre ssg-pre-wrap\">{}</pre></div>\
               <div class=\"ssg-grid-2\">\
                 <div class=\"ssg-kv\"><div class=\"ssg-kv-row\" style=\"background:color-mix(in srgb,var(--muted) 50%,transparent)\"><strong style=\"font-size:0.72rem\">Test Vector Inputs</strong></div>",
            a.id,
            inline_md(idx, &a.name, base),
            escape_html(&a.id),
            if a.rust_name.is_empty() {
                String::new()
            } else {
                format!(
                    "<span class=\"ssg-badge ssg-badge-solid\">{}</span>",
                    escape_html(&a.rust_name)
                )
            },
            escape_html(&a.ref_addr),
            summary_html,
            a.remarks
                .as_deref()
                .map(|r| block_md(idx, r, base))
                .unwrap_or_default(),
            highlight_formula(&a.formula),
        );
        for (k, v) in &a.test_vector.inputs {
            let _ = write!(
                out,
                "<div class=\"ssg-kv-row\"><div class=\"ssg-kv-k ssg-mono\">{}</div><div class=\"ssg-kv-v\">{}</div></div>",
                escape_html(k),
                highlight_value(v)
            );
        }
        out.push_str("</div><div class=\"ssg-kv\"><div class=\"ssg-kv-row\" style=\"background:color-mix(in srgb,var(--muted) 50%,transparent)\"><strong style=\"font-size:0.72rem\">Verified Outputs</strong></div>");
        for (k, v) in &a.test_vector.outputs {
            let _ = write!(
                out,
                "<div class=\"ssg-kv-row\"><div class=\"ssg-kv-k ssg-mono\">{}</div><div class=\"ssg-kv-v\" style=\"font-weight:600\">{}</div></div>",
                escape_html(k),
                escape_html(v)
            );
        }
        out.push_str("</div></div></section>");
    }

    out.push_str("</div>");
    out
}

fn render_endpoints_table(
    idx: &StaticIndex<'_>,
    endpoints: &[&EndpointSpec],
    base: &str,
    show_typed: bool,
) -> String {
    let mut out = String::from(
        "<div class=\"ssg-table-wrap\"><table class=\"ssg-table\"><thead><tr><th>Method</th><th>Path</th><th>Name &amp; Summary</th>",
    );
    if show_typed {
        out.push_str("<th>Status</th>");
    }
    out.push_str("</tr></thead><tbody>");
    for ep in endpoints {
        let _ = write!(
            out,
            "<tr>\
               <td><span class=\"{}\">{}</span></td>\
               <td><a href=\"{base}/endpoint/{}/index.html\" class=\"ssg-mono ssg-break\" style=\"font-weight:500\">{}</a></td>\
               <td><a href=\"{base}/endpoint/{}/index.html\" style=\"font-weight:500\">{}</a><div class=\"ssg-text\" style=\"font-size:0.76rem\">{}</div></td>",
            method_badge_class(&ep.method),
            escape_html(&ep.method),
            ep.id,
            escape_html(&get_display_path(ep)),
            ep.id,
            escape_html(&ep.name),
            inline_md(idx, &ep.summary, base),
        );
        if show_typed {
            let status_cls = if ep.status == "typed" {
                "ssg-badge ssg-badge-get"
            } else {
                "ssg-badge"
            };
            let _ = write!(
                out,
                "<td><span class=\"{status_cls}\">{}</span></td>",
                escape_html(&ep.status)
            );
        }
        out.push_str("</tr>");
    }
    out.push_str("</tbody></table></div>");
    out
}

fn render_all_endpoints_page(idx: &StaticIndex<'_>, base: &str, typed_only: bool) -> String {
    let title = if typed_only {
        format!("Typed in Rust ({})", idx.crate_label)
    } else {
        "All Endpoints".to_owned()
    };
    let mut out = String::from("<div class=\"ssg-container\">");
    let _ = write!(
        out,
        "<header class=\"ssg-page-hdr\">\
           <div class=\"ssg-crumbs\"><a href=\"{base}/index.html\">Overview</a><span>/</span><span>{}</span></div>\
           <h1 class=\"ssg-h1\">{}</h1>\
           <p class=\"ssg-lead\">Browse every documented HTTP endpoint grouped by category.</p>\
         </header><div class=\"ssg-row\">",
        escape_html(&title),
        escape_html(&title)
    );
    for cat in &idx.categories {
        let count = if typed_only {
            cat.typed_count
        } else {
            cat.endpoints.len()
        };
        if count == 0 {
            continue;
        }
        let _ = write!(
            out,
            "<a href=\"#ep-{}\" class=\"ssg-pill\"><span>{}</span><span class=\"ssg-muted\">{count}</span></a>",
            cat.slug,
            escape_html(&cat.short_label)
        );
    }
    out.push_str("</div>");

    for cat in &idx.categories {
        let list: Vec<&EndpointSpec> = cat
            .endpoints
            .iter()
            .copied()
            .filter(|e| !typed_only || e.status == "typed")
            .collect();
        if list.is_empty() {
            continue;
        }
        let _ = write!(
            out,
            "<section id=\"ep-{}\" class=\"ssg-section\">\
               <div class=\"ssg-section-hdr\"><h2 class=\"ssg-h2\">{}</h2><a href=\"{base}/category/{}/index.html\" class=\"ssg-text\">Open category →</a></div>\
               {}\
             </section>",
            cat.slug,
            inline_md(idx, &cat.full_label, base),
            cat.slug,
            render_endpoints_table(idx, &list, base, idx.show_typed)
        );
    }

    out.push_str("</div>");
    out
}

fn render_category_page(idx: &StaticIndex<'_>, cat: &CategoryGroup<'_>, base: &str) -> String {
    let mut out = String::from("<div class=\"ssg-container\">");
    let _ = write!(
        out,
        "<header class=\"ssg-page-hdr\">\
           <div class=\"ssg-crumbs\"><a href=\"{base}/index.html\">Overview</a><span>/</span><a href=\"{base}/endpoints/index.html\">Endpoints</a><span>/</span><span>{}</span></div>\
           <h1 class=\"ssg-h1\">{}</h1>\
           <p class=\"ssg-lead\">{}</p>\
         </header>\
         {}",
        escape_html(&cat.short_label),
        inline_md(idx, &cat.full_label, base),
        inline_md(idx, &cat.description, base),
        render_endpoints_table(idx, &cat.endpoints, base, idx.show_typed)
    );
    out.push_str("</div>");
    out
}

fn render_param_row(idx: &StaticIndex<'_>, param: &ParamSpec, base: &str) -> String {
    let inner_ty = unwrap_inner_type(&param.ty);
    let is_linkable = !matches!(
        param.source,
        ValueSource::Constant { .. }
            | ValueSource::ConstRef { .. }
            | ValueSource::ComputedBy { .. }
    ) && inner_ty != "bool";

    let mut out = String::from(
        "<div class=\"ssg-param\"><div class=\"ssg-row-between\"><div class=\"ssg-row\">",
    );
    if is_linkable && let Some(vid) = idx.resolve_var_id(&param.name) {
        let _ = write!(
            out,
            "<a href=\"{base}/variables/{vid}/index.html\" class=\"ssg-param-name\" style=\"text-decoration:underline;text-decoration-style:dotted\">{}</a>",
            escape_html(&param.name)
        );
    } else {
        let _ = write!(
            out,
            "<span class=\"ssg-param-name\">{}</span>",
            escape_html(&param.name)
        );
    }

    // Type link
    if let Some(variants) = idx.enum_by_ty.get(inner_ty)
        && let Some(first) = variants.first()
    {
        let _ = write!(
            out,
            "<a href=\"{base}/constants/index.html#item-constants-{}\" class=\"ssg-badge\">{}</a>",
            first.id,
            escape_html(&param.ty)
        );
    } else if let Some(&sid) = idx.schema_by_name.get(inner_ty) {
        let _ = write!(
            out,
            "<a href=\"{base}/schemas/index.html#item-schemas-{sid}\" class=\"ssg-badge\">{}</a>",
            escape_html(&param.ty)
        );
    } else if let Some(&eid) = idx.enc_by_type.get(inner_ty) {
        let _ = write!(
            out,
            "<a href=\"{base}/encodings/index.html#item-encodings-{eid}\" class=\"ssg-badge\">{}</a>",
            escape_html(&param.ty)
        );
    } else {
        let _ = write!(
            out,
            "<span class=\"ssg-badge\">{}</span>",
            escape_html(&param.ty)
        );
    }

    if param.required {
        out.push_str("<span class=\"ssg-req\">required</span>");
    } else {
        out.push_str("<span class=\"ssg-opt\">optional</span>");
    }
    out.push_str("</div><div class=\"ssg-row\">");
    if !param.encoding.is_empty() && param.encoding != "plain" {
        let _ = write!(
            out,
            "<a href=\"{base}/encodings/index.html#item-encodings-{}\" class=\"ssg-badge\">{}</a>",
            param.encoding,
            escape_html(&param.encoding)
        );
    }
    match &param.source {
        ValueSource::UserInput => {}
        ValueSource::Constant { value } => {
            let _ = write!(
                out,
                "<span class=\"ssg-badge\">fixed: {}</span>",
                escape_html(value)
            );
        }
        ValueSource::ConstRef { const_id } => {
            let label = idx
                .const_by_id
                .get(const_id.as_str())
                .map_or_else(|| const_id.clone(), |c| format!("{} = {}", c.name, c.value));
            let _ = write!(
                out,
                "<a href=\"{base}/constants/index.html#item-constants-{const_id}\" class=\"ssg-badge\">{}</a>",
                escape_html(&label)
            );
        }
        ValueSource::Token { token_id } => {
            let _ = write!(
                out,
                "<a href=\"{base}/tokens/index.html#item-tokens-{token_id}\" class=\"ssg-badge\">token: {}</a>",
                escape_html(token_id)
            );
        }
        ValueSource::ProducedBy { endpoint_id, field } => {
            let _ = write!(
                out,
                "<a href=\"{base}/endpoint/{endpoint_id}/index.html\" class=\"ssg-badge\">← {}.{}</a>",
                escape_html(endpoint_id),
                escape_html(field)
            );
        }
        ValueSource::ComputedBy { algorithm_id } => {
            let _ = write!(
                out,
                "<a href=\"{base}/algorithms/index.html#item-algorithms-{algorithm_id}\" class=\"ssg-badge\">algo: {}</a>",
                escape_html(algorithm_id)
            );
        }
    }
    out.push_str("</div></div>");

    if !param.description.is_empty() {
        let _ = write!(
            out,
            "<p class=\"ssg-text\" style=\"font-size:0.82rem\">{}</p>",
            inline_md(idx, &param.description, base)
        );
    }
    if !param.example.is_empty()
        && !matches!(&param.source, ValueSource::Constant { value } if value == &param.example)
    {
        let _ = write!(
            out,
            "<div class=\"ssg-text\" style=\"font-size:0.76rem\">Example: <code class=\"ssg-inline-code\">{}</code></div>",
            highlight_value(&param.example)
        );
    }
    out.push_str("</div>");
    out
}

fn render_endpoint_detail_page(
    idx: &StaticIndex<'_>,
    ep: &EndpointSpec,
    prev: Option<&EndpointSpec>,
    next: Option<&EndpointSpec>,
    base: &str,
) -> String {
    let cat = idx
        .cat_by_raw
        .get(&ep.category)
        .map(|&i| &idx.categories[i]);
    let host = get_effective_host(idx, ep);
    let display_path = get_display_path(ep);

    let mut out = String::from("<div class=\"ssg-container ssg-container-narrow\">");
    out.push_str("<header class=\"ssg-page-hdr\"><div class=\"ssg-crumbs\">");
    let _ = write!(
        out,
        "<a href=\"{base}/index.html\">Overview</a><span>/</span>"
    );
    if let Some(c) = cat {
        let _ = write!(
            out,
            "<a href=\"{base}/category/{}/index.html\">{}</a><span>/</span>",
            c.slug,
            escape_html(&c.short_label)
        );
    }
    let _ = write!(
        out,
        "<span class=\"ssg-mono\">{}</span></div>",
        escape_html(&ep.name)
    );

    let _ = write!(
        out,
        "<div class=\"ssg-row\" style=\"margin-top:0.25rem\">\
           <span class=\"{}\" style=\"font-size:0.78rem;padding:0.18rem 0.55rem\">{}</span>\
           <h1 class=\"ssg-h1\" style=\"font-size:1.5rem\">{}</h1>\
         </div>\
         <div class=\"ssg-code\" style=\"padding:0.55rem 0.85rem;font-family:var(--font-mono);font-size:0.78rem;word-break:break-all\">{}{}</div>\
         <p class=\"ssg-lead\" style=\"font-size:0.88rem\">{}</p>\
         <div class=\"ssg-row\">\
           <a href=\"{base}/profiles/index.html#item-profiles-{}\" class=\"ssg-badge\">profile: {}</a>",
        method_badge_class(&ep.method),
        escape_html(&ep.method),
        escape_html(&ep.name),
        escape_html(&host),
        highlight_url(&display_path),
        inline_md(idx, &ep.summary, base),
        ep.profile,
        escape_html(&ep.profile),
    );
    if !ep.ref_addr.is_empty() {
        let _ = write!(
            out,
            "<span class=\"ssg-badge\">{}</span>",
            escape_html(&ep.ref_addr)
        );
    }
    if idx.show_typed {
        let _ = write!(
            out,
            "<span class=\"ssg-badge\">{}</span>",
            escape_html(&ep.status)
        );
    }
    out.push_str("</div>");

    if !ep.required_tokens.is_empty() {
        out.push_str("<div class=\"ssg-row\" style=\"font-size:0.75rem\"><span class=\"ssg-muted\">Requires:</span>");
        for tok in &ep.required_tokens {
            if idx.tok_by_id.contains_key(tok.as_str()) {
                let _ = write!(
                    out,
                    "<a href=\"{base}/tokens/index.html#item-tokens-{tok}\" class=\"ssg-badge\">{}</a>",
                    escape_html(tok)
                );
            } else {
                let _ = write!(out, "<span class=\"ssg-badge\">{}</span>", escape_html(tok));
            }
        }
        out.push_str("</div>");
    }
    out.push_str("</header>");

    if let Some(remarks) = &ep.remarks {
        let _ = write!(
            out,
            "<section class=\"ssg-section\">{}</section>",
            block_md(idx, remarks, base)
        );
    }

    // Request examples (pure CSS tabs)
    let http_html = ep.wire_example.as_ref().map(|w| highlight_http(w, false));
    let curl_html = ep.wire_example.as_ref().map(highlight_curl);
    let rust_html = ep.rust_snippet.as_deref().map(highlight_rust);
    if http_html.is_some() || curl_html.is_some() || rust_html.is_some() {
        let _ = write!(
            out,
            "<section class=\"ssg-section\"><h2 class=\"ssg-h2\">Request Example</h2>{}</section>",
            render_request_tabs(
                "ep",
                http_html.as_deref(),
                curl_html.as_deref(),
                rust_html.as_deref()
            )
        );
    }

    // Parameters grouped by location
    let loc_groups = [
        (ParamLocation::Header, "HTTP Headers"),
        (ParamLocation::FixedQuery, "Fixed Query Parameters"),
        (ParamLocation::Query, "Query Parameters"),
        (ParamLocation::Form, "Form Body"),
        (ParamLocation::JsonBody, "JSON Body"),
        (ParamLocation::RawBytes, "Raw Binary Body"),
    ];
    for (loc, heading) in loc_groups {
        let items: Vec<&ParamSpec> = ep.params.iter().filter(|p| p.location == loc).collect();
        if items.is_empty() {
            continue;
        }
        let _ = write!(
            out,
            "<section class=\"ssg-section\"><h2 class=\"ssg-h2\">{heading}</h2><div class=\"ssg-card\">"
        );
        for pm in items {
            out.push_str(&render_param_row(idx, pm, base));
        }
        out.push_str("</div></section>");
    }

    // Response codes
    if !ep.responses.is_empty() {
        out.push_str("<section class=\"ssg-section\"><h2 class=\"ssg-h2\">Responses</h2><div class=\"ssg-table-wrap\"><table class=\"ssg-table\"><thead><tr><th>Code</th><th>Meaning</th></tr></thead><tbody>");
        for r in &ep.responses {
            let _ = write!(
                out,
                "<tr><td><span class=\"ssg-badge\">{}</span></td><td class=\"ssg-text\" style=\"font-size:0.8rem\">{}</td></tr>",
                escape_html(&r.code),
                inline_md(idx, &r.description, base)
            );
        }
        out.push_str("</tbody></table></div></section>");
    }

    // Response schema tree
    if let Some(schema) = &ep.response_schema {
        let defs = extract_defs(schema);
        let _ = write!(
            out,
            "<section class=\"ssg-section\"><h2 class=\"ssg-h2\">Response Schema</h2><div class=\"ssg-card\" style=\"padding:0.25rem 1rem\">{}</div></section>",
            render_schema_tree(idx, schema, &defs, base, 0)
        );
    }

    // Response example JSON
    if let Some(resp_ex) = &ep.response_example {
        let pretty = serde_json::to_string_pretty(resp_ex).unwrap_or_default();
        let _ = write!(
            out,
            "<section class=\"ssg-section\"><h2 class=\"ssg-h2\">Response Example</h2><div class=\"ssg-code\"><div class=\"ssg-code-hdr\"><span>JSON</span></div><pre class=\"ssg-pre\">{}</pre></div></section>",
            highlight_json(&pretty)
        );
    }

    // See also
    if !ep.see_also.is_empty() {
        out.push_str("<section class=\"ssg-section\"><h2 class=\"ssg-h2\">See Also</h2><div class=\"ssg-row\">");
        for item in &ep.see_also {
            if let Some(href) = idx.resolve_ref_href(item, base) {
                let _ = write!(
                    out,
                    "<a href=\"{}\" class=\"ssg-badge\">{}</a>",
                    escape_html(&href),
                    escape_html(item)
                );
            } else {
                let _ = write!(
                    out,
                    "<span class=\"ssg-badge\">{}</span>",
                    escape_html(item)
                );
            }
        }
        out.push_str("</div></section>");
    }

    // Prev / Next pager
    if prev.is_some() || next.is_some() {
        out.push_str("<nav class=\"ssg-pager\" aria-label=\"Adjacent endpoints\">");
        if let Some(p) = prev {
            let _ = write!(
                out,
                "<a href=\"{base}/endpoint/{}/index.html\" class=\"ssg-pager-link\"><span class=\"ssg-pager-dir\">← Previous</span><span class=\"ssg-pager-title\">{}</span></a>",
                p.id,
                escape_html(&p.name)
            );
        } else {
            out.push_str("<div></div>");
        }
        if let Some(n) = next {
            let _ = write!(
                out,
                "<a href=\"{base}/endpoint/{}/index.html\" class=\"ssg-pager-link ssg-pager-next\"><span class=\"ssg-pager-dir\">Next →</span><span class=\"ssg-pager-title\">{}</span></a>",
                n.id,
                escape_html(&n.name)
            );
        }
        out.push_str("</nav>");
    }

    out.push_str("</div>");
    out
}

fn write_file(path: &Path, contents: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, contents.replace("\r\n", "\n"))
}

/// Emit all static HTML pages for the Astro-style MPA site into `out_dir`.
pub(crate) fn emit_static_pages(
    spec: &ProtocolSpec,
    out_dir: &Path,
    has_extra_js: bool,
) -> io::Result<()> {
    let idx = StaticIndex::build(spec);

    // 1. Overview (root)
    let overview_html = render_page(
        &idx,
        ".",
        "overview",
        "",
        &format!(
            "API & protocol reference generated from {}",
            idx.crate_label
        ),
        None,
        None,
        has_extra_js,
        &render_overview_page(&idx, "."),
    );
    write_file(&out_dir.join("index.html"), &overview_html)?;

    // 2. Top-level pages (depth 1 -> base "..")
    let top_pages: Vec<(&str, &str, &str, String)> = vec![
        (
            "quickstart",
            "Quickstart",
            "Step-by-step authentication and first request guide",
            render_quickstart_page(&idx, ".."),
        ),
        (
            "workflows",
            "Workflows",
            "Multi-step protocol call sequences",
            render_workflows_page(&idx, ".."),
        ),
        (
            "profiles",
            "Transport Profiles",
            "Hosts, User-Agent strings, cookies, and signing schemes",
            render_profiles_page(&idx, ".."),
        ),
        (
            "tokens",
            "Tokens & Auth DAG",
            "Token acquisition stages and provenance",
            render_tokens_page(&idx, ".."),
        ),
        (
            "variables",
            "Shared Variables",
            "Cross-endpoint variable producer/consumer graph",
            render_variables_index_page(&idx, ".."),
        ),
        (
            "constants",
            "Constants & Enums",
            "Protocol constants and enum definitions",
            render_constants_page(&idx, ".."),
        ),
        (
            "encodings",
            "Wire Encodings",
            "Rust-to-wire serialization rules",
            render_encodings_page(&idx, ".."),
        ),
        (
            "schemas",
            "Schemas",
            "Reusable JSON Schema definitions",
            render_schemas_page(&idx, ".."),
        ),
        (
            "algorithms",
            "Algorithms",
            "Verified cryptographic signing and decoding test vectors",
            render_algorithms_page(&idx, ".."),
        ),
        (
            "endpoints",
            "All Endpoints",
            "Complete HTTP endpoint reference",
            render_all_endpoints_page(&idx, "..", false),
        ),
    ];
    for (dir, title, desc, body) in top_pages {
        let html = render_page(
            &idx,
            "..",
            dir,
            title,
            desc,
            None,
            None,
            has_extra_js,
            &body,
        );
        write_file(&out_dir.join(dir).join("index.html"), &html)?;
    }

    if idx.show_typed {
        let body = render_all_endpoints_page(&idx, "..", true);
        let html = render_page(
            &idx,
            "..",
            "typed",
            "Typed in Rust",
            "Endpoints with strongly typed Rust request/response structs",
            None,
            None,
            has_extra_js,
            &body,
        );
        write_file(&out_dir.join("typed").join("index.html"), &html)?;
    }

    // 3. Per-variable detail pages (depth 2 -> base "../..")
    for v in &idx.shared_vars {
        let route = format!("variables/{}", v.id);
        let body = render_variable_detail_page(&idx, v, "../..");
        let html = render_page(
            &idx,
            "../..",
            &route,
            &format!("{} - Shared Variables", v.id),
            &format!("Producers and consumers for variable {}", v.id),
            None,
            None,
            has_extra_js,
            &body,
        );
        write_file(
            &out_dir.join("variables").join(&v.id).join("index.html"),
            &html,
        )?;
    }

    // 4. Category pages (depth 2 -> base "../..")
    for cat in &idx.categories {
        let route = format!("category/{}", cat.slug);
        let body = render_category_page(&idx, cat, "../..");
        let page_title = cat.full_label.replace('`', "");
        let html = render_page(
            &idx,
            "../..",
            &route,
            &page_title,
            &cat.description,
            Some(&cat.slug),
            None,
            has_extra_js,
            &body,
        );
        write_file(
            &out_dir.join("category").join(&cat.slug).join("index.html"),
            &html,
        )?;
    }

    // 5. Endpoint detail pages (depth 2 -> base "../..")
    for (i, ep) in idx.ordered_endpoints.iter().enumerate() {
        let prev = i.checked_sub(1).map(|p| idx.ordered_endpoints[p]);
        let next = idx.ordered_endpoints.get(i + 1).copied();
        let active_cat_slug = idx
            .cat_by_raw
            .get(&ep.category)
            .map(|&ci| idx.categories[ci].slug.as_str());
        let route = format!("endpoint/{}", ep.id);
        let body = render_endpoint_detail_page(&idx, ep, prev, next, "../..");
        let html = render_page(
            &idx,
            "../..",
            &route,
            &format!("{} ({} {})", ep.name, ep.method, ep.path),
            &ep.summary,
            active_cat_slug,
            Some(&ep.id),
            has_extra_js,
            &body,
        );
        write_file(
            &out_dir.join("endpoint").join(&ep.id).join("index.html"),
            &html,
        )?;
    }

    Ok(())
}
