# Security Policy

## Reporting a Vulnerability

Please do not open a public GitHub issue for security vulnerabilities.

Instead, submit a private report via GitHub Security Advisories:
[https://github.com/l5z12/bdnd_rs/security/advisories/new](https://github.com/l5z12/bdnd_rs/security/advisories/new)

Include:
- Affected crate, file path, or workflow
- Reproduction steps or proof of concept
- Impact assessment (if known)

## Scope

In scope:
- `bdnd-core`, `bdnd`, and `bdnd-cli` (for example: credential leakage in logs, config, or session storage; transit decryption flaws; path traversal during download)
- `crates/apidoc` and its generated static portal (for example: XSS in rendered HTML, unsafe URL handling, or path traversal when copying assets)
- `.github/workflows` (for example: unsafe workflow permissions or untrusted input injection)

Out of scope:
- Vulnerabilities in Baidu's servers, web services, or official proprietary desktop binaries (report those directly to Baidu's security team)

## Supported Versions

Security fixes target the latest commit on `main` and the latest tagged release.
