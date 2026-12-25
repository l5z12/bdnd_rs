//! Static site emitter (`spec.json`, `openapi.json`, shared assets, and Astro-style MPA HTML)
//! and spec validator.

use crate::spec::{ProtocolSpec, ValueSource};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

const APP_CSS: &str = include_str!("assets/app.css");
const APP_JS: &str = include_str!("assets/app.js");

const MANAGED_SUBDIRS: &[&str] = &[
    "assets",
    "quickstart",
    "workflows",
    "profiles",
    "tokens",
    "variables",
    "constants",
    "encodings",
    "schemas",
    "algorithms",
    "endpoints",
    "typed",
    "category",
    "endpoint",
];

/// Validate cross-references and emit `spec.json`, `openapi.json`, shared assets, and all
/// static MPA HTML pages into `out_dir`.
pub fn write_site(spec: &ProtocolSpec, out_dir: impl AsRef<Path>) -> std::io::Result<()> {
    write_site_with_script(spec, out_dir, None)
}

/// Validate cross-references and emit `spec.json`, `openapi.json`, shared assets, and all
/// static MPA HTML pages into `out_dir` with an optional extra JS plugin.
pub fn write_site_with_script(
    spec: &ProtocolSpec,
    out_dir: impl AsRef<Path>,
    extra_script: Option<&str>,
) -> std::io::Result<()> {
    write_site_with_assets(spec, out_dir, extra_script, None)
}

/// Validate cross-references and emit `spec.json`, `openapi.json`, shared assets, and all
/// static MPA HTML pages into `out_dir` with optional extra JS plugin and brand logo bytes.
pub fn write_site_with_assets(
    spec: &ProtocolSpec,
    out_dir: impl AsRef<Path>,
    extra_script: Option<&str>,
    logo: Option<(&str, &[u8])>,
) -> std::io::Result<()> {
    let mut effective_spec = spec.clone();
    let logo_asset = if let Some((filename, bytes)) = logo {
        let safe_name = Path::new(filename)
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| !n.is_empty())
            .unwrap_or("logo.svg");
        effective_spec.logo = Some(format!("assets/{safe_name}"));
        Some((safe_name.to_owned(), bytes))
    } else {
        effective_spec.logo = None;
        None
    };

    validate_spec(&effective_spec);
    let out_dir = out_dir.as_ref();
    fs::create_dir_all(out_dir)?;

    for sub in MANAGED_SUBDIRS {
        let p = out_dir.join(sub);
        if p.exists() {
            fs::remove_dir_all(&p)?;
        }
    }

    let pretty = serde_json::to_string_pretty(&effective_spec)
        .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
    fs::write(out_dir.join("spec.json"), pretty.replace("\r\n", "\n"))?;

    let openapi_doc = crate::openapi::to_openapi(&effective_spec);
    let openapi_pretty = serde_json::to_string_pretty(&openapi_doc)
        .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
    fs::write(
        out_dir.join("openapi.json"),
        openapi_pretty.replace("\r\n", "\n"),
    )?;

    let assets_dir = out_dir.join("assets");
    fs::create_dir_all(&assets_dir)?;
    fs::write(assets_dir.join("app.css"), APP_CSS.replace("\r\n", "\n"))?;
    fs::write(assets_dir.join("app.js"), APP_JS.replace("\r\n", "\n"))?;
    if let Some(js) = extra_script {
        fs::write(assets_dir.join("extra.js"), js.replace("\r\n", "\n"))?;
    }
    if let Some((safe_name, bytes)) = logo_asset {
        let dest = assets_dir.join(&safe_name);
        let is_svg = Path::new(&safe_name)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("svg"));
        if is_svg && let Ok(text) = std::str::from_utf8(bytes) {
            fs::write(dest, text.replace("\r\n", "\n"))?;
        } else {
            fs::write(dest, bytes)?;
        }
    }

    crate::render::emit_static_pages(&effective_spec, out_dir, extra_script.is_some())?;
    Ok(())
}

/// Check uniqueness and referential integrity across the entire [`ProtocolSpec`], returning all
/// validation errors instead of panicking on the first mismatch.
pub fn check_spec(spec: &ProtocolSpec) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();

    let mut check_unique = |kind: &str, ids: Vec<&str>| {
        let mut seen = HashSet::new();
        for id in ids {
            if !seen.insert(id) {
                errors.push(format!("duplicate {kind} id `{id}`"));
            }
        }
    };

    check_unique(
        "profile",
        spec.profiles.iter().map(|x| x.id.as_str()).collect(),
    );
    check_unique("token", spec.tokens.iter().map(|x| x.id.as_str()).collect());
    check_unique(
        "constant",
        spec.constants.iter().map(|x| x.id.as_str()).collect(),
    );
    check_unique(
        "encoding",
        spec.encodings.iter().map(|x| x.id.as_str()).collect(),
    );
    check_unique(
        "schema",
        spec.schemas.iter().map(|x| x.id.as_str()).collect(),
    );
    check_unique(
        "algorithm",
        spec.algorithms.iter().map(|x| x.id.as_str()).collect(),
    );
    check_unique(
        "workflow",
        spec.workflows.iter().map(|x| x.id.as_str()).collect(),
    );
    check_unique(
        "endpoint",
        spec.endpoints.iter().map(|x| x.id.as_str()).collect(),
    );

    let profile_ids: HashSet<&str> = spec.profiles.iter().map(|p| p.id.as_str()).collect();
    let token_ids: HashSet<&str> = spec.tokens.iter().map(|t| t.id.as_str()).collect();
    let const_ids: HashSet<&str> = spec.constants.iter().map(|c| c.id.as_str()).collect();
    let enc_ids: HashSet<&str> = spec.encodings.iter().map(|e| e.id.as_str()).collect();
    let algo_ids: HashSet<&str> = spec.algorithms.iter().map(|a| a.id.as_str()).collect();
    let ep_ids: HashSet<&str> = spec.endpoints.iter().map(|e| e.id.as_str()).collect();

    for token in &spec.tokens {
        if let Some(ep) = &token.produced_by_endpoint
            && !ep_ids.contains(ep.as_str())
        {
            errors.push(format!(
                "token `{}` references unknown producer endpoint `{ep}`",
                token.id
            ));
        }
    }

    for workflow in &spec.workflows {
        for step in &workflow.steps {
            if let Some(ep) = &step.endpoint_id
                && !ep_ids.contains(ep.as_str())
            {
                errors.push(format!(
                    "workflow `{}` step {} references unknown endpoint `{ep}`",
                    workflow.id, step.order
                ));
            }
        }
    }

    for endpoint in &spec.endpoints {
        if !profile_ids.is_empty() && !profile_ids.contains(endpoint.profile.as_str()) {
            errors.push(format!(
                "endpoint `{}` references unknown profile `{}`",
                endpoint.id, endpoint.profile
            ));
        }
        for param in &endpoint.params {
            if !enc_ids.is_empty() && !enc_ids.contains(param.encoding.as_str()) {
                errors.push(format!(
                    "endpoint `{}.{}` references unknown encoding `{}`",
                    endpoint.id, param.name, param.encoding
                ));
            }
            match &param.source {
                ValueSource::ConstRef { const_id } if !const_ids.contains(const_id.as_str()) => {
                    errors.push(format!(
                        "endpoint `{}.{}` references unknown const `{const_id}`",
                        endpoint.id, param.name
                    ));
                }
                ValueSource::Token { token_id } if !token_ids.contains(token_id.as_str()) => {
                    errors.push(format!(
                        "endpoint `{}.{}` references unknown token `{token_id}`",
                        endpoint.id, param.name
                    ));
                }
                ValueSource::ProducedBy { endpoint_id, .. }
                    if !ep_ids.contains(endpoint_id.as_str()) =>
                {
                    errors.push(format!(
                        "endpoint `{}.{}` references unknown producer endpoint `{endpoint_id}`",
                        endpoint.id, param.name
                    ));
                }
                ValueSource::ComputedBy { algorithm_id }
                    if !algo_ids.contains(algorithm_id.as_str()) =>
                {
                    errors.push(format!(
                        "endpoint `{}.{}` references unknown algorithm `{algorithm_id}`",
                        endpoint.id, param.name
                    ));
                }
                _ => {}
            }
        }
    }

    for profile in &spec.profiles {
        for template in std::iter::once(&profile.cookies).chain(profile.auto_query_params.iter()) {
            let mut rest = template.as_str();
            while let Some(open) = rest.find('<') {
                let after = &rest[open + 1..];
                let Some(close) = after.find('>') else {
                    break;
                };
                let placeholder = &after[..close];
                if !token_ids.contains(placeholder) && !algo_ids.contains(placeholder) {
                    errors.push(format!(
                        "undefined placeholder <{placeholder}> in profile `{}` ({template})",
                        profile.id
                    ));
                }
                rest = &after[close + 1..];
            }
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// Panic with a formatted report if [`check_spec`] finds any broken cross-references.
pub fn validate_spec(spec: &ProtocolSpec) {
    if let Err(errors) = check_spec(spec) {
        panic!(
            "apidoc specification validation failed ({} error{}):\n  - {}",
            errors.len(),
            if errors.len() == 1 { "" } else { "s" },
            errors.join("\n  - ")
        );
    }
}
