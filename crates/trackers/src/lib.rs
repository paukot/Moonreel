// SPDX-License-Identifier: GPL-3.0-or-later

//! Optional two-way anime list synchronization with AniList and MyAnimeList
//! (docs/08-metadata-and-trackers.md, Trackers).

pub mod account;
pub mod anilist;
mod anilist_account;
mod anilist_social;
pub mod identifiers;
mod kept;
mod line;
pub mod loopback;
pub mod mal;
pub mod mal_account;
pub mod orchestrator;
pub mod outbox;
pub mod secrets;
pub mod service;
pub mod sign_in;
pub mod sync;

pub use line::Line;

use std::collections::HashMap;

use async_trait::async_trait;
use moonreel_common::error::CommandError;
use moonreel_common::ids::{AnilistId, MalId};
use moonreel_storage::{AccountLook, EntryDetails, LibraryStatus, TrackerAccount, TrackerKind};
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
    #[error("the sign-in was refused in the browser")]
    SignInRefused,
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
            TrackerError::SignInRefused => CommandError::new("tracker.auth_cancelled"),
            TrackerError::SecretStore(detail) => CommandError::internal(detail),
            TrackerError::Storage(err) => err.into(),
        }
    }
}

/// A sign-in that was started: what the page opens, and what the host keeps for the answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LoginStart {
    pub tracker: TrackerKind,
    /// To be opened in the browser.
    pub authorize_url: String,
    /// The same with a page at its end that shows a token to copy, for a browser whose answer
    /// does not arrive. None where there is no such page.
    pub paste_url: Option<String>,
    #[serde(skip)]
    pub details: LoginDetails,
}

/// Stays in the host ([`sign_in::PendingLogins`]).
#[derive(Clone, PartialEq, Eq, Default)]
pub struct LoginDetails {
    pub state: String,
    pub client_id: String,
    /// Where the browser is to end.
    pub redirect_uri: String,
    /// Of a sign-in that comes back with a code (MyAnimeList).
    pub code_verifier: Option<String>,
}

// The verifier and the state must not get into a log.
impl std::fmt::Debug for LoginDetails {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoginDetails")
            .field("redirect_uri", &self.redirect_uri)
            .finish_non_exhaustive()
    }
}

/// The client to sign in as.
#[derive(Debug, Clone, Copy)]
pub struct Client<'a> {
    pub id: &'a str,
    /// One whose sign-in ends at a page that shows the token.
    pub paste_id: Option<&'a str>,
}

/// Normalized list entry fetched from a remote tracker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteEntry {
    pub media_id: String,
    pub entry_id: Option<String>,
    pub anilist_id: Option<AnilistId>,
    pub mal_id: Option<MalId>,
    pub status: LibraryStatus,
    pub progress: u32,
    /// Moonreel's 0..=100 scale (`None` = unscored).
    pub score: Option<u8>,
    #[serde(flatten)]
    pub details: EntryDetails,
    pub updated_at: Option<i64>,
}

/// A list as a tracker answers it, whole or in part.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RemoteList {
    pub entries: Vec<RemoteEntry>,
    /// What came along about the account.
    pub options: Option<ListOptions>,
}

/// How the user has set up their list on a tracker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListOptions {
    pub look: AccountLook,
    pub custom_lists: Vec<String>,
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
#[derive(Debug, Clone, PartialEq)]
pub struct EntryPatch {
    pub status: LibraryStatus,
    pub progress: u32,
    /// `Set(None)` takes the score away.
    pub score: Change<Option<u8>>,
    /// What is None stays as the service has it.
    pub details: EntryDetails,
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

/// What the two lists have before the first sync, in shows. A sync deletes none of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ListComparison {
    pub only_here: u32,
    pub only_there: u32,
    pub equal: u32,
    pub different: u32,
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

    /// `loopback` is the address of this computer that waits for the browser, where one does.
    fn begin_login(
        &self,
        client: Client<'_>,
        loopback: Option<&str>,
    ) -> Result<LoginStart, TrackerError>;

    /// `credential` is the token or the code that the browser came back with.
    async fn finish_login(
        &self,
        credential: String,
        login: &LoginDetails,
    ) -> Result<TrackerAccount, TrackerError>;

    async fn fetch_list(&self, account: &TrackerAccount) -> Result<RemoteList, TrackerError>;

    /// The entries that were changed on the tracker at `since` or later, in the tracker's own
    /// time. An entry that was deleted there is not among them.
    async fn fetch_changes(
        &self,
        account: &TrackerAccount,
        since: i64,
    ) -> Result<RemoteList, TrackerError>;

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

    /// Makes lists of these names beside the statuses. All that there are then are the answer.
    async fn add_custom_lists(
        &self,
        _account: &TrackerAccount,
        _names: &[String],
    ) -> Result<Vec<String>, TrackerError> {
        Err(TrackerError::NotOnService)
    }

    /// Deletes one. Its entries stay on the list.
    async fn delete_custom_list(
        &self,
        _account: &TrackerAccount,
        _name: &str,
    ) -> Result<(), TrackerError> {
        Err(TrackerError::NotOnService)
    }
}
