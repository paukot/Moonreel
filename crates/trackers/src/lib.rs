// SPDX-License-Identifier: GPL-3.0-or-later

//! Optional two-way anime list synchronization with AniList and MyAnimeList
//! (docs/08-metadata-and-trackers.md, Trackers).

pub mod anilist;
mod line;
pub mod mal;
pub mod orchestrator;
pub mod outbox;
pub mod pending;
pub mod secrets;
pub mod service;
pub mod sync;

pub use line::Line;

use std::collections::HashMap;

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
    #[error("the sign-in answer matches no sign-in that this app started")]
    AuthStateMismatch,
    #[error("secret storage error: {0}")]
    SecretStore(String),
    #[error(transparent)]
    Storage(#[from] moonreel_storage::StorageError),
}

impl From<TrackerError> for CommandError {
    fn from(error: TrackerError) -> Self {
        Self::from(&error)
    }
}

impl From<&TrackerError> for CommandError {
    fn from(error: &TrackerError) -> Self {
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
            TrackerError::AuthStateMismatch => CommandError::new("tracker.auth_state_mismatch"),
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
    /// Present for PKCE `plain` flows (MyAnimeList). It stays in the host
    /// ([`pending::PendingLogins`]): the page never sees it.
    #[serde(skip)]
    pub code_verifier: Option<String>,
}

/// Payload submitted by the user (or deep-link callback) to finish sign-in.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LoginPayload {
    /// AniList implicit-grant bearer token pasted or extracted from `#access_token=...`.
    Token {
        access_token: String,
        /// The `state` of the answer. None when the token was typed in by hand.
        state: Option<String>,
    },
    /// MyAnimeList PKCE authorization code from `?code=...&state=...`.
    Code {
        code: String,
        /// The `state` of the answer. None when the code was typed in by hand.
        state: Option<String>,
        /// Filled in by the host from the sign-in it started, never by the page.
        #[serde(skip)]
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
    /// None when the service did not say: MyAnimeList leaves the count out of its lists.
    pub rewatches: Option<u32>,
    pub rewatching: bool,
    pub updated_at: Option<i64>,
}

/// What a push does with one field of an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Change<T> {
    /// The field is left out of the request, so the service keeps what it has.
    #[default]
    Keep,
    Set(T),
}

/// Patch pushed to a remote tracker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryPatch {
    pub status: LibraryStatus,
    pub progress: u32,
    /// `Set(None)` takes the score away.
    pub score: Change<Option<u8>>,
    pub started_on: Option<String>,
    pub finished_on: Option<String>,
    pub rewatches: Change<u32>,
    /// The entry is being rewatched on the service and stays so. Moonreel keeps no such
    /// state of its own, so a push neither starts nor ends a rewatch.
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
    /// Entries of the tracker that AniList has no show for. They are left as they are.
    pub unmatched: u32,
}

/// Choice made by the user when resolving a `sync_conflicts` entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ConflictChoice {
    Local,
    Remote,
}

/// Finds the AniList IDs of shows that are known only by their MyAnimeList ID. The host
/// answers through the catalog, so that the requests share its limiter.
#[async_trait]
pub trait MalIdLookup: Send + Sync {
    /// An ID that AniList has no show for is missing from the answer.
    async fn anilist_ids(
        &self,
        mal_ids: &[MalId],
    ) -> Result<HashMap<MalId, AnilistId>, TrackerError>;
}

/// Takes over what a page of the newest changes has from `since` on. False once an older one
/// came: the rest of the list is known.
pub(crate) fn take_changes(
    into: &mut Vec<RemoteEntry>,
    page: impl Iterator<Item = RemoteEntry>,
    since: i64,
) -> bool {
    for entry in page {
        if entry.updated_at.is_some_and(|at| at < since) {
            return false;
        }
        into.push(entry);
    }
    true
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

    /// The entries that were changed on the tracker at `since` or later, in the tracker's own
    /// time. An entry that was deleted there is not among them.
    async fn fetch_changes(
        &self,
        account: &TrackerAccount,
        since: i64,
    ) -> Result<Vec<RemoteEntry>, TrackerError>;

    /// The user's entry for one show, or None when the list has none.
    async fn fetch_entry(
        &self,
        account: &TrackerAccount,
        media_id: &str,
    ) -> Result<Option<RemoteEntry>, TrackerError>;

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
