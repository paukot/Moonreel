// SPDX-License-Identifier: GPL-3.0-or-later

//! Optional two-way anime list synchronization with AniList and MyAnimeList
//! (docs/08-metadata-and-trackers.md, Trackers).

pub mod anilist;
pub mod mal;
pub mod orchestrator;
pub mod secrets;
pub mod sync;

use async_trait::async_trait;
use moonreel_common::error::CommandError;
use moonreel_common::ids::{AnilistId, MalId};
use moonreel_storage::{LibraryStatus, TrackerAccount, TrackerKind};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Errors raised by tracker OAuth flows and sync operations (docs/08, Tracker errors).
#[derive(Debug, thiserror::Error)]
pub enum TrackerError {
    #[error("tracker authentication expired or invalid: {0}")]
    AuthExpired(String),
    #[error("tracker OAuth client ID was revoked: {0}")]
    ClientRevoked(String),
    #[error("tracker rate limit hit (retry after {retry_after_s:?}s)")]
    RateLimited { retry_after_s: Option<u64> },
    #[error("tracker network error: {0}")]
    Network(String),
    #[error("show has no matching media ID on this tracker")]
    NotOnService,
    #[error("tracker rejected the update: {0}")]
    Rejected(String),
    #[error("tracker configuration missing: {0}")]
    NotConfigured(String),
    #[error("secret storage error: {0}")]
    SecretStore(String),
    #[error(transparent)]
    Storage(#[from] moonreel_storage::StorageError),
}

impl From<TrackerError> for CommandError {
    fn from(error: TrackerError) -> Self {
        match error {
            TrackerError::AuthExpired(detail) => {
                CommandError::new("tracker.auth_expired").with_detail(detail)
            }
            TrackerError::ClientRevoked(detail) => {
                CommandError::new("tracker.client_revoked").with_detail(detail)
            }
            TrackerError::RateLimited { retry_after_s } => {
                let mut err = CommandError::new("tracker.rate_limited").retryable();
                if let Some(secs) = retry_after_s {
                    err = err.with_param("seconds", secs.to_string());
                }
                err
            }
            TrackerError::Network(detail) => CommandError::new("tracker.network")
                .retryable()
                .with_detail(detail),
            TrackerError::NotOnService => CommandError::new("tracker.not_on_service"),
            TrackerError::Rejected(detail) => {
                CommandError::new("tracker.rejected").with_detail(detail)
            }
            TrackerError::NotConfigured(detail) => {
                CommandError::new("tracker.rejected").with_detail(detail)
            }
            TrackerError::SecretStore(detail) => CommandError::internal(detail),
            TrackerError::Storage(err) => err.into(),
        }
    }
}

/// Information returned to the frontend to initiate an OAuth browser login.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LoginStart {
    pub tracker: TrackerKind,
    pub authorize_url: String,
    pub redirect_uri: String,
    pub state: String,
    /// Present for PKCE `plain` flows (MyAnimeList).
    pub code_verifier: Option<String>,
}

/// Payload submitted by the user (or deep-link callback) to finish sign-in.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LoginPayload {
    /// AniList implicit-grant bearer token pasted or extracted from `#access_token=...`.
    Token { access_token: String },
    /// MyAnimeList PKCE authorization code from `?code=...&state=...`.
    Code {
        code: String,
        code_verifier: String,
        client_id: Option<String>,
    },
}

/// Normalized list entry fetched from a remote tracker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteEntry {
    pub media_id: String,
    pub entry_id: Option<String>,
    pub anilist_id: Option<AnilistId>,
    pub mal_id: Option<MalId>,
    pub status: LibraryStatus,
    pub progress: u32,
    /// Moonreel's 0..=100 scale (`None` = unscored).
    pub score: Option<u8>,
    pub started_on: Option<String>,
    pub finished_on: Option<String>,
    pub rewatches: u32,
    pub rewatching: bool,
    pub updated_at: Option<i64>,
}

/// Patch pushed to a remote tracker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryPatch {
    pub status: LibraryStatus,
    pub progress: u32,
    pub score: Option<u8>,
    pub started_on: Option<String>,
    pub finished_on: Option<String>,
    pub rewatches: u32,
    pub rewatching: bool,
}

/// Summary returned after a manual or scheduled sync run.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SyncReport {
    pub tracker: Option<TrackerKind>,
    pub pulled: u32,
    pub pushed: u32,
    pub merged: u32,
    pub conflicts: u32,
}

/// Choice made by the user when resolving a `sync_conflicts` entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ConflictChoice {
    Local,
    Remote,
}

/// Unified tracker client contract (docs/08-metadata-and-trackers.md, The interface).
#[async_trait]
pub trait Tracker: Send + Sync {
    fn id(&self) -> TrackerKind;

    fn begin_login(&self, client_id_override: Option<&str>) -> Result<LoginStart, TrackerError>;

    async fn finish_login(
        &self,
        payload: LoginPayload,
        client_id_override: Option<&str>,
    ) -> Result<TrackerAccount, TrackerError>;

    async fn fetch_list(&self, account: &TrackerAccount) -> Result<Vec<RemoteEntry>, TrackerError>;

    async fn upsert(
        &self,
        account: &TrackerAccount,
        media_id: &str,
        patch: &EntryPatch,
    ) -> Result<RemoteEntry, TrackerError>;

    async fn delete(
        &self,
        account: &TrackerAccount,
        media_id: &str,
        entry_id: Option<&str>,
    ) -> Result<(), TrackerError>;
}
