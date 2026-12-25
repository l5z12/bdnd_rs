# `bdnd_rs`

Baidu Netdisk PC desktop (`v8.11.2.101`) protocol research, API specification, and Rust client workspace.

Documentation: [https://l5z12.github.io/bdnd_rs/](https://l5z12.github.io/bdnd_rs/)

> [!IMPORTANT]
> The information in this repository is not well tested. Code is writted by AI(to be specific, Gemini 4 Neon).
> API calls and the CLI may fail even if you strictly follow the API doc/use the CLI as intended.
> I am trying to fix any error I can find. This will take time. Please report the issue with necessary information.
> If you understand all of these, you can now visit the [API doc web](https://l5z12.github.io/bdnd_rs) hosted on GitHub pages.

## Layout

- [`docs/API_REFERENCE.md`](docs/API_REFERENCE.md) — Protocol specification, parameter/token provenance, signing & transit decryption formulas (**19** verified algorithms), binary push channel notes, and test vectors.
- [`docs/ENDPOINTS_CATALOG.md`](docs/ENDPOINTS_CATALOG.md) — Exhaustive catalog of **710** HTTP API endpoints (**100% typed in Rust, `0` cataloged-only**) with methods, transport profiles, request variables, response fields, and binary/ASAR sources, plus an appendix of verified excluded non-API/alias/dead URLs.
- [`docs/calculator.js`](docs/calculator.js) — Interactive signing (including HMAC-SHA1, SAPI MD5, PCS adv, taskscore, `devuid`/RC4, AES slice key/IV, and upload chunking) calculator plugin loaded via [`apidoc.toml`](apidoc.toml).
- [`crates/apidoc/`](crates/apidoc/) — Smart, zero-annotation Rust AST API & protocol documentation generator (`cargo run -p apidoc`). Parses ordinary Rust `struct`s, `enum`s, `const`s (including private helpers), `impl Endpoint` blocks, `extra_headers`, standard Rustdoc comments (`///` and `//!`), and `#[cfg(test)]` vectors directly with `syn`, emitting `site/index.html`, `site/spec.json`, and OpenAPI 3.1.0 `site/openapi.json`.
- [`crates/bdnd-core/`](crates/bdnd-core/) — Pure core Rust protocol library (`types`, `profile`, `session`, `crypto`, `transit`, `endpoint`, `api::*`, optional async `BdndClient` with `prepare_at`, `execute`, `execute_envelope`, `execute_text`, `execute_bytes`, `execute_raw`, `download_range`, `download_slice`, and `bootstrap_session`). Contains **zero** documentation-framework dependencies, annotations, or doc-only trait members.
- [`crates/bdnd/`](crates/bdnd/) — Customizable high-level async SDK built on `bdnd-core` with pluggable `Transport`, `Interceptor`, `RetryPolicy`, `RateLimiter`, `Clock`, `SessionStore`, `TransferObserver`, `UrlSelector`, `ServerSelector`, and `TransferCheckpointer` traits, plus ergonomic services (`auth`, `fs`, `transfer`, `share`, `recycle`, `cloud_dl`, `tickets`).
- [`crates/bdnd-cli/`](crates/bdnd-cli/) — Full-featured `bdnd` CLI & interactive full-screen Ratatui TUI (`bdnd` / `bdnd tui`) with in-terminal scannable QR login, rounded `comfy-table` tables, `inquire` prompts, streaming hashes, TOML config + env + flag layering, progress bars, `--json` output on every command, and offline `crypto` utilities.
- [`crates/bdnd-core/examples/`](crates/bdnd-core/examples/) — Runnable offline examples (`wire_inspection`, `upload_plan`).

## SDK & CLI Quick Start

```rust
use bdnd::{Bdnd, ExponentialBackoff, JsonFileSessionStore, TracingInterceptor};
use bdnd_core::types::RemotePath;

let client = Bdnd::builder()
    .session_store(JsonFileSessionStore::new(JsonFileSessionStore::default_path()?))
    .retry_policy(ExponentialBackoff::new(4))
    .max_requests_per_sec(10.0)
    .max_bytes_per_sec(10 * 1024 * 1024)
    .interceptor(TracingInterceptor)
    .build_and_load()
    .await?;

let files = client.fs().list_all(&RemotePath::root(), &Default::default()).await?;
```

```sh
cargo run -p bdnd-cli -- init                      # interactive device & client setup wizard
cargo run -p bdnd-cli                              # launch full-screen interactive TUI
cargo run -p bdnd-cli -- tui /Movies               # launch TUI at a starting path
cargo run -p bdnd-cli -- auth login                # render scannable QR code in terminal
cargo run -p bdnd-cli -- auth login --open         # also open QR PNG in default viewer
cargo run -p bdnd-cli -- share info "https://pan.baidu.com/s/1AbCd?pwd=wxyz"
cargo run -p bdnd-cli -- ls / --json
cargo run -p bdnd-cli -- upload ./file.bin /file.bin
cargo run -p bdnd-cli -- download /file.bin ./out.bin
cargo run -p bdnd-cli -- crypto chunk-size 10GiB --json
```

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

## Fetching Official Client Artifacts

The official release manifest at `https://pan.baidu.com/disk/cmsdata?do=client` lists Windows installer URLs on `issuepcdn.baidupcs.com`, which `302`-redirect to port-`19001` `*.antpcdn.com` PCDN nodes that often stall or fail TLS handshakes. Replace `issuepcdn.baidupcs.com` with `issuecdn.baidupcs.com` (same path) to download directly over standard HTTPS:

```sh
# BaiduNetdisk_8.11.2.101_x64.exe (SHA-256: 99d79584140bd3a4944d3506e3a7a87ddd7d206887e5569a1b0cf94e7c9fab91)
curl -fSL --retry 3 -o BaiduNetdisk_8.11.2.101_x64.exe \
  "https://issuecdn.baidupcs.com/issue/netdisk/yunguanjia/x64/BaiduNetdisk_8.11.2.101_x64.exe"

# Unpack statically without executing the installer
7z x -y -o extracted BaiduNetdisk_8.11.2.101_x64.exe
7z x -y -o app_stable 'extracted/$PLUGINSDIR/app_stable.7z'
```

## License

- `crates/apidoc` is licensed under the Mozilla Public License 2.0 (`MPL-2.0`); see [crates/apidoc/LICENSE](crates/apidoc/LICENSE).
- Everything else in this repository is licensed under the GNU Affero General Public License v3.0 (`AGPL-3.0-only`); see [LICENSE](LICENSE).
