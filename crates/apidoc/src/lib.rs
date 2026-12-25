//! Zero-annotation Rust AST documentation generator for protocol and HTTP API crates.
//!
//! Parses ordinary Rust `struct`s, `enum`s, `const`s, `impl Endpoint` blocks, standard Rustdoc
//! comments (`///` and `//!`), and `#[cfg(test)]` vectors directly with `syn`, then emits a
//! standalone interactive static portal (`index.html`, `spec.json`, `openapi.json`).

pub mod catalog;
pub mod config;
pub mod docparse;
mod highlight;
pub mod openapi;
mod render;
pub mod scanner;
pub mod site;
pub mod spec;

pub use config::ApidocConfig;
pub use docparse::{ParsedDoc, ResponseCodeDoc, parse_doc_comment};
pub use openapi::to_openapi;
pub use scanner::{generate_from_config, generate_from_crate};
pub use serde_json;
pub use site::{
    check_spec, validate_spec, write_site, write_site_with_assets, write_site_with_script,
};
pub use spec::*;
