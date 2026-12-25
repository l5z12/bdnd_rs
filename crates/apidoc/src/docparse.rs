//! Parser for standard Rustdoc Markdown sections and ASP.NET / C# XML doc tags inside `///`
//! comments.
//!
//! Supports both idiomatic Rustdoc Markdown:
//! - First paragraph becomes `summary`; subsequent prose (or `# Remarks`) becomes `remarks`
//! - `# Responses` / `# Errors` bullet list (`- \`code\`: description`) becomes `responses`
//! - `# Parameters` bullet list (`- \`name\`: description`) becomes `params`
//! - `# Returns` becomes `returns`
//! - `# Example` / `# Examples` fenced code block becomes `example`
//! - `# Formula` fenced code block becomes `formula`
//! - `# See also` links (``[`Target`]``) become `see_also`
//!
//! And ASP.NET / C# XML doc tags (`<summary>`, `<remarks>`, `<example>`, `<returns>`,
//! `<response code="...">`, `<param name="...">`, `<see cref="..."/>`, `<c>`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Documented status / error code entry (from `# Responses` or `<response code="...">`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResponseCodeDoc {
    pub code: String,
    pub description: String,
}

/// Structured fields extracted from a Rust `///` doc comment block.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedDoc {
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remarks: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub returns: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub responses: Vec<ResponseCodeDoc>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub see_also: Vec<String>,
}

/// Parse a raw multi-line Rust doc comment string (joined `#[doc = "..."]` lines).
pub fn parse_doc_comment(raw: &str) -> ParsedDoc {
    let text = raw
        .lines()
        .map(|line| line.strip_prefix(' ').unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .replace("<c>", "`")
        .replace("</c>", "`");

    let mut parsed = ParsedDoc::default();
    let remainder = extract_xml_tags(&text, &mut parsed);
    parse_markdown_sections(&remainder, &mut parsed);
    unescape_parsed_doc(&mut parsed);
    parsed
}

fn extract_xml_tags(source: &str, out: &mut ParsedDoc) -> String {
    // Convert `<see cref="Target"/>` into inline `[`Target`]` and record in `see_also`.
    let mut remainder = extract_see_tags(source, &mut out.see_also);

    if let Some((val, rest)) = take_tag(&remainder, "summary") {
        out.summary = val;
        remainder = rest;
    }
    if let Some((val, rest)) = take_tag(&remainder, "remarks") {
        out.remarks = Some(val);
        remainder = rest;
    }
    if let Some((val, rest)) = take_tag(&remainder, "example") {
        out.example = Some(val);
        remainder = rest;
    }
    if let Some((val, rest)) = take_tag(&remainder, "returns") {
        out.returns = Some(val);
        remainder = rest;
    }
    while let Some((code, val, rest)) = take_attr_tag(&remainder, "response", "code") {
        out.responses.push(ResponseCodeDoc {
            code,
            description: val,
        });
        remainder = rest;
    }
    while let Some((name, val, rest)) = take_attr_tag(&remainder, "param", "name") {
        out.params.insert(name, val);
        remainder = rest;
    }

    remainder
}

fn extract_see_tags(source: &str, see_also: &mut Vec<String>) -> String {
    let mut scan = source;
    let mut normalized = String::with_capacity(source.len());
    while let Some(pos) = scan.find("<see ") {
        normalized.push_str(&scan[..pos]);
        let after = &scan[pos..];
        if let Some(end_self) = after.find("/>") {
            let tag = &after[..end_self + 2];
            if let Some(cref) = extract_attr(tag, "cref") {
                push_unique(see_also, cref.clone());
                normalized.push_str(&format!("[`{cref}`]"));
            }
            scan = &after[end_self + 2..];
            continue;
        }
        normalized.push_str("<see ");
        scan = &after[5..];
    }
    normalized.push_str(scan);
    normalized
}

fn parse_markdown_sections(source: &str, out: &mut ParsedDoc) {
    let mut preamble_lines: Vec<&str> = Vec::new();
    let mut sections: Vec<(String, Vec<&str>)> = Vec::new();
    let mut in_code_fence = false;

    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_code_fence = !in_code_fence;
        }
        if !in_code_fence && let Some(heading) = parse_heading(trimmed) {
            sections.push((heading.to_owned(), Vec::new()));
            continue;
        }
        if let Some((_, body)) = sections.last_mut() {
            body.push(line);
        } else {
            preamble_lines.push(line);
        }
    }

    // Handle prose before the first `# Heading`.
    let preamble = preamble_lines.join("\n");
    let preamble = preamble.trim();
    if out.summary.is_empty() && !preamble.is_empty() {
        let mut parts = preamble.splitn(2, "\n\n");
        let first = parts.next().unwrap_or("").trim();
        out.summary = first.replace('\n', " ");
        if let Some(second) = parts.next() {
            let rest = filter_lone_refs(second.trim());
            if !rest.is_empty() {
                append_paragraph(&mut out.remarks, &rest);
            }
        }
    } else if !preamble.is_empty() {
        let cleaned = filter_lone_refs(preamble);
        if !cleaned.is_empty() && out.remarks.is_none() {
            out.remarks = Some(cleaned);
        }
    }

    // Handle standard Rustdoc `# Heading` sections.
    for (heading, lines) in sections {
        let body = lines.join("\n");
        let body = body.trim();
        if body.is_empty() {
            continue;
        }
        match heading.to_ascii_lowercase().as_str() {
            "remarks" | "notes" => append_paragraph(&mut out.remarks, body),
            "returns" => {
                if out.returns.is_none() {
                    out.returns = Some(body.to_owned());
                }
            }
            "example" | "examples" => {
                if out.example.is_none() {
                    out.example = Some(strip_code_fence(body));
                }
            }
            "formula" => {
                if out.formula.is_none() {
                    out.formula = Some(strip_code_fence(body));
                }
            }
            "responses" | "response codes" | "errors" => {
                for (code, desc) in parse_keyed_bullets(body) {
                    out.responses.push(ResponseCodeDoc {
                        code,
                        description: desc,
                    });
                }
            }
            "parameters" | "params" => {
                for (name, desc) in parse_keyed_bullets(body) {
                    out.params.entry(name).or_insert(desc);
                }
            }
            "see also" => {
                for target in extract_intra_doc_links(body) {
                    push_unique(&mut out.see_also, target);
                }
            }
            _ => {
                // Preserve unrecognized headings inside remarks.
                append_paragraph(&mut out.remarks, &format!("**{}**\n\n{body}", heading));
            }
        }
    }
}

fn parse_heading(trimmed: &str) -> Option<&str> {
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    if (1..=3).contains(&hashes) {
        let rest = &trimmed[hashes..];
        if let Some(title) = rest.strip_prefix(' ') {
            let title = title.trim();
            if !title.is_empty() {
                return Some(title);
            }
        }
    }
    None
}

fn strip_code_fence(body: &str) -> String {
    let lines: Vec<&str> = body.lines().collect();
    if let Some(first_idx) = lines.iter().position(|l| l.trim_start().starts_with("```"))
        && let Some(rel_end) = lines[first_idx + 1..]
            .iter()
            .position(|l| l.trim_start().starts_with("```"))
    {
        let end_idx = first_idx + 1 + rel_end;
        return lines[first_idx + 1..end_idx].join("\n").trim().to_owned();
    }
    body.trim().to_owned()
}

fn parse_keyed_bullets(body: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    for line in body.lines() {
        let trimmed = line.trim();
        let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        else {
            continue;
        };
        if let Some((raw_key, raw_desc)) = item.split_once(':') {
            let key = raw_key.replace('`', "").trim().to_owned();
            let desc = raw_desc.trim().to_owned();
            if !key.is_empty() && !desc.is_empty() {
                entries.push((key, desc));
            }
        }
    }
    entries
}

fn extract_intra_doc_links(body: &str) -> Vec<String> {
    let mut targets = Vec::new();
    let mut scan = body;
    while let Some(open) = scan.find("[`") {
        let after = &scan[open + 2..];
        let Some(close) = after.find("`]") else {
            break;
        };
        let target = after[..close].trim();
        if !target.is_empty() {
            targets.push(target.to_owned());
        }
        scan = &after[close + 2..];
    }
    targets
}

fn filter_lone_refs(text: &str) -> String {
    text.lines()
        .filter(|line| {
            let trimmed = line.trim();
            !trimmed.is_empty()
                && !(trimmed.starts_with("[`") && trimmed.ends_with("`]"))
                && !trimmed.starts_with("Ref:")
                && !trimmed.starts_with("ref:")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn append_paragraph(slot: &mut Option<String>, addition: &str) {
    match slot {
        Some(existing) => {
            existing.push_str("\n\n");
            existing.push_str(addition);
        }
        None => *slot = Some(addition.to_owned()),
    }
}

fn push_unique(list: &mut Vec<String>, item: String) {
    if !list.contains(&item) {
        list.push(item);
    }
}

fn unescape_parsed_doc(doc: &mut ParsedDoc) {
    doc.summary = unescape_xml(&doc.summary);
    doc.remarks = doc.remarks.as_deref().map(unescape_xml);
    doc.example = doc.example.as_deref().map(unescape_xml);
    doc.formula = doc.formula.as_deref().map(unescape_xml);
    doc.returns = doc.returns.as_deref().map(unescape_xml);
    for response in &mut doc.responses {
        response.description = unescape_xml(&response.description);
    }
    for description in doc.params.values_mut() {
        *description = unescape_xml(description);
    }
}

fn unescape_xml(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn extract_attr(tag: &str, attr: &str) -> Option<String> {
    let needle = format!("{attr}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')? + start;
    Some(tag[start..end].trim().to_owned())
}

fn take_tag(src: &str, name: &str) -> Option<(String, String)> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let start = src.find(&open)?;
    let body_start = start + open.len();
    let end = src[body_start..].find(&close)? + body_start;
    let val = src[body_start..end].trim().to_owned();
    let mut rest = String::with_capacity(src.len());
    rest.push_str(&src[..start]);
    rest.push_str(&src[end + close.len()..]);
    Some((val, rest))
}

fn take_attr_tag(src: &str, name: &str, attr: &str) -> Option<(String, String, String)> {
    let prefix = format!("<{name} ");
    let close = format!("</{name}>");
    let start = src.find(&prefix)?;
    let open_end = src[start..].find('>')? + start;
    let open_tag = &src[start..=open_end];
    let attr_val = extract_attr(open_tag, attr)?;
    let body_start = open_end + 1;
    let end = src[body_start..].find(&close)? + body_start;
    let val = src[body_start..end].trim().to_owned();
    let mut rest = String::with_capacity(src.len());
    rest.push_str(&src[..start]);
    rest.push_str(&src[end + close.len()..]);
    Some((attr_val, val, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aspnet_xml_doc_tags() {
        let raw = r#"
 <summary>Searches personal drive by keyword.</summary>
 <remarks>Uses <see cref="desktop_rand"/> signing.</remarks>
 <example>test report</example>
 <returns>Matching file list.</returns>
 <response code="0">Success.</response>
 <response code="-6">Invalid session cookie.</response>
 <see cref="ListDir"/>
"#;
        let parsed = parse_doc_comment(raw);
        assert_eq!(parsed.summary, "Searches personal drive by keyword.");
        assert_eq!(
            parsed.remarks.as_deref(),
            Some("Uses [`desktop_rand`] signing.")
        );
        assert_eq!(parsed.example.as_deref(), Some("test report"));
        assert_eq!(parsed.returns.as_deref(), Some("Matching file list."));
        assert_eq!(parsed.responses.len(), 2);
        assert_eq!(parsed.responses[1].code, "-6");
        assert!(parsed.see_also.contains(&"ListDir".to_owned()));
    }

    #[test]
    fn test_rustdoc_markdown_sections() {
        let raw = r#"
 Lists available download acceleration tickets (`type=16`).

 Pass a returned `priviledge_id` into [`ConsumeSpeedupTicket`].

 # Responses
 - `0`: Success — returns `priviledge_list[]`.
 - `-6`: Invalid session cookies.

 # Example
 ```ignore
 let resp = client.execute(&tickets::QuerySpeedupTickets::default()).await?;
 ```

 # See also
 - [`ConsumeSpeedupTicket`]
 - [`crate::crypto::compute_desktop_rand`]
"#;
        let parsed = parse_doc_comment(raw);
        assert_eq!(
            parsed.summary,
            "Lists available download acceleration tickets (`type=16`)."
        );
        assert_eq!(
            parsed.remarks.as_deref(),
            Some("Pass a returned `priviledge_id` into [`ConsumeSpeedupTicket`].")
        );
        assert_eq!(parsed.responses.len(), 2);
        assert_eq!(parsed.responses[0].code, "0");
        assert_eq!(parsed.responses[1].code, "-6");
        assert_eq!(
            parsed.example.as_deref(),
            Some("let resp = client.execute(&tickets::QuerySpeedupTickets::default()).await?;")
        );
        assert_eq!(
            parsed.see_also,
            vec![
                "ConsumeSpeedupTicket".to_owned(),
                "crate::crypto::compute_desktop_rand".to_owned()
            ]
        );
    }

    #[test]
    fn test_rustdoc_formula_section() {
        let raw = r#"
 Salted MD5 signature for document previews.

 # Formula
 ```text
 preview_rand = hex_lower(MD5(BDUSS + PREVIEW_RAND_SALT + str(time)))
 ```
"#;
        let parsed = parse_doc_comment(raw);
        assert_eq!(
            parsed.summary,
            "Salted MD5 signature for document previews."
        );
        assert_eq!(
            parsed.formula.as_deref(),
            Some("preview_rand = hex_lower(MD5(BDUSS + PREVIEW_RAND_SALT + str(time)))")
        );
    }

    #[test]
    fn test_xml_entity_unescaping() {
        let raw = " <summary>A &amp; B</summary>\n <example>&lt;omitted when empty&gt;</example>";
        let parsed = parse_doc_comment(raw);
        assert_eq!(parsed.summary, "A & B");
        assert_eq!(parsed.example.as_deref(), Some("<omitted when empty>"));
    }

    #[test]
    fn test_plain_rust_doc_fallback() {
        let raw = " Fetch user quota.\n\n Requires an active `PanDesktop` session.";
        let parsed = parse_doc_comment(raw);
        assert_eq!(parsed.summary, "Fetch user quota.");
        assert_eq!(
            parsed.remarks.as_deref(),
            Some("Requires an active `PanDesktop` session.")
        );
    }

    #[test]
    fn test_preserves_unrecognized_heading_case() {
        let raw = r#"
 Checks device status.

 # Client Behavior
 - `ischeat != 0`: Displays warning banner.
"#;
        let parsed = parse_doc_comment(raw);
        assert_eq!(parsed.summary, "Checks device status.");
        assert_eq!(
            parsed.remarks.as_deref(),
            Some("**Client Behavior**\n\n- `ischeat != 0`: Displays warning banner.")
        );
    }

    #[test]
    fn test_strips_inline_backticks_from_response_keys() {
        let raw = r#"
 Example endpoint.

 # Responses
 - Non-zero `errno`: Request failed.
 - `8102` / `8103`: Anti-abuse freeze.
"#;
        let parsed = parse_doc_comment(raw);
        assert_eq!(parsed.responses.len(), 2);
        assert_eq!(parsed.responses[0].code, "Non-zero errno");
        assert_eq!(parsed.responses[1].code, "8102 / 8103");
    }
}
