//! # `bdnd-core` - Baidu Netdisk Desktop Protocol & Client Library
//!
//! Typed protocol definitions, cryptographic signing, transit slice decryption, and an optional
//! async HTTP client matching the official Baidu Netdisk Windows desktop client (`v8.11.2.101`,
//! Upload SDK `1.2.1.212`, P2SP kernel `3.0.20.234`).
//!
//! ## Architecture
//!
//! Every request in the Baidu Netdisk desktop protocol is structured around four explicit layers
//! so there are no opaque `<placeholder>` parameters:
//!
//! 1. **Transport Profiles ([`profile`]):** Each endpoint declares a [`profile::TransportProfile`]
//!    that fixes its base domain, `User-Agent`, required cookies, and automatic query signing suffix.
//! 2. **Typed Session Lifecycle ([`session`]):** Explicit structs track the progression from
//!    [`session::PassportCredentials`] → [`session::NetdiskCookies`] → [`session::SessionState`]
//!    (`uk`, `bdstoken`, decrypted RC4 `sign_key`, `vip`, `vip_level`, `cid`).
//! 3. **Typed Wire Encodings ([`types`]):** Distinct types like [`types::RemotePath`],
//!    [`types::HexMd5Lower`], [`types::JsonString`], [`types::VipType`], and [`types::AppId`] make
//!    wire serialization rules (percent-encoding, JSON-in-form, enums) explicit in the type system.
//! 4. **Verified Crypto & Framing ([`crypto`], [`transit`]):** Pure, unit-tested implementations
//!    of `devuid` generation (IEEE CRC-32), RC4 `uinfo -> sign_key` decryption, `rand`/`rand2`,
//!    `kernel_rand`, Passport `sig`, `thirdcreate` `sign`, upload chunk sizing, and per-slice
//!    AES-CTR/CBC/CFB transit decryption.

pub mod api;
#[cfg(feature = "client")]
pub mod client;
pub mod crypto;
pub mod endpoint;
pub mod error;
pub mod profile;
pub mod session;
pub mod transit;
pub mod types;

#[cfg(feature = "client")]
pub use client::BdndClient;
pub use endpoint::{Endpoint, Params, RequestBody, WireRequest};
pub use error::{Error, Result};
pub use profile::{ClientConfig, Host, SigningScheme, TransportProfile};
pub use session::{DssDeviceCredentials, NetdiskCookies, PassportCredentials, SessionState};
