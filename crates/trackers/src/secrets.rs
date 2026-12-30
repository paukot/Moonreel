// SPDX-License-Identifier: GPL-3.0-or-later

//! Secret token storage for tracker OAuth tokens.
//!
//! Tokens are never written to SQLite, logs, or diagnostics bundles (docs/03, Security model).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use moonreel_storage::TrackerKind;
use serde::{Deserialize, Serialize};

use crate::TrackerError;

/// Access and optional refresh tokens for one connected tracker.
#[derive(Clone, Serialize, Deserialize)]
pub struct StoredTokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: Option<i64>,
    /// How long the access token is good for in all.
    #[serde(default)]
    pub lasts_s: Option<i64>,
}

impl std::fmt::Debug for StoredTokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoredTokens")
            .field("access_token", &"<redacted>")
            .field("has_refresh_token", &self.refresh_token.is_some())
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

/// Seam for storing OAuth tokens (keychain, mode-0600 file fallback, or in-memory test store).
pub trait TokenStore: Send + Sync {
    fn get(&self, tracker: TrackerKind) -> Result<Option<StoredTokens>, TrackerError>;
    fn set(&self, tracker: TrackerKind, tokens: &StoredTokens) -> Result<(), TrackerError>;
    fn delete(&self, tracker: TrackerKind) -> Result<(), TrackerError>;
}

/// In-memory token store for offline unit tests.
#[derive(Default)]
pub struct MemoryTokenStore {
    inner: Mutex<HashMap<TrackerKind, StoredTokens>>,
}

impl TokenStore for MemoryTokenStore {
    fn get(&self, tracker: TrackerKind) -> Result<Option<StoredTokens>, TrackerError> {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(guard.get(&tracker).cloned())
    }

    fn set(&self, tracker: TrackerKind, tokens: &StoredTokens) -> Result<(), TrackerError> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.insert(tracker, tokens.clone());
        Ok(())
    }

    fn delete(&self, tracker: TrackerKind) -> Result<(), TrackerError> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.remove(&tracker);
        Ok(())
    }
}

/// File-backed token store restricted to owner read/write (`0600`) in the app data directory.
pub struct FileTokenStore {
    path: PathBuf,
    lock: Mutex<()>,
}

impl FileTokenStore {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            lock: Mutex::new(()),
        }
    }

    fn read_map(&self) -> Result<HashMap<String, StoredTokens>, TrackerError> {
        if !self.path.exists() {
            return Ok(HashMap::new());
        }
        let raw = std::fs::read_to_string(&self.path)
            .map_err(|err| TrackerError::SecretStore(format!("read tokens: {err}")))?;
        serde_json::from_str(&raw)
            .map_err(|err| TrackerError::SecretStore(format!("parse tokens: {err}")))
    }

    fn write_map(&self, map: &HashMap<String, StoredTokens>) -> Result<(), TrackerError> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| TrackerError::SecretStore(format!("create secret dir: {err}")))?;
        }
        let bytes = serde_json::to_vec_pretty(map)
            .map_err(|err| TrackerError::SecretStore(format!("serialize tokens: {err}")))?;
        write_private_file(&self.path, &bytes)
            .map_err(|err| TrackerError::SecretStore(format!("write tokens: {err}")))
    }
}

#[cfg(unix)]
fn write_private_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!("tmp.{}.{seq}", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&tmp)?;
    file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    file.write_all(bytes)?;
    file.sync_all()?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(not(unix))]
fn write_private_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::write(path, bytes)
}

impl TokenStore for FileTokenStore {
    fn get(&self, tracker: TrackerKind) -> Result<Option<StoredTokens>, TrackerError> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let map = self.read_map()?;
        Ok(map.get(tracker.as_str()).cloned())
    }

    fn set(&self, tracker: TrackerKind, tokens: &StoredTokens) -> Result<(), TrackerError> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut map = self.read_map()?;
        map.insert(tracker.as_str().to_string(), tokens.clone());
        self.write_map(&map)
    }

    fn delete(&self, tracker: TrackerKind) -> Result<(), TrackerError> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut map = self.read_map()?;
        map.remove(tracker.as_str());
        self.write_map(&map)
    }
}

/// OS Secret Service keychain token store with automatic fallback to `FileTokenStore` (`0600`)
/// when no Secret Service daemon is available (e.g. Steam Deck Gaming Mode or headless Linux).
/// Migrates fallback tokens back into the keychain automatically once it becomes reachable.
pub struct KeychainTokenStore {
    service: String,
    fallback: FileTokenStore,
}

impl KeychainTokenStore {
    pub fn new(service: impl Into<String>, fallback_path: PathBuf) -> Self {
        Self {
            service: service.into(),
            fallback: FileTokenStore::new(fallback_path),
        }
    }

    fn entry(&self, tracker: TrackerKind) -> Result<keyring::Entry, keyring::Error> {
        keyring::Entry::new(&self.service, tracker.as_str())
    }

    /// Leaves the token in the file while there is no keychain.
    fn move_to_keychain(&self, tracker: TrackerKind, tokens: &StoredTokens) {
        let Ok(json) = serde_json::to_string(tokens) else {
            return;
        };
        if self
            .entry(tracker)
            .and_then(|e| e.set_password(&json))
            .is_ok()
        {
            let _ = self.fallback.delete(tracker);
        }
    }
}

impl TokenStore for KeychainTokenStore {
    fn get(&self, tracker: TrackerKind) -> Result<Option<StoredTokens>, TrackerError> {
        // A token is in the file only when the keychain did not take it, so it is the newer one.
        match self.fallback.get(tracker) {
            Ok(Some(tokens)) => {
                self.move_to_keychain(tracker, &tokens);
                return Ok(Some(tokens));
            }
            Ok(None) => {}
            Err(error) => {
                tracing::warn!(?tracker, %error, "the file of the tokens is not readable")
            }
        }
        match self.entry(tracker).and_then(|e| e.get_password()) {
            Ok(raw) => serde_json::from_str(&raw)
                .map(Some)
                .map_err(|err| TrackerError::SecretStore(format!("parse keychain token: {err}"))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => {
                tracing::info!(?tracker, %err, "keychain unavailable");
                Ok(None)
            }
        }
    }

    fn set(&self, tracker: TrackerKind, tokens: &StoredTokens) -> Result<(), TrackerError> {
        let json = serde_json::to_string(tokens)
            .map_err(|err| TrackerError::SecretStore(format!("serialize token: {err}")))?;
        match self.entry(tracker).and_then(|e| e.set_password(&json)) {
            Ok(()) => {
                let _ = self.fallback.delete(tracker);
                Ok(())
            }
            Err(err) => {
                tracing::info!(tracker = ?tracker, %err, "keychain unavailable, writing 0600 fallback store");
                self.fallback.set(tracker, tokens)
            }
        }
    }

    fn delete(&self, tracker: TrackerKind) -> Result<(), TrackerError> {
        let gone = self.entry(tracker).and_then(|e| e.delete_credential());
        self.fallback.delete(tracker)?;
        match gone {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(TrackerError::SecretStore(format!("delete token: {err}"))),
        }
    }
}

/// Runs `TokenStore::get` on a blocking thread so keychain D-Bus / file I/O never stalls Tokio.
pub async fn get_tokens_async(
    store: &std::sync::Arc<dyn TokenStore>,
    tracker: TrackerKind,
) -> Result<Option<StoredTokens>, TrackerError> {
    let store = std::sync::Arc::clone(store);
    tokio::task::spawn_blocking(move || store.get(tracker))
        .await
        .map_err(|err| TrackerError::SecretStore(format!("token store task: {err}")))?
}

/// Runs `TokenStore::set` on a blocking thread so keychain D-Bus / file I/O never stalls Tokio.
pub async fn set_tokens_async(
    store: &std::sync::Arc<dyn TokenStore>,
    tracker: TrackerKind,
    tokens: StoredTokens,
) -> Result<(), TrackerError> {
    let store = std::sync::Arc::clone(store);
    tokio::task::spawn_blocking(move || store.set(tracker, &tokens))
        .await
        .map_err(|err| TrackerError::SecretStore(format!("token store task: {err}")))?
}

/// Runs `TokenStore::delete` on a blocking thread so keychain D-Bus / file I/O never stalls Tokio.
pub async fn delete_tokens_async(
    store: &std::sync::Arc<dyn TokenStore>,
    tracker: TrackerKind,
) -> Result<(), TrackerError> {
    let store = std::sync::Arc::clone(store);
    tokio::task::spawn_blocking(move || store.delete(tracker))
        .await
        .map_err(|err| TrackerError::SecretStore(format!("token store task: {err}")))?
}
