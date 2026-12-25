//! Pure-Rust, HTML-escaping syntax highlighters emitting `<span class="syn-*">` markup
//! matching `crates/apidoc/web/src/lib/highlight.tsx`.

use crate::spec::WireExample;

/// Escape HTML special characters for safe text and attribute interpolation.
pub(crate) fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn span(cls: &str, text: &str) -> String {
    format!("<span class=\"{cls}\">{}</span>", escape_html(text))
}

fn is_http_method_token(s: &str) -> bool {
    matches!(
        s,
        "GET" | "POST" | "PUT" | "DELETE" | "PATCH" | "HEAD" | "OPTIONS"
    )
}

fn is_rust_keyword(s: &str) -> bool {
    matches!(
        s,
        "let"
            | "mut"
            | "pub"
            | "fn"
            | "struct"
            | "enum"
            | "impl"
            | "use"
            | "as"
            | "in"
            | "for"
            | "if"
            | "else"
            | "match"
            | "return"
            | "async"
            | "await"
            | "true"
            | "false"
            | "self"
            | "Self"
            | "const"
            | "static"
            | "ref"
            | "move"
            | "where"
            | "type"
            | "mod"
            | "while"
            | "loop"
            | "break"
            | "continue"
    )
}

fn highlight_percent_encoded(s: &str, base_cls: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::new();
    let mut i = 0usize;
    let mut seg_start = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
        {
            if i > seg_start {
                out.push_str(&span(base_cls, &s[seg_start..i]));
            }
            out.push_str(&span("syn-num", &s[i..i + 3]));
            i += 3;
            seg_start = i;
        } else {
            i += 1;
        }
    }
    if seg_start < bytes.len() {
        out.push_str(&span(base_cls, &s[seg_start..]));
    }
    out
}

fn highlight_query_value(val: &str) -> String {
    if val.is_empty() {
        return String::new();
    }
    if val.starts_with('<') && val.ends_with('>') {
        return span("syn-comment", val);
    }
    if is_numeric_literal(val) {
        return span("syn-num", val);
    }
    if matches!(val, "true" | "false" | "null") {
        return span("syn-kw", val);
    }
    if val.contains('%') {
        return highlight_percent_encoded(val, "syn-str");
    }
    span("syn-str", val)
}

fn highlight_query(qs: &str) -> String {
    let mut out = String::new();
    for (idx, pair) in qs.split('&').enumerate() {
        if idx > 0 {
            out.push_str(&span("syn-punct", "&"));
        }
        if let Some((k, v)) = pair.split_once('=') {
            out.push_str(&span("syn-key", k));
            out.push_str(&span("syn-punct", "="));
            out.push_str(&highlight_query_value(v));
        } else {
            out.push_str(&escape_html(pair));
        }
    }
    out
}

fn is_numeric_literal(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let start = usize::from(bytes[0] == b'-');
    if start >= bytes.len() {
        return false;
    }
    let mut saw_digit = false;
    let mut saw_dot = false;
    for &b in &bytes[start..] {
        if b.is_ascii_digit() {
            saw_digit = true;
        } else if b == b'.' && !saw_dot && saw_digit {
            saw_dot = true;
        } else {
            return false;
        }
    }
    saw_digit
}

/// Highlight a URL with scheme+host, path, query pairs, and `%XX` escapes.
pub(crate) fn highlight_url(url: &str) -> String {
    let mut out = String::new();
    let (base, query) = match url.split_once('?') {
        Some((b, q)) => (b, Some(q)),
        None => (url, None),
    };
    if let Some(scheme_end) = base.find("://") {
        let after_scheme = &base[scheme_end + 3..];
        let path_pos = after_scheme.find('/').unwrap_or(after_scheme.len());
        let host = &base[..scheme_end + 3 + path_pos];
        let path = &after_scheme[path_pos..];
        out.push_str(&span("syn-comment", host));
        if !path.is_empty() {
            out.push_str(&span("syn-fn", path));
        }
    } else if !base.is_empty() {
        out.push_str(&span("syn-fn", base));
    }
    if let Some(qs) = query {
        out.push_str(&span("syn-punct", "?"));
        out.push_str(&highlight_query(qs));
    }
    out
}

/// Highlight a JSON string.
pub(crate) fn highlight_json(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() * 2);
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(bytes.len());
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            let end = i;
            let mut j = end;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let is_key = j < bytes.len() && bytes[j] == b':';
            let tok = &s[start..end];
            if is_key {
                out.push_str(&span("syn-key", tok));
                if j > end {
                    out.push_str(&escape_html(&s[end..j]));
                }
                out.push_str(&span("syn-punct", ":"));
                i = j + 1;
            } else {
                out.push_str(&span("syn-str", tok));
            }
        } else if matches!(b, b'{' | b'}' | b'[' | b']' | b',' | b':') {
            out.push_str(&span("syn-punct", &s[i..i + 1]));
            i += 1;
        } else if b == b'-' || b.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < bytes.len()
                && (bytes[i].is_ascii_digit()
                    || matches!(bytes[i], b'.' | b'e' | b'E' | b'+' | b'-'))
            {
                i += 1;
            }
            out.push_str(&span("syn-num", &s[start..i]));
        } else if b.is_ascii_alphabetic() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
                i += 1;
            }
            let word = &s[start..i];
            if matches!(word, "true" | "false" | "null") {
                out.push_str(&span("syn-kw", word));
            } else {
                out.push_str(&escape_html(word));
            }
        } else {
            let ch = s[i..].chars().next().unwrap_or(' ');
            let mut buf = [0u8; 4];
            out.push_str(&escape_html(ch.encode_utf8(&mut buf)));
            i += ch.len_utf8();
        }
    }
    out
}

/// Highlight an HTTP wire example (`method`, `url`, headers, and optional body).
pub(crate) fn highlight_http(w: &WireExample, use_full_url: bool) -> String {
    let mut out = String::new();
    let url = if use_full_url {
        &w.full_url
    } else {
        &w.logical_url
    };
    out.push_str(&span("syn-kw", &w.method));
    out.push(' ');
    out.push_str(&highlight_url(url));

    for (k, v) in &w.headers {
        out.push('\n');
        out.push_str(&span("syn-key", k));
        out.push_str(&span("syn-punct", ": "));
        if k.eq_ignore_ascii_case("cookie") {
            out.push_str(&highlight_cookie_value(v));
        } else {
            out.push_str(&span("syn-str", v));
        }
    }

    if let Some(body) = &w.body_preview {
        out.push_str("\n\n");
        let trimmed = body.trim();
        let is_json = w
            .body_content_type
            .as_deref()
            .is_some_and(|ct| ct.contains("json"))
            || trimmed.starts_with('{')
            || trimmed.starts_with('[');
        if is_json {
            out.push_str(&highlight_json(body));
        } else if w
            .body_content_type
            .as_deref()
            .is_some_and(|ct| ct.contains("x-www-form-urlencoded"))
            || (body.contains('=') && !body.starts_with('<'))
        {
            out.push_str(&highlight_query(body));
        } else if body.starts_with('<') && body.ends_with('>') {
            out.push_str(&span("syn-comment", body));
        } else {
            out.push_str(&escape_html(body));
        }
    }
    out
}

fn highlight_cookie_value(val: &str) -> String {
    let mut out = String::new();
    for (i, part) in val.split(';').enumerate() {
        if i > 0 {
            out.push_str(&span("syn-punct", ";"));
        }
        let leading = part.len() - part.trim_start().len();
        if leading > 0 {
            out.push_str(&escape_html(&part[..leading]));
        }
        let trimmed = &part[leading..];
        if let Some((k, v)) = trimmed.split_once('=') {
            out.push_str(&span("syn-key", k));
            out.push_str(&span("syn-punct", "="));
            out.push_str(&highlight_query_value(v));
        } else {
            out.push_str(&escape_html(trimmed));
        }
    }
    out
}

/// Highlight a generated cURL command string.
pub(crate) fn highlight_curl(w: &WireExample) -> String {
    let mut out = String::new();
    out.push_str(&span("syn-fn", "curl"));
    out.push(' ');
    out.push_str(&span("syn-kw", "-X"));
    out.push(' ');
    out.push_str(&span("syn-type", &w.method));
    out.push(' ');
    out.push_str(&span("syn-punct", "'"));
    out.push_str(&highlight_url(&w.full_url.replace('\'', "'\\''")));
    out.push_str(&span("syn-punct", "'"));

    for (k, v) in &w.headers {
        out.push_str(" \\\n  ");
        out.push_str(&span("syn-kw", "-H"));
        out.push(' ');
        out.push_str(&span(
            "syn-str",
            &format!("'{}: {}'", k, v.replace('\'', "'\\''")),
        ));
    }
    if let Some(body) = &w.body_preview {
        let is_raw = w.body_content_type.as_deref() == Some("application/octet-stream")
            || (body.starts_with('<') && body.ends_with(" raw bytes>"));
        out.push_str(" \\\n  ");
        if is_raw {
            out.push_str(&span("syn-kw", "--data-binary"));
            out.push(' ');
            out.push_str(&span("syn-str", "'@chunk.bin'"));
        } else {
            out.push_str(&span("syn-kw", "--data-raw"));
            out.push(' ');
            out.push_str(&span(
                "syn-str",
                &format!("'{}'", body.replace('\'', "'\\''")),
            ));
        }
    }
    out
}

/// Highlight a Rust code snippet.
pub(crate) fn highlight_rust(code: &str) -> String {
    let bytes = code.as_bytes();
    let mut out = String::with_capacity(code.len() * 2);
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        // Line comment
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            let start = i;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            out.push_str(&span("syn-comment", &code[start..i]));
        } else if b == b'"' {
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(bytes.len());
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            out.push_str(&span("syn-str", &code[start..i]));
        } else if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
            {
                i += 1;
            }
            out.push_str(&span("syn-num", &code[start..i]));
        } else if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &code[start..i];
            let next_ch = code[i..].chars().next();
            if is_rust_keyword(word) {
                out.push_str(&span("syn-kw", word));
            } else if next_ch == Some('!') {
                out.push_str(&span("syn-fn", &format!("{word}!")));
                i += 1;
            } else if word.len() > 1
                && word
                    .bytes()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_')
            {
                out.push_str(&span("syn-const", word));
            } else if word.starts_with(|c: char| c.is_ascii_uppercase()) {
                out.push_str(&span("syn-type", word));
            } else if next_ch == Some('(') {
                out.push_str(&span("syn-fn", word));
            } else if next_ch == Some(':')
                && code[i..].starts_with(':')
                && !code[i..].starts_with("::")
            {
                out.push_str(&span("syn-key", word));
            } else {
                out.push_str(&escape_html(word));
            }
        } else if b.is_ascii_punctuation() {
            let start = i;
            if code[i..].starts_with("::") {
                i += 2;
            } else {
                i += 1;
            }
            out.push_str(&span("syn-punct", &code[start..i]));
        } else {
            let ch = code[i..].chars().next().unwrap_or(' ');
            let mut buf = [0u8; 4];
            out.push_str(&escape_html(ch.encode_utf8(&mut buf)));
            i += ch.len_utf8();
        }
    }
    out
}

/// Highlight a cryptographic formula block.
pub(crate) fn highlight_formula(formula: &str) -> String {
    let mut lines_out = Vec::new();
    for line in formula.lines() {
        if let Some(comment_idx) = line.find("//") {
            let (code, comment) = line.split_at(comment_idx);
            lines_out.push(format!(
                "{}{}",
                highlight_formula_code(code),
                span("syn-comment", comment)
            ));
        } else if line.trim_start().starts_with('#') {
            lines_out.push(span("syn-comment", line));
        } else {
            lines_out.push(highlight_formula_code(line));
        }
    }
    lines_out.join("\n")
}

fn highlight_formula_code(code: &str) -> String {
    let bytes = code.as_bytes();
    let mut out = String::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' || b == b'\'' {
            let quote = b;
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(bytes.len());
                } else if bytes[i] == quote {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            out.push_str(&span("syn-str", &code[start..i]));
        } else if b == b'0' && i + 1 < bytes.len() && matches!(bytes[i + 1], b'x' | b'X') {
            let start = i;
            i += 2;
            while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                i += 1;
            }
            out.push_str(&span("syn-num", &code[start..i]));
        } else if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            out.push_str(&span("syn-num", &code[start..i]));
        } else if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &code[start..i];
            let next_ch = code[i..].chars().next();
            if matches!(
                word,
                "for" | "in" | "if" | "else" | "while" | "and" | "or" | "not"
            ) {
                out.push_str(&span("syn-kw", word));
            } else if word.len() > 1
                && word
                    .bytes()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_')
            {
                out.push_str(&span("syn-const", word));
            } else if next_ch == Some('(') {
                out.push_str(&span("syn-fn", word));
            } else {
                out.push_str(&span("syn-key", word));
            }
        } else if b.is_ascii_punctuation() {
            out.push_str(&span("syn-punct", &code[i..i + 1]));
            i += 1;
        } else {
            let ch = code[i..].chars().next().unwrap_or(' ');
            let mut buf = [0u8; 4];
            out.push_str(&escape_html(ch.encode_utf8(&mut buf)));
            i += ch.len_utf8();
        }
    }
    out
}

/// Highlight a profile signing scheme string.
pub(crate) fn highlight_signing(s: &str) -> String {
    let mut out = String::new();
    let mut i = 0usize;
    let bytes = s.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let end = s[i..].find('>').map_or(bytes.len(), |idx| i + idx + 1);
            out.push_str(&span("syn-key", &s[i..end]));
            i = end;
        } else if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &s[start..i];
            if is_http_method_token(word) {
                out.push_str(&span("syn-kw", word));
            } else if word.bytes().all(|c| c.is_ascii_uppercase() || c == b'_') && word.len() > 1 {
                out.push_str(&span("syn-const", word));
            } else if s[i..].starts_with('(') {
                out.push_str(&span("syn-fn", word));
            } else {
                out.push_str(&escape_html(word));
            }
        } else {
            let ch = s[i..].chars().next().unwrap_or(' ');
            let mut buf = [0u8; 4];
            out.push_str(&escape_html(ch.encode_utf8(&mut buf)));
            i += ch.len_utf8();
        }
    }
    out
}

/// Highlight an example scalar/JSON/URL value.
pub(crate) fn highlight_value(val: &str) -> String {
    let trimmed = val.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return highlight_json(val);
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return highlight_url(val);
    }
    if is_numeric_literal(trimmed) {
        return span("syn-num", val);
    }
    if matches!(trimmed, "true" | "false" | "null") {
        return span("syn-kw", val);
    }
    if trimmed.starts_with('<') && trimmed.ends_with('>') {
        return span("syn-comment", val);
    }
    span("syn-str", val)
}
