//! Zero-dependency loader for optional `apidoc.toml` site configuration and `Cargo.toml` metadata.

use crate::spec::{ArtifactHash, CategoryMeta, SiteWarning};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Whether the generated portal shows typed-vs-cataloged implementation status UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TypedStatusMode {
    /// Automatically show status UI only when the spec has both typed and cataloged endpoints.
    #[default]
    Auto,
    /// Always show typed-vs-cataloged status badges, tabs, and filters.
    Always,
    /// Never show typed-vs-cataloged status UI.
    Never,
}

/// Optional declarative site configuration (`apidoc.toml`).
///
/// Everything about endpoints, enums, schemas, profiles, tokens, constants, algorithms, and
/// workflows is auto-discovered from the target Rust crate's source code; `apidoc.toml` only holds
/// optional site-level presentation metadata and external inputs (like a Markdown endpoint catalog
/// or interactive calculator script).
#[derive(Debug, Clone, Default)]
pub struct ApidocConfig {
    /// Path to the target Rust crate directory (containing `Cargo.toml` and `src/`).
    pub crate_path: PathBuf,
    /// Portal HTML `<title>` and top-level spec title.
    pub title: Option<String>,
    /// Short brand identifier shown in the sidebar header.
    pub brand: Option<String>,
    /// Output directory for generated `index.html`, `spec.json`, and `openapi.json`.
    pub out_dir: Option<PathBuf>,
    /// Optional path to a Markdown endpoint catalog table to merge alongside typed Rust endpoints.
    pub catalog: Option<PathBuf>,
    /// Optional path to a standalone JavaScript plugin appended to `index.html`.
    pub extra_script: Option<PathBuf>,
    /// Optional path to a brand logo image (SVG, PNG, ICO, WebP, or JPEG) emitted under `assets/`.
    pub logo: Option<PathBuf>,
    /// Optional source repository URL (e.g. GitHub) linked from the header bar.
    pub repository: Option<String>,
    /// Controls visibility of typed-vs-cataloged status badges, tabs, and sidebar links.
    pub show_typed_status: TypedStatusMode,
    /// Optional comma-separated list of protocol-generic parameter names hidden from the Shared Variables page.
    pub ignored_vars: Vec<String>,
    /// Optional reference binary/package SHA-256 artifact hashes.
    pub artifacts: Vec<ArtifactHash>,
    /// Optional site-wide warning or notice banners displayed at the top of generated pages.
    pub warnings: Vec<SiteWarning>,
    /// Optional sidebar category display labels and ordering (`core` vs `extra`).
    pub category_meta: Vec<CategoryMeta>,
    /// Optional mapping from module short name (e.g. `"auth"`, `"fs"`) to full category label
    /// (e.g. `"1. Authentication, Session & Anti-Abuse"`). When omitted, category labels are
    /// automatically derived from module `//!` doc comments and module names.
    pub module_categories: BTreeMap<String, String>,
    /// Optional cross-reference doc-link aliases (e.g. `"DevUid" -> "algo:devuid"`).
    pub ref_aliases: BTreeMap<String, String>,
    /// Optional shared variable canonicalization aliases (e.g. `"fs_id" -> "fsid"`).
    pub var_aliases: BTreeMap<String, String>,
    /// Optional fallback descriptions for fixed or protocol-specific parameters (`"name=value"` or `"name"`).
    pub param_docs: BTreeMap<String, String>,
}

impl ApidocConfig {
    /// Load `apidoc.toml`, resolving relative paths against the config file's parent directory.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
        let content = fs::read_to_string(path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        Self::parse(&content, base_dir)
    }

    /// Parse TOML text into an [`ApidocConfig`].
    pub fn parse(content: &str, base_dir: &Path) -> Result<Self, String> {
        let mut cfg = Self::default();
        #[derive(PartialEq, Eq)]
        enum Section {
            Root,
            ModuleCategories,
            RefAliases,
            VarAliases,
            ParamDocs,
            Artifact,
            CategoryMeta,
            Warning,
        }
        let mut section = Section::Root;
        let mut cur_artifact: Option<(String, String)> = None;
        let mut cur_cat_meta: Option<(String, String, String, String)> = None;
        let mut cur_warning: Option<(String, String, String, bool)> = None;

        let flush_artifact = |slot: &mut Option<(String, String)>, out: &mut Vec<ArtifactHash>| {
            if let Some((name, sha256)) = slot.take()
                && !name.is_empty()
            {
                out.push(ArtifactHash::new(name, sha256));
            }
        };
        let flush_cat_meta = |slot: &mut Option<(String, String, String, String)>,
                              out: &mut Vec<CategoryMeta>| {
            if let Some((match_key, short_label, group, description)) = slot.take()
                && !match_key.is_empty()
            {
                out.push(CategoryMeta {
                    match_key,
                    short_label,
                    group: if group.is_empty() {
                        "core".to_owned()
                    } else {
                        group
                    },
                    description,
                });
            }
        };
        let flush_warning = |slot: &mut Option<(String, String, String, bool)>,
                             out: &mut Vec<SiteWarning>| {
            if let Some((title, message, level, dismissible)) = slot.take()
                && !message.trim().is_empty()
            {
                out.push(SiteWarning {
                    title,
                    message,
                    level: if level.is_empty() {
                        "warning".to_owned()
                    } else {
                        level
                    },
                    dismissible,
                });
            }
        };

        for (line_no, raw_line) in content.lines().enumerate() {
            let line = strip_toml_comment(raw_line).trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with("[[") && line.ends_with("]]") {
                flush_artifact(&mut cur_artifact, &mut cfg.artifacts);
                flush_cat_meta(&mut cur_cat_meta, &mut cfg.category_meta);
                flush_warning(&mut cur_warning, &mut cfg.warnings);
                let name = line[2..line.len() - 2].trim();
                section = match name {
                    "artifacts" => {
                        cur_artifact = Some((String::new(), String::new()));
                        Section::Artifact
                    }
                    "category_meta" | "categories" => {
                        cur_cat_meta = Some((
                            String::new(),
                            String::new(),
                            "core".to_owned(),
                            String::new(),
                        ));
                        Section::CategoryMeta
                    }
                    "warnings" | "warning" => {
                        cur_warning =
                            Some((String::new(), String::new(), "warning".to_owned(), true));
                        Section::Warning
                    }
                    other => {
                        return Err(format!(
                            "line {}: unsupported array table `[[{other}]]`",
                            line_no + 1
                        ));
                    }
                };
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                flush_artifact(&mut cur_artifact, &mut cfg.artifacts);
                flush_cat_meta(&mut cur_cat_meta, &mut cfg.category_meta);
                flush_warning(&mut cur_warning, &mut cfg.warnings);
                let name = line[1..line.len() - 1].trim();
                section = match name {
                    "module_categories" => Section::ModuleCategories,
                    "ref_aliases" => Section::RefAliases,
                    "var_aliases" => Section::VarAliases,
                    "param_docs" => Section::ParamDocs,
                    other => {
                        return Err(format!(
                            "line {}: unsupported table `[{other}]`",
                            line_no + 1
                        ));
                    }
                };
                continue;
            }

            let Some((raw_key, raw_val)) = split_toml_kv(line) else {
                return Err(format!(
                    "line {}: expected `key = value`, got `{line}`",
                    line_no + 1
                ));
            };
            let key = unquote_toml_key(raw_key.trim());
            let raw_val_trimmed = raw_val.trim();
            let val = if (section == Section::Root && key == "show_typed_status")
                || (section == Section::Warning && key == "dismissible")
            {
                match raw_val_trimmed {
                    "true" => "true".to_owned(),
                    "false" => "false".to_owned(),
                    _ => parse_toml_string(raw_val_trimmed)
                        .map_err(|msg| format!("line {}: {msg}", line_no + 1))?,
                }
            } else {
                parse_toml_string(raw_val_trimmed)
                    .map_err(|msg| format!("line {}: {msg}", line_no + 1))?
            };

            match section {
                Section::Root => match key.as_str() {
                    "crate_path" | "crate" => cfg.crate_path = resolve_rel(base_dir, &val),
                    "title" => cfg.title = Some(val),
                    "brand" => cfg.brand = Some(val),
                    "out_dir" | "out" => cfg.out_dir = Some(resolve_rel(base_dir, &val)),
                    "catalog" => cfg.catalog = Some(resolve_rel(base_dir, &val)),
                    "extra_script" => cfg.extra_script = Some(resolve_rel(base_dir, &val)),
                    "logo" => cfg.logo = Some(resolve_rel(base_dir, &val)),
                    "repository" | "repo" => cfg.repository = Some(val),
                    "show_typed_status" => {
                        cfg.show_typed_status = parse_typed_status_mode(&val)
                            .map_err(|msg| format!("line {}: {msg}", line_no + 1))?;
                    }
                    "warning" => {
                        if !val.trim().is_empty() {
                            cfg.warnings.push(SiteWarning {
                                title: String::new(),
                                message: val,
                                level: "warning".to_owned(),
                                dismissible: true,
                            });
                        }
                    }
                    "ignored_vars" => {
                        cfg.ignored_vars = val
                            .split(',')
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(ToOwned::to_owned)
                            .collect();
                    }
                    _ => {}
                },
                Section::ModuleCategories => {
                    cfg.module_categories.insert(key, val);
                }
                Section::RefAliases => {
                    cfg.ref_aliases.insert(key, val);
                }
                Section::VarAliases => {
                    cfg.var_aliases.insert(key, val);
                }
                Section::ParamDocs => {
                    cfg.param_docs.insert(key, val);
                }
                Section::Artifact => {
                    if let Some((ref mut name, ref mut sha256)) = cur_artifact {
                        match key.as_str() {
                            "name" => *name = val,
                            "sha256" => *sha256 = val,
                            _ => {}
                        }
                    }
                }
                Section::CategoryMeta => {
                    if let Some((
                        ref mut match_key,
                        ref mut short_label,
                        ref mut group,
                        ref mut description,
                    )) = cur_cat_meta
                    {
                        match key.as_str() {
                            "match_key" | "key" => *match_key = val,
                            "short_label" | "label" => *short_label = val,
                            "group" => *group = val,
                            "description" | "desc" => *description = val,
                            _ => {}
                        }
                    }
                }
                Section::Warning => {
                    if let Some((
                        ref mut title,
                        ref mut message,
                        ref mut level,
                        ref mut dismissible,
                    )) = cur_warning
                    {
                        match key.as_str() {
                            "title" => *title = val,
                            "message" | "text" => *message = val,
                            "level" | "severity" => {
                                *level = normalize_warning_level(&val)
                                    .map_err(|msg| format!("line {}: {msg}", line_no + 1))?
                                    .to_owned();
                            }
                            "dismissible" => {
                                *dismissible = match val.trim().to_ascii_lowercase().as_str() {
                                    "true" | "yes" | "1" => true,
                                    "false" | "no" | "0" => false,
                                    other => {
                                        return Err(format!(
                                            "line {}: invalid `dismissible` value `{other}` (expected `true` or `false`)",
                                            line_no + 1
                                        ));
                                    }
                                };
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        flush_artifact(&mut cur_artifact, &mut cfg.artifacts);
        flush_cat_meta(&mut cur_cat_meta, &mut cfg.category_meta);
        flush_warning(&mut cur_warning, &mut cfg.warnings);

        if cfg.crate_path.as_os_str().is_empty() {
            cfg.crate_path = base_dir.to_path_buf();
        }
        Ok(cfg)
    }
}

/// Basic `[package]` metadata parsed from a crate's `Cargo.toml`.
#[derive(Debug, Clone, Default)]
pub struct CratePackageMeta {
    pub name: String,
    pub version: String,
    pub description: String,
    pub repository: String,
}

/// Read `[package]` `name`, `version`, `description`, and `repository` from `<crate_dir>/Cargo.toml`.
pub fn read_cargo_package_meta(crate_dir: &Path) -> CratePackageMeta {
    let manifest_path = crate_dir.join("Cargo.toml");
    let Ok(content) = fs::read_to_string(&manifest_path) else {
        return CratePackageMeta::default();
    };
    let mut meta = CratePackageMeta::default();
    let mut in_package = false;
    for raw_line in content.lines() {
        let line = strip_toml_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_package = line == "[package]";
            continue;
        }
        if !in_package {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            if let Ok(val) = parse_toml_string(v.trim()) {
                match key {
                    "name" => meta.name = val,
                    "version" => meta.version = val,
                    "description" => meta.description = val,
                    "repository" => meta.repository = val,
                    _ => {}
                }
            }
        }
    }
    meta
}

/// Parse a `show_typed_status` mode string (`auto`, `always`, `never`, `true`, `false`).
pub fn parse_typed_status_mode(raw: &str) -> Result<TypedStatusMode, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "auto" => Ok(TypedStatusMode::Auto),
        "always" | "true" | "yes" | "1" => Ok(TypedStatusMode::Always),
        "never" | "false" | "no" | "0" => Ok(TypedStatusMode::Never),
        other => Err(format!(
            "invalid `show_typed_status` value `{other}` (expected `auto`, `always`, or `never`)"
        )),
    }
}

/// Normalize a warning severity level string (`warning`, `important`, `danger`, `info`).
pub fn normalize_warning_level(raw: &str) -> Result<&'static str, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "warning" | "warn" => Ok("warning"),
        "important" => Ok("important"),
        "danger" | "caution" | "error" => Ok("danger"),
        "info" | "note" => Ok("info"),
        other => Err(format!(
            "invalid warning `level` value `{other}` (expected `warning`, `important`, `danger`, or `info`)"
        )),
    }
}

fn resolve_rel(base: &Path, raw: &str) -> PathBuf {
    let p = PathBuf::from(raw);
    if p.is_absolute() { p } else { base.join(p) }
}

fn split_toml_kv(line: &str) -> Option<(&str, &str)> {
    let mut in_double = false;
    let mut in_single = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_double {
            if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_double = false;
            }
        } else if in_single {
            if ch == '\'' {
                in_single = false;
            }
        } else if ch == '"' {
            in_double = true;
        } else if ch == '\'' {
            in_single = true;
        } else if ch == '=' {
            return Some((&line[..idx], &line[idx + 1..]));
        }
    }
    None
}

fn strip_toml_comment(line: &str) -> &str {
    let mut in_double = false;
    let mut in_single = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_double {
            if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_double = false;
            }
        } else if in_single {
            if ch == '\'' {
                in_single = false;
            }
        } else if ch == '"' {
            in_double = true;
        } else if ch == '\'' {
            in_single = true;
        } else if ch == '#' {
            return &line[..idx];
        }
    }
    line
}

fn unquote_toml_key(raw: &str) -> String {
    if raw.len() >= 2
        && ((raw.starts_with('"') && raw.ends_with('"'))
            || (raw.starts_with('\'') && raw.ends_with('\'')))
    {
        raw[1..raw.len() - 1].to_owned()
    } else {
        raw.to_owned()
    }
}

fn parse_toml_string(raw: &str) -> Result<String, String> {
    if raw.starts_with('\'') && raw.ends_with('\'') && raw.len() >= 2 {
        return Ok(raw[1..raw.len() - 1].to_owned());
    }
    if raw.starts_with('"') && raw.ends_with('"') && raw.len() >= 2 {
        let inner = &raw[1..raw.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(ch);
            }
        }
        return Ok(out);
    }
    Err(format!("expected quoted string value, got `{raw}`"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_apidoc_toml() {
        let sample = r#"
# Site configuration
crate_path = "crates/bdnd-core"
title = "bdnd_rs - Protocol Reference"
brand = "bdnd_rs"
catalog = "docs/ENDPOINTS_CATALOG.md"
logo = "assets/logo.svg"
repository = "https://github.com/example/repo"

[[artifacts]]
name = "app.exe"
sha256 = "deadbeef"

[[category_meta]]
match_key = "1"
short_label = "Auth & Session"
group = "core"
description = "Login and session bootstrap."

[var_aliases]
fs_id = "fsid"
"content-md5" = "md5"
"#;
        let cfg = ApidocConfig::parse(sample, Path::new(".")).expect("parse config");
        assert_eq!(cfg.crate_path, PathBuf::from("./crates/bdnd-core"));
        assert_eq!(cfg.title.as_deref(), Some("bdnd_rs - Protocol Reference"));
        assert_eq!(cfg.logo, Some(PathBuf::from("./assets/logo.svg")));
        assert_eq!(
            cfg.repository.as_deref(),
            Some("https://github.com/example/repo")
        );
        assert_eq!(cfg.artifacts.len(), 1);
        assert_eq!(cfg.artifacts[0].sha256, "deadbeef");
        assert_eq!(cfg.category_meta.len(), 1);
        assert_eq!(
            cfg.category_meta[0].description,
            "Login and session bootstrap."
        );
        assert_eq!(
            cfg.var_aliases.get("content-md5").map(String::as_str),
            Some("md5")
        );
    }

    #[test]
    fn test_parse_show_typed_status_and_ignored_vars() {
        let base = Path::new(".");
        let auto_cfg = ApidocConfig::parse("", base).expect("default");
        assert_eq!(auto_cfg.show_typed_status, TypedStatusMode::Auto);
        assert!(auto_cfg.ignored_vars.is_empty());

        let s = r#"
show_typed_status = "always"
ignored_vars = "foo, bar ,baz"
"#;
        let cfg = ApidocConfig::parse(s, base).expect("parse");
        assert_eq!(cfg.show_typed_status, TypedStatusMode::Always);
        assert_eq!(cfg.ignored_vars, vec!["foo", "bar", "baz"]);

        let bool_false = ApidocConfig::parse("show_typed_status = false", base).expect("false");
        assert_eq!(bool_false.show_typed_status, TypedStatusMode::Never);

        let bool_true = ApidocConfig::parse("show_typed_status = true", base).expect("true");
        assert_eq!(bool_true.show_typed_status, TypedStatusMode::Always);

        assert!(ApidocConfig::parse(r#"show_typed_status = "bogus""#, base).is_err());
    }

    #[test]
    fn test_parse_warnings() {
        let base = Path::new(".");
        let s = r#"
warning = "Root shorthand notice."

[[warnings]]
title = "Important"
level = "important"
dismissible = false
message = "Line one.\nLine two with [link](https://example.com)."
"#;
        let cfg = ApidocConfig::parse(s, base).expect("parse warnings");
        assert_eq!(cfg.warnings.len(), 2);
        assert_eq!(cfg.warnings[0].title, "");
        assert_eq!(cfg.warnings[0].message, "Root shorthand notice.");
        assert_eq!(cfg.warnings[0].level, "warning");
        assert!(cfg.warnings[0].dismissible);

        assert_eq!(cfg.warnings[1].title, "Important");
        assert_eq!(cfg.warnings[1].level, "important");
        assert!(!cfg.warnings[1].dismissible);
        assert_eq!(
            cfg.warnings[1].message,
            "Line one.\nLine two with [link](https://example.com)."
        );

        let bad_level = r#"
[[warnings]]
level = "critical"
message = "Nope"
"#;
        assert!(ApidocConfig::parse(bad_level, base).is_err());
    }
}
