//! Automatic extraction of multi-step workflows from standard Rustdoc `# Workflow: <Title>`
//! sections inside module-level `//!` doc comments.
//!
//! Supported syntax:
//! ```text
//! //! # Workflow: QR Code Login & Session Bootstrap
//! //! <!-- id: auth-bootstrap -->
//! //!
//! //! Full 7-step startup flow from unauthenticated client to a signed `SessionState`.
//! //!
//! //! 1. **Request QR Channel** ([`GetQrCode`]): Render `imgurl` as QR code. Produces: `qr_sign`.
//! //! 2. **Compute Hashes**: Compute chunk sizes locally. Produces: `block_list`, `slice-md5`.
//! ```

use crate::scanner::index::CrateIndex;
use crate::spec::{WorkflowSpec, WorkflowStep};

/// Extract all `# Workflow: <Title>` sections from module `//!` doc comments.
pub fn extract_workflows(index: &CrateIndex) -> Vec<WorkflowSpec> {
    let mut workflows = Vec::new();

    for mod_info in index.modules.values() {
        parse_module_workflows(&mod_info.doc_raw, &mut workflows);
    }

    workflows.sort_by(|a, b| a.id.cmp(&b.id));
    workflows
}

fn parse_module_workflows(doc_raw: &str, out: &mut Vec<WorkflowSpec>) {
    let lines: Vec<&str> = doc_raw
        .lines()
        .map(|l| l.strip_prefix(' ').unwrap_or(l))
        .collect();

    let mut i = 0usize;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        let heading = trimmed
            .strip_prefix("# Workflow:")
            .or_else(|| trimmed.strip_prefix("## Workflow:"));
        let Some(raw_title) = heading else {
            i += 1;
            continue;
        };

        let name = raw_title.trim().to_owned();
        i += 1;

        let mut id = slugify(&name);
        let mut summary_lines = Vec::new();
        let mut steps = Vec::new();

        while i < lines.len() {
            let line = lines[i].trim();
            // Stop at next top-level heading.
            if (line.starts_with("# ") || line.starts_with("## ")) && !line.is_empty() {
                break;
            }
            if let Some(rest) = line
                .strip_prefix("<!--")
                .and_then(|s| s.strip_suffix("-->"))
                && let Some(explicit_id) = rest.trim().strip_prefix("id:")
            {
                let cleaned = explicit_id.trim();
                if !cleaned.is_empty() {
                    id = cleaned.to_owned();
                }
                i += 1;
                continue;
            }
            if let Some((order, step_text)) = parse_numbered_line(line) {
                steps.push(parse_step(order, step_text));
            } else if steps.is_empty() && !line.is_empty() {
                summary_lines.push(line);
            }
            i += 1;
        }

        if !steps.is_empty() {
            out.push(WorkflowSpec {
                id,
                name,
                summary: summary_lines.join(" "),
                steps,
            });
        }
    }
}

fn parse_numbered_line(line: &str) -> Option<(u8, &str)> {
    let dot_idx = line.find(". ")?;
    let num_str = &line[..dot_idx];
    if num_str.is_empty() || !num_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let order = num_str.parse::<u8>().ok()?;
    Some((order, line[dot_idx + 2..].trim()))
}

fn parse_step(order: u8, text: &str) -> WorkflowStep {
    // Expected: `**Title** ([`EndpointStruct`]): Detail text. Produces: `tok1`, `tok2`.`
    let (title, rest) = if let Some(after_open) = text.strip_prefix("**")
        && let Some(close_idx) = after_open.find("**")
    {
        (
            after_open[..close_idx].trim().to_owned(),
            after_open[close_idx + 2..].trim(),
        )
    } else if let Some((t, r)) = text.split_once(':') {
        (t.trim().to_owned(), r.trim())
    } else {
        (text.trim().to_owned(), "")
    };

    let mut endpoint_id = None;
    let mut after_ep = rest;
    if let Some(after_paren) = rest.strip_prefix("([`")
        && let Some(end_paren) = after_paren.find("`])")
    {
        let raw_target = after_paren[..end_paren].trim();
        let short = raw_target.rsplit("::").next().unwrap_or(raw_target);
        if !short.is_empty() {
            endpoint_id = Some(short.to_owned());
        }
        after_ep = after_paren[end_paren + 3..].trim();
    }

    let detail_raw = after_ep.strip_prefix(':').unwrap_or(after_ep).trim();
    let (detail, produces) = if let Some(prod_idx) = detail_raw.rfind("Produces:") {
        let before = detail_raw[..prod_idx].trim().to_owned();
        let after = &detail_raw[prod_idx + "Produces:".len()..];
        (before, extract_backticked_tokens(after))
    } else {
        (detail_raw.to_owned(), Vec::new())
    };

    WorkflowStep {
        order,
        title,
        endpoint_id,
        detail,
        produces,
    }
}

fn extract_backticked_tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(open) = rest.find('`') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('`') else {
            break;
        };
        let tok = after[..close].trim();
        if !tok.is_empty() {
            out.push(tok.to_owned());
        }
        rest = &after[close + 1..];
    }
    out
}

fn slugify(title: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = true;
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_end_matches('-').to_owned()
}
