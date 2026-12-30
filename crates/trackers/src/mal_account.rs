// SPDX-License-Identifier: GPL-3.0-or-later

//! What a MyAnimeList account adds beside its list, kept for a while
//! (docs/08-metadata-and-trackers.md, The MyAnimeList account).

use std::sync::Arc;

use moonreel_common::ids::{AnilistId, MalId};
use moonreel_storage::{Database, SUGGESTIONS, TrackerAccount, TrackerKind};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::kept::{HOUR_S, Kept};
use crate::mal::MalTracker;
use crate::{MalIdLookup, TrackerError};

/// MyAnimeList counts its scores and ranks anew once a day at most.
const NUMBERS_LAST_S: i64 = 7 * 24 * HOUR_S;
const SUGGESTIONS_LAST_S: i64 = 6 * HOUR_S;

/// The account with its numbers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MalProfile {
    pub name: String,
    pub shows: u32,
    pub episodes: u32,
    pub days: f64,
    /// Out of 10. 0 without a score.
    pub mean_score: f64,
    pub watching: u32,
    pub completed: u32,
    pub on_hold: u32,
    pub dropped: u32,
    pub planned: u32,
}

/// What the users of MyAnimeList think of a show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MalNumbers {
    pub mal_id: MalId,
    /// Out of 10. None while too few have scored it.
    pub mean: Option<f64>,
    pub rank: Option<u32>,
    pub popularity: Option<u32>,
    /// How many have it on their list.
    pub listed: Option<u32>,
    /// How many have scored it.
    pub scored: Option<u32>,
}

pub struct MalAccount {
    client: Arc<MalTracker>,
    lookup: Arc<dyn MalIdLookup>,
    kept: Kept,
    /// Held while the suggestions are read, so that they are not asked for twice.
    suggesting: tokio::sync::Mutex<()>,
}

impl MalAccount {
    pub fn new(
        client: Arc<MalTracker>,
        lookup: Arc<dyn MalIdLookup>,
        database: Database,
        now: Box<dyn Fn() -> i64 + Send + Sync>,
    ) -> Self {
        Self {
            client,
            lookup,
            kept: Kept {
                tracker: TrackerKind::Mal,
                database,
                now,
            },
            suggesting: tokio::sync::Mutex::default(),
        }
    }

    pub async fn profile(&self) -> Result<MalProfile, TrackerError> {
        let ask = async || self.client.profile(&self.account().await?).await;
        self.kept.or_ask("profile", HOUR_S, ask).await
    }

    /// Nothing for a show that MyAnimeList does not have.
    pub async fn show(&self, id: AnilistId) -> Result<Option<MalNumbers>, TrackerError> {
        let show = self.kept.database.show(id).await?;
        let Some(mal_id) = show.and_then(|show| show.data.mal_id) else {
            return Ok(None);
        };
        let ask = async || {
            let account = self.account().await?;
            self.client.numbers(&account, mal_id).await
        };
        let of = format!("show:{}", mal_id.0);
        self.kept.or_ask(&of, NUMBERS_LAST_S, ask).await
    }

    /// Reads what MyAnimeList suggests to the user, unless that was done a short while ago.
    /// Whether it was done now.
    pub async fn refresh_suggestions(&self) -> Result<bool, TrackerError> {
        let _turn = self.suggesting.lock().await;
        let database = &self.kept.database;
        let ask = async || {
            let suggested = self.client.suggestions(&self.account().await?).await?;
            let mut known = database.anilist_ids_by_mal_id().await?;
            let mut unknown = suggested.clone();
            unknown.retain(|id| !known.contains_key(id));
            if !unknown.is_empty() {
                known.extend(self.lookup.anilist_ids(&unknown).await?);
            }
            let shows = suggested.iter().filter_map(|id| known.get(id).copied());
            Ok(shows.collect::<Vec<AnilistId>>())
        };
        let keep = async |shows, now| {
            let key = self.kept.key(SUGGESTIONS);
            Ok(database.put_answer(&key, &shows, now).await?)
        };
        self.kept
            .refresh(SUGGESTIONS, SUGGESTIONS_LAST_S, ask, keep)
            .await
    }

    async fn account(&self) -> Result<TrackerAccount, TrackerError> {
        let account = self.kept.database.tracker_account_get(TrackerKind::Mal);
        account
            .await?
            .ok_or_else(|| TrackerError::AuthExpired("not signed in to MyAnimeList".into()))
    }
}
