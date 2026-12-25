//! Automatic wire-encoding discovery: built-in HTTP encodings + `#[serde(transparent)]`
//! string newtypes (like `RemotePath` and `HexMd5Lower`) discovered from the crate AST.

use crate::docparse::parse_doc_comment;
use crate::scanner::ast_util::{extract_doc_string, parse_serde_attrs, to_snake_case};
use crate::scanner::index::{CrateIndex, is_public};
use crate::spec::EncodingSpec;
use syn::Fields;

/// Collect the standard HTTP wire encodings plus any domain newtype encodings defined in `index`.
pub fn extract_encodings(index: &CrateIndex) -> Vec<EncodingSpec> {
    let mut encodings = builtin_encodings();

    for name in &index.struct_order {
        let Some(st) = index.structs.get(name) else {
            continue;
        };
        if !is_public(&st.item.vis) {
            continue;
        }
        let serde_attrs = parse_serde_attrs(&st.item.attrs);
        if !serde_attrs.transparent {
            continue;
        }
        let Fields::Unnamed(ref unnamed) = st.item.fields else {
            continue;
        };
        if unnamed.unnamed.len() != 1 {
            continue;
        }
        // Only treat transparent string wrappers in `types` (or those with `->` doc examples)
        // as wire encodings (excludes session/crypto wrappers like `DevUid` which belong in Tokens/Crypto).
        let doc_raw = extract_doc_string(&st.item.attrs);
        let parsed = parse_doc_comment(&doc_raw);
        let Some(ex) = parsed.example.as_deref() else {
            continue;
        };
        let Some((ex_in, ex_wire)) = ex.split_once("->").or_else(|| ex.split_once("→")) else {
            continue;
        };

        let id = to_snake_case(name);
        let rule = match parsed.remarks {
            Some(remarks) => format!("{} {remarks}", parsed.summary),
            None => parsed.summary,
        };
        let display_name = humanize_encoding_name(name);

        let spec = EncodingSpec {
            id: id.clone(),
            name: display_name,
            rust_type: name.clone(),
            rule,
            example_input: ex_in.trim().to_owned(),
            example_wire: ex_wire.trim().to_owned(),
        };

        if let Some(slot) = encodings.iter_mut().find(|e| e.id == id) {
            *slot = spec;
        } else {
            encodings.push(spec);
        }
    }

    encodings.sort_by(|a, b| a.id.cmp(&b.id));
    encodings
}

fn humanize_encoding_name(rust_type: &str) -> String {
    match rust_type {
        "RemotePath" => "Remote POSIX Path (Percent-Encoded)".to_owned(),
        "HexMd5Lower" => "32-Char Lowercase Hex MD5".to_owned(),
        other => other.to_owned(),
    }
}

fn builtin_encodings() -> Vec<EncodingSpec> {
    vec![
        EncodingSpec {
            id: "url_percent_utf8".into(),
            name: "RFC 3986 Percent-Encoded UTF-8".into(),
            rust_type: "String (percent-encoded)".into(),
            rule: "UTF-8 bytes outside ALPHA / DIGIT / '-' / '.' / '_' / '~' are encoded as %XX (uppercase hex). Spaces become %20 (not '+').".into(),
            example_input: "test report 中文".into(),
            example_wire: "test%20report%20%E4%B8%AD%E6%96%87".into(),
        },
        EncodingSpec {
            id: "json_in_form".into(),
            name: "JSON String Inside Form-URLEncoded Field".into(),
            rust_type: "JsonString<T>".into(),
            rule: "Serialize T to compact JSON, then percent-encode the resulting JSON string as the value of an application/x-www-form-urlencoded key.".into(),
            example_input: r#"["/a.txt","/b.txt"]"#.into(),
            example_wire: "%5B%22%2Fa.txt%22%2C%22%2Fb.txt%22%5D".into(),
        },
        EncodingSpec {
            id: "json_in_query".into(),
            name: "JSON String Inside Query Parameter".into(),
            rust_type: "JsonString<T>".into(),
            rule: "Serialize T to compact JSON, then percent-encode inside a URL query parameter (e.g. fields=[\"bdstoken\"]).".into(),
            example_input: r#"["bdstoken"]"#.into(),
            example_wire: "%5B%22bdstoken%22%5D".into(),
        },
        EncodingSpec {
            id: "base64_std".into(),
            name: "Standard RFC 4648 Base64".into(),
            rust_type: "base64::engine::general_purpose::STANDARD".into(),
            rule: "Alphabet A-Z a-z 0-9 + / with '=' padding. Percent-encoded when placed in query params.".into(),
            example_input: "1700000000,123456".into(),
            example_wire: "MTcwMDAwMDAwMCwxMjM0NTY%3D".into(),
        },
        EncodingSpec {
            id: "csv_list".into(),
            name: "Comma-Separated List".into(),
            rust_type: "Vec<T> joined by ','".into(),
            rule: "Values joined with ',' (e.g. task_ids=101,102 or status=0,1).".into(),
            example_input: "[101, 102, 103]".into(),
            example_wire: "101,102,103".into(),
        },
        EncodingSpec {
            id: "json_body".into(),
            name: "Application/JSON Request Body".into(),
            rust_type: "serde_json::Value".into(),
            rule: "UTF-8 JSON body sent with Content-Type: application/json.".into(),
            example_input: r#"{"fsids":[12345]}"#.into(),
            example_wire: r#"{"fsids":[12345]}"#.into(),
        },
        EncodingSpec {
            id: "raw_bytes".into(),
            name: "Raw Binary Stream".into(),
            rust_type: "Vec<u8>".into(),
            rule: "Unencoded raw bytes sent with Content-Type: application/octet-stream.".into(),
            example_input: "4 MiB chunk bytes".into(),
            example_wire: "<4194304 raw bytes>".into(),
        },
        EncodingSpec {
            id: "plain".into(),
            name: "Plain ASCII / Integer / Enum".into(),
            rust_type: "String / u64 / enum".into(),
            rule: "ASCII token, base-10 integer, or enum literal requiring no special escaping.".into(),
            example_input: "250528".into(),
            example_wire: "250528".into(),
        },
    ]
}
