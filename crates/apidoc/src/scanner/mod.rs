//! Zero-annotation Rust AST scanner generating a complete [`ProtocolSpec`] directly from
//! ordinary Rust source code, doc comments, `impl Endpoint` blocks, and `#[cfg(test)]` vectors.

pub mod algorithms;
pub mod ast_util;
pub mod constants;
pub mod encodings;
pub mod endpoints;
pub mod index;
pub mod profiles;
pub mod schema;
pub mod tokens;
pub mod workflows;

use crate::config::{ApidocConfig, TypedStatusMode};
use crate::spec::{
    AlgorithmSpec, CategoryMeta, ConstSpec, EncodingSpec, EndpointSpec, ParamLocation, ProfileSpec,
    ProtocolSpec, TokenSpec, ValueSource, WorkflowSpec,
};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

/// Scan a standalone Rust crate directory with default settings (no `apidoc.toml` required).
pub fn generate_from_crate(crate_dir: &Path) -> Result<ProtocolSpec, String> {
    let cfg = ApidocConfig {
        crate_path: crate_dir.to_path_buf(),
        ..ApidocConfig::default()
    };
    generate_from_config(&cfg)
}

/// Scan a Rust crate according to `cfg` (optional `apidoc.toml` presentation metadata & catalog).
pub fn generate_from_config(cfg: &ApidocConfig) -> Result<ProtocolSpec, String> {
    let index = index::CrateIndex::load(&cfg.crate_path)?;

    let consts = constants::extract_constants(&index);
    let mut encodings = encodings::extract_encodings(&index);
    let prof_data = profiles::extract_profiles(&index, &consts);
    let mut algorithms = algorithms::extract_algorithms(&index, &consts);
    let (mut endpoints, schemas) =
        endpoints::extract_endpoints(&index, &consts, &prof_data, &encodings, &algorithms, cfg);
    let mut tokens = tokens::extract_tokens(&index, &consts, &prof_data, &algorithms, &endpoints);
    let mut workflows = workflows::extract_workflows(&index);

    let mut profiles = prof_data.specs;
    let mut constants = consts.specs;

    propagate_stage_labels(&mut tokens);
    sort_spec_deterministically(
        &mut profiles,
        &mut tokens,
        &mut constants,
        &mut encodings,
        &mut algorithms,
        &mut workflows,
        &mut endpoints,
    );

    resolve_registered_type_encodings(&mut endpoints, &encodings);

    let endpoint_lookup = build_endpoint_lookup(&endpoints);
    let response_index = build_response_index(&endpoints);

    resolve_endpoint_producers(&mut endpoints, &endpoint_lookup, &response_index);
    resolve_tokens(&mut tokens, &constants, &endpoint_lookup, &response_index);
    populate_algorithm_constants(&mut algorithms, &constants);
    resolve_workflow_endpoints(&mut workflows, &endpoint_lookup);
    populate_token_consumers(&mut tokens, &profiles, &endpoints);

    let client_version = consts
        .const_strs
        .get("DEFAULT_APP_VER")
        .cloned()
        .unwrap_or_else(|| index.package.version.clone());
    let sdk_version = consts
        .const_strs
        .get("DEFAULT_SDK_VER")
        .cloned()
        .unwrap_or_default();
    let kernel_version = consts
        .const_strs
        .get("DEFAULT_KERNEL_VER")
        .cloned()
        .unwrap_or_default();

    let crate_name = index.package.name.clone();
    let title = cfg.title.clone().unwrap_or_else(|| {
        if crate_name.is_empty() {
            "API Protocol Reference".to_owned()
        } else {
            format!("{crate_name} - API Reference")
        }
    });
    let brand = cfg.brand.clone().unwrap_or_else(|| {
        if crate_name.is_empty() {
            title.clone()
        } else {
            crate_name.clone()
        }
    });

    let mut category_meta = cfg.category_meta.clone();
    populate_category_descriptions(&mut category_meta, &endpoints, &index);

    let repository = cfg
        .repository
        .clone()
        .or_else(|| {
            (!index.package.repository.is_empty()).then(|| index.package.repository.clone())
        })
        .map(|s| s.trim().to_owned())
        .filter(|s| s.starts_with("https://") || s.starts_with("http://"));

    let mut spec = ProtocolSpec {
        title,
        brand,
        logo: None,
        repository,
        crate_name,
        client_version,
        sdk_version,
        kernel_version,
        artifacts: cfg.artifacts.clone(),
        warnings: cfg.warnings.clone(),
        category_meta,
        ref_aliases: cfg.ref_aliases.clone(),
        var_aliases: cfg.var_aliases.clone(),
        show_typed_status: false,
        ignored_vars: cfg.ignored_vars.clone(),
        profiles,
        tokens,
        constants,
        encodings,
        schemas,
        algorithms,
        workflows,
        endpoints,
    };

    if let Some(ref catalog_path) = cfg.catalog
        && catalog_path.exists()
    {
        crate::catalog::merge_catalog_markdown(&mut spec, catalog_path);
    }

    let typed_count = spec
        .endpoints
        .iter()
        .filter(|e| e.status == "typed")
        .count();
    let cataloged_count = spec.endpoints.len().saturating_sub(typed_count);
    spec.show_typed_status = match cfg.show_typed_status {
        TypedStatusMode::Auto => typed_count > 0 && cataloged_count > 0,
        TypedStatusMode::Always => true,
        TypedStatusMode::Never => false,
    };

    Ok(spec)
}

fn populate_category_descriptions(
    category_meta: &mut Vec<CategoryMeta>,
    endpoints: &[EndpointSpec],
    index: &index::CrateIndex,
) {
    let mut mod_counts_by_cat: BTreeMap<String, HashMap<String, usize>> = BTreeMap::new();
    for ep in endpoints {
        if ep.module_path.is_empty() {
            continue;
        }
        *mod_counts_by_cat
            .entry(ep.category.clone())
            .or_default()
            .entry(ep.module_path.clone())
            .or_insert(0) += 1;
    }

    for (cat, mod_counts) in mod_counts_by_cat {
        let mut mods: Vec<(String, usize)> = mod_counts.into_iter().collect();
        mods.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let mut preambles: Vec<String> = Vec::new();
        for (mod_path, _) in mods {
            if let Some(m) = index.modules.get(&mod_path) {
                let p = extract_module_preamble(&m.doc_raw);
                if !p.is_empty() && !preambles.contains(&p) {
                    preambles.push(p);
                }
            }
        }
        if preambles.is_empty() {
            continue;
        }

        let has_multi_para = preambles.iter().any(|p| p.contains("\n\n"));
        let combined = if has_multi_para {
            preambles.join("\n\n")
        } else {
            preambles.join(" ")
        };

        let (num_prefix, clean_name) = split_category_label(&cat);
        if let Some(meta) = category_meta.iter_mut().find(|m| {
            (num_prefix.is_some() && num_prefix == Some(m.match_key.as_str()))
                || m.match_key == cat
                || m.match_key == clean_name
        }) {
            if meta.description.is_empty() {
                meta.description = combined;
            }
        } else {
            category_meta.push(CategoryMeta {
                match_key: cat,
                short_label: String::new(),
                group: String::new(),
                description: combined,
            });
        }
    }
}

fn split_category_label(category: &str) -> (Option<&str>, String) {
    if let Some((prefix, rest)) = category.split_once('.')
        && !prefix.is_empty()
        && prefix.bytes().all(|b| b.is_ascii_digit())
    {
        return (Some(prefix), rest.trim().replace('`', ""));
    }
    (None, category.replace('`', ""))
}

fn extract_module_preamble(doc_raw: &str) -> String {
    let mut paragraphs: Vec<String> = Vec::new();
    let mut cur: Vec<&str> = Vec::new();

    for raw_line in doc_raw.lines() {
        let line = raw_line.strip_prefix(' ').unwrap_or(raw_line);
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            break;
        }
        if trimmed.is_empty() {
            if !cur.is_empty() {
                paragraphs.push(cur.join(" "));
                cur.clear();
            }
        } else {
            cur.push(trimmed);
        }
    }
    if !cur.is_empty() {
        paragraphs.push(cur.join(" "));
    }
    paragraphs.join("\n\n")
}

fn propagate_stage_labels(tokens: &mut [TokenSpec]) {
    let mut stage_labels: HashMap<u8, String> = HashMap::new();
    for token in tokens.iter() {
        if !token.stage_label.is_empty() {
            stage_labels
                .entry(token.stage)
                .or_insert_with(|| token.stage_label.clone());
        }
    }
    for token in tokens {
        if token.stage_label.is_empty() {
            token.stage_label = stage_labels
                .get(&token.stage)
                .cloned()
                .unwrap_or_else(|| format!("Stage {}", token.stage));
        }
    }
}

fn sort_spec_deterministically(
    profiles: &mut [ProfileSpec],
    tokens: &mut [TokenSpec],
    constants: &mut [ConstSpec],
    encodings: &mut [EncodingSpec],
    algorithms: &mut [AlgorithmSpec],
    workflows: &mut [WorkflowSpec],
    endpoints: &mut [EndpointSpec],
) {
    profiles.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));
    tokens.sort_by(|a, b| a.stage.cmp(&b.stage).then_with(|| a.id.cmp(&b.id)));
    constants.sort_by(|a, b| {
        a.group
            .cmp(&b.group)
            .then_with(|| a.ty.cmp(&b.ty))
            .then_with(
                || match (a.value.parse::<i128>(), b.value.parse::<i128>()) {
                    (Ok(va), Ok(vb)) => va.cmp(&vb),
                    _ => a.name.cmp(&b.name),
                },
            )
            .then_with(|| a.name.cmp(&b.name))
    });
    encodings.sort_by(|a, b| a.id.cmp(&b.id));
    algorithms.sort_by(|a, b| a.id.cmp(&b.id));
    workflows.sort_by(|a, b| a.id.cmp(&b.id));
    endpoints.sort_by(|a, b| a.category.cmp(&b.category).then_with(|| a.id.cmp(&b.id)));
}

fn resolve_registered_type_encodings(endpoints: &mut [EndpointSpec], encodings: &[EncodingSpec]) {
    let type_to_encoding: HashMap<&str, &str> = encodings
        .iter()
        .filter(|enc| !enc.rust_type.contains(' '))
        .map(|enc| (enc.rust_type.as_str(), enc.id.as_str()))
        .collect();

    for endpoint in endpoints {
        for param in &mut endpoint.params {
            if param.encoding != "plain" {
                continue;
            }
            let inner = param
                .ty
                .strip_prefix("Option<")
                .and_then(|rest| rest.strip_suffix('>'))
                .map_or(param.ty.as_str(), str::trim);
            let short = inner.rsplit("::").next().unwrap_or(inner);
            if let Some(&enc_id) = type_to_encoding.get(short) {
                enc_id.clone_into(&mut param.encoding);
            }
        }
    }
}

struct EndpointResponseRef {
    id: String,
    name: String,
    module_path: String,
    response_fields: Vec<String>,
}

fn build_endpoint_lookup(endpoints: &[EndpointSpec]) -> HashMap<String, (String, String)> {
    endpoints
        .iter()
        .flat_map(|endpoint| {
            let fixed_qs: String = endpoint
                .params
                .iter()
                .filter(|param| param.location == ParamLocation::FixedQuery)
                .map(|param| format!("{}={}", param.name, param.example))
                .collect::<Vec<_>>()
                .join("&");
            let signature = if fixed_qs.is_empty() {
                format!("{} {}", endpoint.method, endpoint.path)
            } else {
                format!("{} {}?{}", endpoint.method, endpoint.path, fixed_qs)
            };
            [
                (
                    endpoint.id.clone(),
                    (endpoint.id.clone(), signature.clone()),
                ),
                (endpoint.name.clone(), (endpoint.id.clone(), signature)),
            ]
        })
        .collect()
}

fn build_response_index(endpoints: &[EndpointSpec]) -> Vec<EndpointResponseRef> {
    endpoints
        .iter()
        .map(|endpoint| EndpointResponseRef {
            id: endpoint.id.clone(),
            name: endpoint.name.clone(),
            module_path: endpoint.module_path.clone(),
            response_fields: endpoint.response_fields.clone(),
        })
        .collect()
}

fn resolve_endpoint_producers(
    endpoints: &mut [EndpointSpec],
    endpoint_lookup: &HashMap<String, (String, String)>,
    response_index: &[EndpointResponseRef],
) {
    for endpoint in endpoints.iter_mut() {
        for param in &mut endpoint.params {
            if let ValueSource::ProducedBy { endpoint_id, .. } = &mut param.source
                && let Some((resolved_id, _)) = endpoint_lookup.get(endpoint_id.as_str())
            {
                resolved_id.clone_into(endpoint_id);
            }
        }
    }

    for endpoint in endpoints {
        let ep_mod = endpoint.module_path.clone();
        let ep_id_self = endpoint.id.clone();
        for param in &mut endpoint.params {
            if !matches!(param.source, ValueSource::UserInput) {
                continue;
            }
            let base_ty = param
                .ty
                .strip_prefix("Option<")
                .and_then(|s| s.strip_suffix('>'))
                .unwrap_or(&param.ty);
            if base_ty == "bool" {
                continue;
            }
            if let Some(inferred) = infer_producer_from_doc(&param.description, response_index) {
                param.source = inferred;
                continue;
            }
            if let Some(inferred) = infer_producer_from_response_fields(
                &param.name,
                &ep_id_self,
                &ep_mod,
                response_index,
            ) {
                param.source = inferred;
            }
        }
    }
}

fn resolve_tokens(
    tokens: &mut [TokenSpec],
    constants: &[ConstSpec],
    endpoint_lookup: &HashMap<String, (String, String)>,
    response_index: &[EndpointResponseRef],
) {
    for token in tokens {
        if let Some(ep_ref) = token.produced_by_endpoint.as_deref()
            && let Some((resolved_id, _)) = endpoint_lookup.get(ep_ref)
        {
            token.produced_by_endpoint = Some(resolved_id.clone());
        }

        if let Some((ep_ref, field)) = token.produced_by.split_once('#')
            && let Some((resolved_id, signature)) = endpoint_lookup.get(ep_ref.trim())
        {
            token.produced_by_endpoint = Some(resolved_id.clone());
            let field = field.trim();
            token.produced_by = if field.is_empty() {
                signature.clone()
            } else {
                format!("{signature} -> $.{field}")
            };
        } else if token.produced_by.is_empty()
            && let Some(ValueSource::ProducedBy { endpoint_id, field }) =
                infer_producer_from_doc(&token.description, response_index)
            && let Some((resolved_id, signature)) = endpoint_lookup.get(&endpoint_id)
        {
            token.produced_by_endpoint = Some(resolved_id.clone());
            token.produced_by = if field.is_empty() {
                signature.clone()
            } else {
                format!("{signature} -> $.{field}")
            };
        }

        if token.example.is_empty() {
            let enum_variants: Vec<String> = constants
                .iter()
                .filter(|c| c.ty == token.ty)
                .map(|c| {
                    let short = c.name.rsplit("::").next().unwrap_or(&c.name);
                    if short == c.value {
                        c.value.clone()
                    } else {
                        format!("{} ({})", c.value, short)
                    }
                })
                .collect();
            if !enum_variants.is_empty() {
                token.example = enum_variants.join(", ");
            }
        }
    }
}

fn populate_algorithm_constants(algorithms: &mut [AlgorithmSpec], constants: &[ConstSpec]) {
    for algo in algorithms {
        for constant in constants {
            if !constant.name.contains("::")
                && (algo.formula.contains(&constant.name) || algo.summary.contains(&constant.name))
            {
                algo.constants
                    .entry(constant.name.clone())
                    .or_insert_with(|| constant.value.clone());
            }
        }
    }
}

fn resolve_workflow_endpoints(
    workflows: &mut [WorkflowSpec],
    endpoint_lookup: &HashMap<String, (String, String)>,
) {
    for workflow in workflows {
        for step in &mut workflow.steps {
            if let Some(ep_ref) = step.endpoint_id.as_deref()
                && let Some((resolved_id, _)) = endpoint_lookup.get(ep_ref)
            {
                step.endpoint_id = Some(resolved_id.clone());
            }
        }
    }
}

fn populate_token_consumers(
    tokens: &mut [TokenSpec],
    profiles: &[ProfileSpec],
    endpoints: &[EndpointSpec],
) {
    for token in tokens {
        let placeholder = format!("<{}>", token.id);
        for profile in profiles {
            let used = profile.cookies.contains(&placeholder)
                || profile
                    .auto_query_params
                    .iter()
                    .any(|param| param.contains(&placeholder));
            if used && !token.consumed_by.contains(&profile.id) {
                token.consumed_by.push(profile.id.clone());
            }
        }
        for endpoint in endpoints {
            let used = endpoint.required_tokens.iter().any(|t| t == &token.id)
                || endpoint.params.iter().any(|param| {
                    matches!(
                        &param.source,
                        ValueSource::Token { token_id } if token_id == &token.id
                    )
                });
            if used && !token.consumed_by.contains(&endpoint.id) {
                token.consumed_by.push(endpoint.id.clone());
            }
        }
    }
}

fn infer_producer_from_doc(
    doc: &str,
    response_index: &[EndpointResponseRef],
) -> Option<ValueSource> {
    let mut rest = doc;
    while let Some(open) = rest.find("[`") {
        let after = &rest[open + 2..];
        let close = after.find("`]")?;
        let target = after[..close].rsplit("::").next().unwrap_or("").trim();
        if let Some(ep) = response_index.iter().find(|entry| entry.name == target) {
            let field = ep
                .response_fields
                .iter()
                .filter(|f| !is_envelope_field(f))
                .find(|f| {
                    let clean = f.trim_end_matches("[]");
                    doc.contains(&format!("`{clean}`"))
                        || doc
                            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                            .any(|word| word.eq_ignore_ascii_case(clean))
                })
                .or_else(|| ep.response_fields.iter().find(|f| !is_envelope_field(f)))
                .cloned()
                .unwrap_or_default();
            return Some(ValueSource::ProducedBy {
                endpoint_id: ep.id.clone(),
                field,
            });
        }
        rest = &after[close + 2..];
    }
    None
}

fn is_envelope_field(field: &str) -> bool {
    matches!(field, "errno" | "error_code" | "request_id")
}

fn normalize_field_stems(name: &str) -> Vec<String> {
    let mut stems = vec![name.to_owned()];
    for suffix in ["_list", "list", "_ids", "s"] {
        if let Some(stem) = name.strip_suffix(suffix)
            && stem.len() >= 4
        {
            if suffix == "_ids" {
                stems.push(format!("{stem}_id"));
            } else {
                stems.push(stem.to_owned());
            }
        }
    }
    stems
}

fn infer_producer_from_response_fields(
    param_name: &str,
    self_ep_id: &str,
    self_mod: &str,
    response_index: &[EndpointResponseRef],
) -> Option<ValueSource> {
    const GENERIC_NAMES: &[&str] = &[
        "path",
        "dir",
        "size",
        "page",
        "num",
        "start",
        "limit",
        "order",
        "desc",
        "status",
        "type",
        "method",
        "action",
        "key",
        "query",
        "pwd",
        "period",
        "public",
        "async",
        "rtype",
        "isdir",
        "category",
        "uk",
        "bduss",
        "md5",
        "sign",
        "timestamp",
        "time",
        "version",
        "extra",
        "guid",
    ];
    if GENERIC_NAMES.contains(&param_name) || param_name.len() < 4 {
        return None;
    }
    let stems = normalize_field_stems(param_name);

    let find_matches = |same_module_only: bool| -> Vec<(String, String)> {
        let mut matches = Vec::new();
        for ep in response_index {
            if same_module_only && ep.module_path != self_mod {
                continue;
            }
            for field in &ep.response_fields {
                let clean = field.trim_end_matches("[]");
                if stems.iter().any(|stem| stem == clean) {
                    matches.push((ep.id.clone(), field.clone()));
                    break;
                }
            }
        }
        matches
    };

    let same_mod = find_matches(true);
    let non_self: Vec<_> = same_mod.iter().filter(|(id, _)| id != self_ep_id).collect();
    if non_self.len() == 1 {
        let (ep_id, field) = non_self[0];
        return Some(ValueSource::ProducedBy {
            endpoint_id: ep_id.clone(),
            field: field.clone(),
        });
    }
    if same_mod.len() == 1 {
        let (ep_id, field) = &same_mod[0];
        return Some(ValueSource::ProducedBy {
            endpoint_id: ep_id.clone(),
            field: field.clone(),
        });
    }

    let global = find_matches(false);
    if global.len() == 1 && global[0].0 != self_ep_id {
        return Some(ValueSource::ProducedBy {
            endpoint_id: global[0].0.clone(),
            field: global[0].1.clone(),
        });
    }
    None
}
