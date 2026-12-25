# `bdnd_rs`

Baidu Netdisk PC desktop (`v8.11.2.101`) protocol research, API specification, and Rust client workspace.

## Layout

- [`docs/API_REFERENCE.md`](docs/API_REFERENCE.md) — Protocol specification, parameter/token provenance, signing & transit decryption formulas (**19** verified algorithms), binary push channel notes, and test vectors.
- [`docs/ENDPOINTS_CATALOG.md`](docs/ENDPOINTS_CATALOG.md) — Exhaustive catalog of **710** HTTP API endpoints (**100% typed in Rust, `0` cataloged-only**) with methods, transport profiles, request variables, response fields, and binary/ASAR sources, plus an appendix of verified excluded non-API/alias/dead URLs.
- [`docs/calculator.js`](docs/calculator.js) — Interactive signing (including HMAC-SHA1, SAPI MD5, PCS adv, taskscore, `devuid`/RC4, AES slice key/IV, and upload chunking) calculator plugin loaded via [`apidoc.toml`](apidoc.toml).
- [`crates/apidoc/`](crates/apidoc/) — Smart, zero-annotation Rust AST API & protocol documentation generator (`cargo run -p apidoc`). Parses ordinary Rust `struct`s, `enum`s, `const`s (including private helpers), `impl Endpoint` blocks, `extra_headers`, standard Rustdoc comments (`///` and `//!`), and `#[cfg(test)]` vectors directly with `syn`, emitting `site/index.html`, `site/spec.json`, and OpenAPI 3.1.0 `site/openapi.json`.
- [`crates/bdnd-core/`](crates/bdnd-core/) — Pure core Rust protocol library (`types`, `profile`, `session`, `crypto`, `transit`, `endpoint`, `api::*`, optional async `BdndClient` with `prepare_at`, `execute`, `execute_envelope`, `execute_text`, `execute_bytes`, `execute_raw`, `download_range`, `download_slice`, and `bootstrap_session`). Contains **zero** documentation-framework dependencies, annotations, or doc-only trait members.
- [`crates/bdnd-core/examples/`](crates/bdnd-core/examples/) — Runnable offline examples (`wire_inspection`, `upload_plan`).

## Quick Check

```sh
cargo fmt --all -- --check
cargo run -p apidoc
cargo test --workspace --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo doc --workspace --no-deps --all-features
cargo run -p bdnd-core --example wire_inspection
cargo run -p bdnd-core --example upload_plan
```

## License

- `crates/apidoc` is licensed under the Mozilla Public License 2.0 (`MPL-2.0`); see [crates/apidoc/LICENSE](crates/apidoc/LICENSE).
- Everything else in this repository is licensed under the GNU Affero General Public License v3.0 (`AGPL-3.0-only`); see [LICENSE](LICENSE).
