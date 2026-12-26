//! Integration tests verifying Astro-style multi-page static HTML generation,
//! zero-JS readability, syntax highlighting, pure-CSS tabs, link/anchor integrity,
//! and byte-for-byte determinism.

use apidoc::{ApidocConfig, generate_from_config, write_site_with_assets};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

fn collect_html_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_html_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("html") {
            out.push(path);
        }
    }
}

fn normalize_path(base_file: &Path, rel: &str) -> PathBuf {
    let mut stack = Vec::new();
    let parent = base_file.parent().unwrap_or_else(|| Path::new("."));
    for comp in parent.join(rel).components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                stack.pop();
            }
            other => stack.push(other.as_os_str().to_owned()),
        }
    }
    let mut result = PathBuf::new();
    for s in stack {
        result.push(s);
    }
    result
}

fn has_nested_anchor(html: &str) -> bool {
    let mut depth = 0usize;
    let bytes = html.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let rest = &html[i + 1..];
            if rest.starts_with("a ") || rest.starts_with("a>") {
                if depth > 0 {
                    return true;
                }
                depth += 1;
            } else if rest.starts_with("/a>") {
                depth = depth.saturating_sub(1);
            }
        }
        i += 1;
    }
    false
}

fn extract_attr_values<'a>(html: &'a str, attr: &str) -> Vec<&'a str> {
    let needle = format!("{attr}=\"");
    let mut values = Vec::new();
    let mut rest = html;
    while let Some(idx) = rest.find(&needle) {
        let after = &rest[idx + needle.len()..];
        if let Some(end) = after.find('"') {
            values.push(&after[..end]);
            rest = &after[end + 1..];
        } else {
            break;
        }
    }
    values
}

#[test]
fn test_static_site_nojs_integrity_and_determinism() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cfg = ApidocConfig::load(repo_root.join("apidoc.toml")).expect("load apidoc.toml");
    let spec = generate_from_config(&cfg).expect("generate spec");
    let calc_js =
        fs::read_to_string(repo_root.join("assets/calculator.js")).expect("calculator.js");
    let logo_path = cfg.logo.as_ref().expect("logo configured in apidoc.toml");
    let logo_bytes = fs::read(logo_path).expect("logo.svg");
    assert!(
        !spec.warnings.is_empty(),
        "expected site warnings from apidoc.toml"
    );
    assert_eq!(
        spec.repository.as_deref(),
        Some("https://github.com/l5z12/bdnd_rs")
    );

    let out_dir = std::env::temp_dir().join(format!("apidoc-nojs-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&out_dir);
    write_site_with_assets(
        &spec,
        &out_dir,
        Some(&calc_js),
        Some(("logo.svg", &logo_bytes)),
    )
    .expect("write static site");

    // 1. Core pages and shared assets must exist.
    for rel in [
        "index.html",
        "spec.json",
        "openapi.json",
        "assets/app.css",
        "assets/app.js",
        "assets/extra.js",
        "assets/logo.svg",
        "quickstart/index.html",
        "workflows/index.html",
        "profiles/index.html",
        "tokens/index.html",
        "variables/index.html",
        "constants/index.html",
        "encodings/index.html",
        "schemas/index.html",
        "algorithms/index.html",
        "endpoints/index.html",
    ] {
        assert!(out_dir.join(rel).is_file(), "missing expected file: {rel}");
    }

    // 2. Collect all generated HTML files and verify zero-JS structure & LF endings.
    let mut html_files = Vec::new();
    collect_html_files(&out_dir, &mut html_files);
    html_files.sort();
    assert!(
        html_files.len() >= 10 + 17 + 710,
        "expected >= 737 HTML files, got {}",
        html_files.len()
    );

    let css = fs::read_to_string(out_dir.join("assets/app.css")).expect("read app.css");
    assert!(
        css.contains(":where(.ssg-shell a)"),
        "app.css must use zero-specificity :where(.ssg-shell a) so button colors are not overridden"
    );

    let mut page_contents: BTreeMap<PathBuf, String> = BTreeMap::new();
    let mut page_ids: BTreeMap<PathBuf, BTreeSet<String>> = BTreeMap::new();
    for file in &html_files {
        let content = fs::read_to_string(file).expect("read html");
        assert!(
            !content.contains("\r\n"),
            "CRLF found in {}",
            file.display()
        );
        assert!(
            content.contains("<main class=\"ssg-main\">"),
            "missing <main> in {}",
            file.display()
        );
        assert!(
            content.contains("<aside class=\"ssg-sidebar\">"),
            "missing <aside> in {}",
            file.display()
        );
        assert!(
            content.contains("id=\"ssg-nav-toggle\""),
            "missing mobile nav toggle in {}",
            file.display()
        );
        assert_eq!(
            content.matches("<nav class=\"ssg-nav\"").count(),
            1,
            "expected exactly one <nav class=\"ssg-nav\"> in {}",
            file.display()
        );
        assert!(
            content.contains("/assets/app.css\""),
            "missing stylesheet link in {}",
            file.display()
        );
        assert!(
            content.contains("<link rel=\"icon\" type=\"image/svg+xml\""),
            "missing SVG favicon link in {}",
            file.display()
        );
        assert!(
            content.contains("class=\"ssg-brand-logo\""),
            "missing brand logo img in {}",
            file.display()
        );
        assert!(
            content.contains("class=\"ssg-warnings\"")
                && content.contains("ssg-warn-important")
                && content.contains("ssg-warn-dismiss-0"),
            "missing site warning banner in {}",
            file.display()
        );
        assert!(
            content.contains("href=\"https://github.com/l5z12/bdnd_rs\"")
                && content.contains("class=\"ssg-icon-btn\""),
            "missing repository header button in {}",
            file.display()
        );
        let root_start = content.find("<div id=\"root\"").expect("root div");
        assert!(
            content[root_start..].contains("<header class=\"ssg-header\">"),
            "empty root fallback in {}",
            file.display()
        );

        assert!(
            !has_nested_anchor(&content),
            "nested <a> tag found in {}",
            file.display()
        );

        let ids: BTreeSet<String> = extract_attr_values(&content, "id")
            .into_iter()
            .map(ToOwned::to_owned)
            .collect();
        page_ids.insert(file.clone(), ids);
        page_contents.insert(file.clone(), content);
    }

    // 3. Check pure-CSS tabs, syntax highlighting, and <details> on representative pages.
    let qr_page = &page_contents[&out_dir.join("endpoint/auth.get_qr_code/index.html")];
    assert!(
        qr_page.contains("type=\"radio\""),
        "missing pure-CSS radio tabs"
    );
    assert!(qr_page.contains("syn-kw"), "missing syntax highlight spans");
    assert!(qr_page.contains("ssg-pager"), "missing prev/next pager");

    let qs_page = &page_contents[&out_dir.join("quickstart/index.html")];
    assert!(qs_page.contains("<details class=\"ssg-details\">"));
    assert!(qs_page.contains("type=\"radio\""));

    let algo_page = &page_contents[&out_dir.join("algorithms/index.html")];
    assert!(algo_page.contains("<noscript>"));
    assert!(algo_page.contains("syn-key"));
    assert!(
        algo_page.contains("<code class=\"ssg-inline-code\">rand</code>"),
        "expected inline code rendering inside algorithm heading"
    );
    for rel in [
        "algorithms/index.html",
        "endpoints/index.html",
        "category/13-enterprise-netdisk-mid-enterprise-v2-entmain-acp/index.html",
        "category/14-ostp-multi-user-shared-spaces-mid-mucw/index.html",
    ] {
        let html = fs::read_to_string(out_dir.join(rel)).unwrap_or_default();
        let mut rest = html.as_str();
        while let Some(start) = rest.find("<h2 class=\"ssg-h2\">") {
            let after = &rest[start + "<h2 class=\"ssg-h2\">".len()..];
            if let Some(end) = after.find("</h2>") {
                assert!(
                    !after[..end].contains('`'),
                    "raw backtick found in <h2> heading on {rel}: {}",
                    &after[..end]
                );
                rest = &after[end + 5..];
            } else {
                break;
            }
        }
    }

    // 4. Full internal link, anchor, and src asset validation across EVERY generated HTML file.
    let mut broken_links = Vec::new();
    for (file, content) in &page_contents {
        for href in extract_attr_values(content, "href") {
            if href.starts_with("http://")
                || href.starts_with("https://")
                || href.starts_with("mailto:")
            {
                continue;
            }
            let (path_part, anchor_part) = match href.split_once('#') {
                Some((p, a)) => (p, Some(a)),
                None => (href, None),
            };
            let target_file = if path_part.is_empty() {
                file.clone()
            } else {
                normalize_path(file, path_part)
            };
            if !target_file.is_file() {
                broken_links.push(format!(
                    "{} -> {} (missing file)",
                    file.strip_prefix(&out_dir).unwrap().display(),
                    href
                ));
                continue;
            }
            if let Some(anchor) = anchor_part
                && !anchor.is_empty()
                && let Some(ids) = page_ids.get(&target_file)
                && !ids.contains(anchor)
            {
                broken_links.push(format!(
                    "{} -> {} (missing id=\"{anchor}\")",
                    file.strip_prefix(&out_dir).unwrap().display(),
                    href
                ));
            }
        }
        for src in extract_attr_values(content, "src") {
            if src.starts_with("http://") || src.starts_with("https://") || src.starts_with("data:")
            {
                continue;
            }
            let target_file = normalize_path(file, src);
            if !target_file.is_file() {
                broken_links.push(format!(
                    "{} -> src={} (missing asset)",
                    file.strip_prefix(&out_dir).unwrap().display(),
                    src
                ));
            }
        }
    }
    assert!(
        broken_links.is_empty(),
        "found {} broken internal links/anchors:\n{}",
        broken_links.len(),
        broken_links
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );

    // 5. Determinism check: re-emit and verify byte-for-byte identity on key pages.
    let sample_rels = [
        "index.html",
        "quickstart/index.html",
        "algorithms/index.html",
        "endpoint/auth.get_qr_code/index.html",
    ];
    let first_pass: Vec<Vec<u8>> = sample_rels
        .iter()
        .map(|r| fs::read(out_dir.join(r)).unwrap())
        .collect();
    write_site_with_assets(
        &spec,
        &out_dir,
        Some(&calc_js),
        Some(("logo.svg", &logo_bytes)),
    )
    .expect("second emit");
    for (rel, expected) in sample_rels.iter().zip(first_pass) {
        let actual = fs::read(out_dir.join(rel)).unwrap();
        assert_eq!(actual, expected, "non-deterministic output on {rel}");
    }

    let _ = fs::remove_dir_all(&out_dir);
}
