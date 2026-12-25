//! Typed Baidu Netdisk API endpoint modules.
//!
//! Every struct in these modules is verified against IDA Pro decompilation of the desktop client
//! binaries (`browserengine.dll`, `bnusdk.dll`, `kernel.dll`, `logonbd.dll`, `entsyncengine.dll`,
//! `EntBaiduNetdiskImageViewer.exe`, `minosagent.dll`) or 2-hop ASAR call-site analysis.

pub mod account;
pub mod activities;
pub mod ai;
pub mod auth;
pub mod cloud_dl;
pub mod config;
pub mod download;
pub mod dss;
pub mod enterprise;
pub mod fs;
pub mod im;
pub mod knowledge;
pub mod media;
pub mod ostp;
pub mod recent;
pub mod recycle;
pub mod share;
pub mod sync;
pub mod tickets;
pub mod upload;
