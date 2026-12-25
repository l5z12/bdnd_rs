//! TOML configuration file and CLI override layering (`flags > env > TOML > defaults`).

use crate::cli::Cli;
use crate::ui::theme::parse_byte_size;
use bdnd::policy::ExponentialBackoff;
use bdnd::{
    Bdnd, BdndBuilder, JsonFileCheckpointer, JsonFileSessionStore, Result, TracingInterceptor,
    TransferDefaults,
};
use bdnd_core::crypto::DevUid;
use bdnd_core::types::Platform;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Serializable TOML configuration for `bdnd` (`~/.config/bdnd/config.toml`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CliConfig {
    /// Override path to `session.json`.
    #[serde(default)]
    pub session_path: Option<PathBuf>,
    /// Override directory for resumable transfer checkpoints.
    #[serde(default)]
    pub checkpoint_dir: Option<PathBuf>,
    /// Default desktop platform (`windows`, `mac`, `linux`).
    #[serde(default)]
    pub platform: Option<String>,
    /// Persistent device identifier (`BDIMXV2-O_...`).
    #[serde(default)]
    pub devuid: Option<String>,
    /// Numeric OS version string embedded in `channel` and `User-Agent`.
    #[serde(default)]
    pub os_ver: Option<String>,
    /// Installer distribution channel ID.
    #[serde(default)]
    pub channel_id: Option<String>,
    /// 64-bit Windows flag (`win64`).
    #[serde(default)]
    pub win64: Option<bool>,
    /// HTTP/HTTPS/SOCKS proxy URL.
    #[serde(default)]
    pub proxy: Option<String>,
    /// Request timeout in seconds.
    #[serde(default)]
    pub timeout_secs: Option<u64>,
    /// Maximum retry attempts for transient failures.
    #[serde(default)]
    pub max_retries: Option<u32>,
    /// Request rate limit (requests per second).
    #[serde(default)]
    pub rate_limit_rps: Option<f64>,
    /// Transfer bandwidth limit (e.g. `"10M"`, `"512K"`).
    #[serde(default)]
    pub bandwidth_limit: Option<String>,
    /// Request transit-encrypted CDN URLs (`0` plaintext, `1` encrypted).
    #[serde(default)]
    pub eck: Option<u8>,
    /// Default HTTPS flag for PCS locate requests (`0` or `1`).
    #[serde(default)]
    pub ehps: Option<u8>,
    /// Concurrent chunk upload workers.
    #[serde(default)]
    pub upload_concurrency: Option<usize>,
    /// Concurrent range download workers.
    #[serde(default)]
    pub download_concurrency: Option<usize>,
    /// Optional PCS kernel `ndut_fmt` parameter.
    #[serde(default)]
    pub ndut_fmt: Option<String>,
    /// Override desktop client version string.
    #[serde(default)]
    pub app_ver: Option<String>,
    /// Override upload SDK version string.
    #[serde(default)]
    pub sdk_ver: Option<String>,
    /// Override P2SP kernel version string.
    #[serde(default)]
    pub kernel_ver: Option<String>,
}

impl CliConfig {
    /// Default OS config file path (`<config_dir>/bdnd/config.toml`).
    pub fn default_path() -> Result<PathBuf> {
        let base = dirs::config_dir()
            .ok_or_else(|| bdnd::Error::Config("could not locate user config directory".into()))?;
        Ok(base.join("bdnd").join("config.toml"))
    }

    /// Default OS checkpoint directory (`<cache_dir>/bdnd/checkpoints`).
    pub fn default_checkpoint_dir() -> Option<PathBuf> {
        dirs::cache_dir().map(|b| b.join("bdnd").join("checkpoints"))
    }

    /// Detect the current host OS as a Netdisk desktop [`Platform`].
    pub fn detect_host_platform() -> Platform {
        if cfg!(target_os = "macos") {
            Platform::Mac
        } else if cfg!(target_os = "linux") {
            Platform::Linux
        } else {
            Platform::Windows
        }
    }

    /// Default OS version string for a given desktop [`Platform`].
    pub const fn default_os_ver(platform: Platform) -> &'static str {
        match platform {
            Platform::Windows => "10.0.22631",
            Platform::Mac => "14.6.1",
            Platform::Linux
            | Platform::LinuxAarch64
            | Platform::LinuxLoong64
            | Platform::LinuxMips64el => "6.8.0",
        }
    }

    /// Load config from `path`, returning defaults if the file does not exist.
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).map_err(|e| {
                bdnd::Error::Config(format!("failed to parse {}: {e}", path.display()))
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(bdnd::Error::Io(e)),
        }
    }

    /// Save config as TOML to `path`.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let text = toml::to_string_pretty(self)
            .map_err(|e| bdnd::Error::Config(format!("failed to serialize config: {e}")))?;
        std::fs::write(path, text)?;
        Ok(())
    }

    /// Merge CLI overrides onto this config (`flags > env > TOML > defaults`).
    pub fn merge_cli(&mut self, cli: &Cli) {
        if let Some(ref s) = cli.session {
            self.session_path = Some(s.clone());
        }
        if let Some(ref p) = cli.platform {
            self.platform = Some(p.clone());
        }
        if let Some(ref p) = cli.proxy {
            self.proxy = Some(p.clone());
        }
        if let Some(t) = cli.timeout {
            self.timeout_secs = Some(t);
        }
        if let Some(r) = cli.max_retries {
            self.max_retries = Some(r);
        }
        if let Some(rps) = cli.rate_limit {
            self.rate_limit_rps = Some(rps);
        }
        if let Some(ref bw) = cli.bandwidth_limit {
            self.bandwidth_limit = Some(bw.clone());
        }
        if let Some(e) = cli.eck {
            self.eck = Some(e);
        }
    }

    /// Build a configured [`BdndBuilder`] from this merged config.
    pub fn to_builder(&self, verbose: bool) -> Result<BdndBuilder> {
        let session_path = match self.session_path {
            Some(ref p) => p.clone(),
            None => JsonFileSessionStore::default_path()?,
        };
        let mut builder = Bdnd::builder().session_store(JsonFileSessionStore::new(session_path));

        if let Some(ref plat_str) = self.platform {
            builder = builder.platform(parse_platform(plat_str)?);
        }
        if let Some(ref devuid) = self.devuid {
            builder = builder.devuid(DevUid::from_raw(devuid.clone()));
        }
        if let Some(ref os_ver) = self.os_ver {
            builder = builder.os_ver(os_ver.clone());
        }
        if let Some(ref ch) = self.channel_id {
            builder = builder.channel_id(ch.clone());
        }
        if let Some(win64) = self.win64 {
            builder = builder.win64(win64);
        }
        if let Some(ref proxy) = self.proxy {
            builder = builder.proxy(proxy.clone());
        }
        if let Some(secs) = self.timeout_secs {
            builder = builder.timeout(Duration::from_secs(secs));
        }
        if let Some(max_retries) = self.max_retries {
            builder = builder.retry_policy(ExponentialBackoff::new(max_retries.saturating_add(1)));
        }
        if let Some(rps) = self.rate_limit_rps
            && rps > 0.0
        {
            builder = builder.max_requests_per_sec(rps);
        }
        if let Some(ref bw) = self.bandwidth_limit {
            let bps = parse_byte_size(bw)
                .map_err(|e| bdnd::Error::Config(format!("invalid bandwidth limit `{bw}`: {e}")))?;
            builder = builder.max_bytes_per_sec(bps);
        }
        if let Some(eck) = self.eck {
            builder = builder.eck(eck);
        }
        if let Some(ehps) = self.ehps {
            builder = builder.ehps(ehps);
        }
        if let Some(ref ndut) = self.ndut_fmt {
            builder = builder.ndut_fmt(ndut.clone());
        }
        if let Some(ref ver) = self.app_ver {
            builder = builder.app_ver(ver.clone());
        }
        if let Some(ref ver) = self.sdk_ver {
            builder = builder.sdk_ver(ver.clone());
        }
        if let Some(ref ver) = self.kernel_ver {
            builder = builder.kernel_ver(ver.clone());
        }

        let mut defaults = TransferDefaults::default();
        if let Some(c) = self.upload_concurrency {
            defaults.upload_concurrency = c.max(1);
        }
        if let Some(c) = self.download_concurrency {
            defaults.download_concurrency = c.max(1);
        }
        if let Some(eck) = self.eck {
            defaults.eck = eck;
        }
        builder = builder.transfer_defaults(defaults);

        let cp_dir = self
            .checkpoint_dir
            .clone()
            .or_else(Self::default_checkpoint_dir);
        if let Some(dir) = cp_dir {
            builder = builder.checkpointer(JsonFileCheckpointer::new(dir));
        }

        if verbose {
            builder = builder.interceptor(TracingInterceptor);
        }
        Ok(builder)
    }

    /// Resolve effective config file path.
    pub fn resolve_config_path(cli: &Cli) -> Result<PathBuf> {
        match cli.config {
            Some(ref p) => Ok(p.clone()),
            None => Self::default_path(),
        }
    }
}

/// Parse a platform string (`windows`, `mac`, `linux`).
pub fn parse_platform(raw: &str) -> Result<Platform> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "windows" | "win" => Ok(Platform::Windows),
        "mac" | "macos" | "darwin" => Ok(Platform::Mac),
        "linux" => Ok(Platform::Linux),
        other => Err(bdnd::Error::Config(format!(
            "unsupported platform `{other}` (expected windows, mac, or linux)"
        ))),
    }
}
