//! Pluggable session storage and random device identity generation.

use crate::error::{Error, Result};
use async_trait::async_trait;
use bdnd_core::crypto::{DevUid, PcGuid};
use bdnd_core::types::Platform;
use bdnd_core::{ClientConfig, DssDeviceCredentials, SessionState};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tokio::sync::Mutex;

/// Persisted client configuration, authenticated session state, and optional DSS credentials.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredProfile {
    /// Device identity and transport configuration.
    pub client_config: ClientConfig,
    /// Authenticated Netdisk session, if logged in.
    #[serde(default)]
    pub session: Option<SessionState>,
    /// Optional DSS push device registration credentials.
    #[serde(default)]
    pub dss: Option<DssDeviceCredentials>,
}

/// Generate a fresh random [`DevUid`] for `platform` using OS CSPRNG entropy.
pub fn generate_random_devuid(platform: Platform) -> Result<DevUid> {
    let mut pc_bytes = [0u8; 16];
    let mut mac_bytes = [0u8; 6];
    let mut vol_bytes = [0u8; 4];
    getrandom::getrandom(&mut pc_bytes)
        .map_err(|e| Error::Config(format!("failed to generate pc_code entropy: {e}")))?;
    getrandom::getrandom(&mut mac_bytes)
        .map_err(|e| Error::Config(format!("failed to generate MAC entropy: {e}")))?;
    getrandom::getrandom(&mut vol_bytes)
        .map_err(|e| Error::Config(format!("failed to generate volume entropy: {e}")))?;

    let pc_code = hex::encode_upper(pc_bytes);
    let guid = PcGuid {
        cpu: "0".to_owned(),
        disk: "0".to_owned(),
        mac: hex::encode_upper(mac_bytes),
        vol: hex::encode_upper(vol_bytes),
    };
    let devuid = DevUid::generate(&pc_code, &guid)?;
    let _ = platform;
    Ok(devuid)
}

/// Pluggable persistence backend for [`StoredProfile`].
#[async_trait]
pub trait SessionStore: Send + Sync {
    /// Load a previously stored profile, or `Ok(None)` if none exists yet.
    async fn load(&self) -> Result<Option<StoredProfile>>;

    /// Persist `profile`.
    async fn save(&self, profile: &StoredProfile) -> Result<()>;

    /// Delete any stored profile.
    async fn clear(&self) -> Result<()>;
}

/// In-memory [`SessionStore`] (useful for ephemeral clients and tests).
#[derive(Debug, Default)]
pub struct MemorySessionStore {
    inner: Mutex<Option<StoredProfile>>,
}

impl MemorySessionStore {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl SessionStore for MemorySessionStore {
    async fn load(&self) -> Result<Option<StoredProfile>> {
        Ok(self.inner.lock().await.clone())
    }

    async fn save(&self, profile: &StoredProfile) -> Result<()> {
        *self.inner.lock().await = Some(profile.clone());
        Ok(())
    }

    async fn clear(&self) -> Result<()> {
        *self.inner.lock().await = None;
        Ok(())
    }
}

/// JSON file [`SessionStore`] with atomic writes and restrictive Unix permissions (`0o600`).
#[derive(Debug, Clone)]
pub struct JsonFileSessionStore {
    path: PathBuf,
}

impl JsonFileSessionStore {
    /// Store session data at `path`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Default OS-appropriate session path (`<config_dir>/bdnd/session.json`).
    pub fn default_path() -> Result<PathBuf> {
        let base = dirs::config_dir()
            .ok_or_else(|| Error::SessionStore("could not locate user config directory".into()))?;
        Ok(base.join("bdnd").join("session.json"))
    }

    /// Path to the JSON session file.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[async_trait]
impl SessionStore for JsonFileSessionStore {
    async fn load(&self) -> Result<Option<StoredProfile>> {
        match tokio::fs::read(&self.path).await {
            Ok(bytes) => {
                let profile: StoredProfile = serde_json::from_slice(&bytes).map_err(|e| {
                    Error::SessionStore(format!("failed to parse {}: {e}", self.path.display()))
                })?;
                Ok(Some(profile))
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(Error::Io(err)),
        }
    }

    async fn save(&self, profile: &StoredProfile) -> Result<()> {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            tokio::fs::create_dir_all(parent).await?;
        }
        let json = serde_json::to_vec_pretty(profile)
            .map_err(|e| Error::SessionStore(format!("failed to serialize session: {e}")))?;
        let tmp_path = self.path.with_extension("json.tmp");
        tokio::fs::write(&tmp_path, &json).await?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let perms = std::fs::Permissions::from_mode(0o600);
            std::fs::set_permissions(&tmp_path, perms)?;
        }
        tokio::fs::rename(&tmp_path, &self.path).await?;
        Ok(())
    }

    async fn clear(&self) -> Result<()> {
        match tokio::fs::remove_file(&self.path).await {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(Error::Io(err)),
        }
    }
}
