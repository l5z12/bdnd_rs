//! Transport profiles, base hosts, `User-Agent` strings, and client identity configuration.
//!
//! Instead of repeating host URLs, `User-Agent` headers, cookies, and signing suffixes on every
//! endpoint, each endpoint binds to one [`TransportProfile`].

use crate::crypto::DevUid;
use crate::types::{ClientType, Platform};
use serde::{Deserialize, Serialize};

/// Official Windows x64 desktop client version string (`BaiduNetdisk_8.11.2.101_x64.exe`).
pub const DEFAULT_APP_VER: &str = "8.11.2.101";

/// Hardcoded Upload SDK (`bnusdk.dll`) version string.
///
/// Ref: `bnusdk.dll @ 0x18029d5e0`.
pub const DEFAULT_SDK_VER: &str = "1.2.1.212";

/// Hardcoded P2SP download kernel (`kernel.dll`) version string.
///
/// Ref: `kernel.dll @ 0x1807e3a80`.
pub const DEFAULT_KERNEL_VER: &str = "3.0.20.234";

/// Baidu Netdisk service host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Host {
    /// Primary Netdisk API (`https://pan.baidu.com`).
    Pan,
    /// PCS transfer host (`https://d.pcs.baidu.com`).
    Pcs,
    /// Thumbnail CDN (`https://pcsdata.baidu.com`).
    PcsData,
    /// Baidu Passport auth (`https://passport.baidu.com`).
    Passport,
}

impl Host {
    /// Base URL without trailing slash.
    pub const fn base_url(self) -> &'static str {
        match self {
            Self::Pan => "https://pan.baidu.com",
            Self::Pcs => "https://d.pcs.baidu.com",
            Self::PcsData => "https://pcsdata.baidu.com",
            Self::Passport => "https://passport.baidu.com",
        }
    }
}

/// Request-signing mechanism automatically attached by a [`TransportProfile`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SigningScheme {
    /// No automatic query suffix (Passport QR/login endpoints, or self-signed endpoints).
    None,
    /// Unsigned desktop `pan.baidu.com` common suffix (`clienttype`, `channel`, `version`,
    /// `devuid`, `win64`, `vip`, `vip_level`, `logid`) emitted before `sign_key` exists
    /// (`browserengine.dll @ 0x1805c39a0`).
    PanDesktopCommon,
    /// Desktop `pan.baidu.com` common suffix (`clienttype`, `channel`, `version`, `devuid`,
    /// `win64`, `rand`, `time`, `rand2`, `vip`, `vip_level`, `logid`).
    PanDesktopRand2,
    /// Upload SDK (`bnusdk.dll`) common suffix (`app_id=250528` if absent, `clienttype`,
    /// `version`, `devuid`, `channel`, `rand`, `time`, `rand2`, `vip`, `logid`; omits `win64`
    /// and `vip_level`; `bnusdk.dll @ 0x18028fe30, 0x18028ac20`).
    BnusdkRand2,
    /// PCS kernel query suffix (`clienttype`, `version=3.0.20.234`, `time`, optional
    /// `rand=<kernel_rand>`, `devuid`, optional `ndut_fmt`, `channel=0`, `version_app`, plus
    /// sorted query keys and `psign`).
    PcsKernelRand,
}

/// Subsystem transport profile declaring host, `User-Agent`, cookies, and automatic signing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TransportProfile {
    /// `https://pan.baidu.com` with Desktop UA, `BDUSS` + `STOKEN` cookies, and `rand`/`rand2` suffix.
    PanDesktop,
    /// `https://pan.baidu.com` with Desktop UA, `BDUSS` + `STOKEN` cookies, and the unsigned
    /// desktop common suffix (`clienttype`, `channel`, `version`, `devuid`, `win64`, `vip`,
    /// `vip_level`, `logid`) without `rand`/`rand2` (used during initial post-login bootstrap
    /// before `uk` and `sign_key` are obtained; `browserengine.dll @ 0x1805c39a0`).
    PanBootstrap,
    /// `https://pan.baidu.com` with `bnusdk` Upload SDK UA and `rand`/`rand2` suffix.
    BnusdkPan,
    /// `https://d.pcs.baidu.com` with `bnusdk` Upload SDK UA, `BDUSS`+`STOKEN` cookies, and
    /// `BnusdkRand2` signing (`locateupload`, `superfile2`).
    BnusdkPcs,
    /// `https://d.pcs.baidu.com` with P2SP kernel UA, `BDUSS` cookie, and `kernel_rand` suffix.
    PcsKernel,
    /// `https://passport.baidu.com` with `ie; windowsSdk` UA and no `pan.baidu.com` suffix.
    Passport,
    /// `https://pan.baidu.com/rest/2.0/dss/*` push/command endpoints (`appid=1981342` + `rand`/`rand2` suffix).
    DssPush,
    /// Auxiliary or third-party-domain Baidu service (`openapi.baidu.com`, `sofire.baidu.com`,
    /// `httpsdns.baidu.com`, `upl.baidu.com`, P2P POP/telemetry hosts) with no Netdisk cookies and
    /// no `pan.baidu.com` signing suffix; endpoints declare their exact host via `host_override`.
    External,
}

impl TransportProfile {
    /// Target host for this profile.
    pub const fn host(self) -> Host {
        match self {
            Self::PanDesktop
            | Self::PanBootstrap
            | Self::BnusdkPan
            | Self::DssPush
            | Self::External => Host::Pan,
            Self::BnusdkPcs | Self::PcsKernel => Host::Pcs,
            Self::Passport => Host::Passport,
        }
    }

    /// Automatic query signing scheme for this profile.
    pub const fn signing_scheme(self) -> SigningScheme {
        match self {
            Self::PanDesktop | Self::DssPush => SigningScheme::PanDesktopRand2,
            Self::BnusdkPan | Self::BnusdkPcs => SigningScheme::BnusdkRand2,
            Self::PanBootstrap => SigningScheme::PanDesktopCommon,
            Self::PcsKernel => SigningScheme::PcsKernelRand,
            Self::Passport | Self::External => SigningScheme::None,
        }
    }

    /// Whether this profile attaches `Cookie: BDUSS=...;STOKEN=...`.
    pub const fn sends_netdisk_cookies(self) -> bool {
        !matches!(self, Self::Passport | Self::External)
    }

    /// Build the exact `User-Agent` header for this profile.
    ///
    /// Ref: `core.asar @ 78886361`, `browserengine.dll @ 0x1805f7eb0`, `bnusdk.dll @ 0x1802a79d0`,
    /// `kernel.dll @ 0x180d304c0`, `logonbd.dll @ 0x180492dc0`.
    pub fn user_agent(self, cfg: &ClientConfig) -> String {
        match self {
            Self::PanDesktop | Self::PanBootstrap | Self::DssPush | Self::External => format!(
                "netdisk;{};PC;PC-{};{};{}",
                cfg.app_ver,
                cfg.platform,
                cfg.os_ver,
                cfg.product_tag()
            ),
            Self::BnusdkPan | Self::BnusdkPcs => format!(
                "bnusdk;{};PC;PC-{};{};bnusdk",
                cfg.sdk_ver, cfg.platform, cfg.os_ver
            ),
            Self::PcsKernel => format!(
                "netdisk;P2SP;{};netdisk;{};PC;PC-{};{};{}",
                cfg.kernel_ver,
                cfg.app_ver,
                cfg.platform,
                cfg.os_ver,
                cfg.product_tag()
            ),
            Self::Passport => "ie; windowsSdk".to_owned(),
        }
    }
}

/// Immutable desktop client identity and transfer configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientConfig {
    /// Client version string (default `"8.11.2.101"`).
    pub app_ver: String,
    /// Upload SDK version string (default `"1.2.1.212"`).
    pub sdk_ver: String,
    /// P2SP kernel version string (default `"3.0.20.234"`).
    pub kernel_ver: String,
    /// Desktop OS platform identifier embedded in `channel` and `User-Agent` (`core.asar @ 78885400`).
    pub platform: Platform,
    /// Numeric OS version string embedded in `channel` and `User-Agent` (`core.asar @ 78886350`).
    pub os_ver: String,
    /// Distribution channel suffix embedded in `channel` query parameter (`core.asar @ 78886060`).
    pub channel_id: String,
    /// 64-bit Windows flag (`win64=1`).
    pub win64: bool,
    /// Persisted hardware+GUID device identifier sent in every signed query and mixed into
    /// `rand`/`rand2`/`kernel_rand`.
    pub devuid: DevUid,
    /// HTTPS flag for PCS locate responses (`ehps=0` by default).
    pub ehps: u8,
    /// Request transit-encrypted CDN URLs (`eck=1` requires [`crate::transit::TransitDecryptor`],
    /// `0` requests plaintext).
    pub eck: u8,
    /// Optional PCS kernel query parameter appended only when non-empty (`kernel.dll @ 0x1807e3a80`).
    pub ndut_fmt: Option<String>,
}

impl ClientConfig {
    /// Construct a default Windows x64 `v8.11.2.101` client configuration for a given [`DevUid`].
    pub fn windows_default(devuid: DevUid) -> Self {
        let platform = Platform::Windows;
        Self {
            app_ver: DEFAULT_APP_VER.to_owned(),
            sdk_ver: DEFAULT_SDK_VER.to_owned(),
            kernel_ver: DEFAULT_KERNEL_VER.to_owned(),
            platform,
            os_ver: "10.0.22631".to_owned(),
            channel_id: platform.default_channel_id().to_owned(),
            win64: true,
            devuid,
            ehps: 0,
            eck: 0,
            ndut_fmt: None,
        }
    }

    /// Numeric `clienttype` corresponding to `self.platform`.
    pub const fn client_type(&self) -> ClientType {
        self.platform.client_type()
    }

    /// Product tag suffix embedded in `User-Agent` headers (`WindowsBaiduYunGuanJia` on Windows,
    /// `UniBaiduYunGuanJia` on macOS/Linux).
    pub const fn product_tag(&self) -> &'static str {
        self.platform.product_tag()
    }

    /// Composite `channel` query value (`"{platform}_{os_ver}_Uniyunguanjia_netdisk_{channel_id}"`).
    ///
    /// Ref: `core.asar @ 78886644`.
    pub fn channel(&self) -> String {
        format!(
            "{}_{}_Uniyunguanjia_netdisk_{}",
            self.platform, self.os_ver, self.channel_id
        )
    }
}
