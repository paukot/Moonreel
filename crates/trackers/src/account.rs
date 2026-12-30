// SPDX-License-Identifier: GPL-3.0-or-later

//! What an AniList account holds beside its list, kept for a while so that a page that is opened
//! again asks nobody (docs/08-metadata-and-trackers.md, The AniList account).

use std::sync::Arc;

use moonreel_common::ids::AnilistId;
use moonreel_storage::{Database, FavouriteKind, TrackerKind, account_answers};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::TrackerError;
use crate::anilist::AnilistTracker;
pub use crate::anilist_account::{
    AnilistNews, AnilistNotice, AnilistProfile, FollowedEntry, NamedShow, ProfilePart,
    RecommendationVote, ShowOnAnilist, Vote,
};

const HOUR_S: i64 = 60 * 60;

pub struct AnilistAccount {
    client: Arc<AnilistTracker>,
    database: Database,
    /// The time in Unix seconds.
    now: Box<dyn Fn() -> i64 + Send + Sync>,
    /// Held while the favourites are read, so that nothing changes them meanwhile.
    favourites: tokio::sync::Mutex<()>,
}

fn key(of: &str) -> String {
    format!("{}{of}", account_answers(TrackerKind::Anilist))
}

impl AnilistAccount {
    pub fn new(
        client: Arc<AnilistTracker>,
        database: Database,
        now: Box<dyn Fn() -> i64 + Send + Sync>,
    ) -> Self {
        Self {
            client,
            database,
            now,
            favourites: tokio::sync::Mutex::default(),
        }
    }

    /// Who is signed in.
    async fn user(&self) -> Result<Option<String>, TrackerError> {
        let account = self.database.tracker_account_get(TrackerKind::Anilist);
        Ok(account.await?.map(|account| account.user_id))
    }

    /// What was answered within the hour, else what is answered now. When that cannot be had,
    /// the old answer is better than none.
    async fn kept<T: Serialize + DeserializeOwned>(
        &self,
        of: &str,
        ask: impl AsyncFnOnce() -> Result<T, TrackerError>,
    ) -> Result<T, TrackerError> {
        let key = key(of);
        let user = self.user().await?;
        let old: Option<(T, i64)> = self.database.answer(&key).await?;
        let now = (self.now)();
        match old {
            Some((old, at)) if (0..HOUR_S).contains(&(now - at)) => Ok(old),
            old => match ask().await {
                Ok(new) => {
                    // What was asked for one account must not stay for another.
                    if self.user().await? == user {
                        self.database.put_answer(&key, &new, now).await?;
                    }
                    Ok(new)
                }
                // Nobody is signed in any more.
                Err(error @ TrackerError::AuthExpired(_)) => Err(error),
                Err(error) => old.map(|(old, _)| old).ok_or(error),
            },
        }
    }

    pub async fn profile(&self) -> Result<AnilistProfile, TrackerError> {
        self.kept("profile", async || self.client.profile().await)
            .await
    }

    /// Copies the favourites, unless that was done within the hour. Whether it was done now.
    pub async fn refresh_favourites(&self) -> Result<bool, TrackerError> {
        const READ: &str = "favourites";
        let _turn = self.favourites.lock().await;
        let user = self.user().await?;
        if user.is_none() {
            return Ok(false);
        }
        let now = (self.now)();
        let last: Option<((), i64)> = self.database.answer(&key(READ)).await?;
        if last.is_some_and(|((), at)| (0..HOUR_S).contains(&(now - at))) {
            return Ok(false);
        }
        let all = self.client.favourites().await?;
        if self.user().await? != user {
            return Ok(false);
        }
        self.database.replace_favourites(&all).await?;
        self.database.put_answer(&key(READ), &(), now).await?;
        Ok(true)
    }

    /// AniList is asked first how it is there: it can only turn it round, and what is known here
    /// may be old.
    pub async fn set_favourite(
        &self,
        kind: FavouriteKind,
        id: u32,
        on: bool,
    ) -> Result<(), TrackerError> {
        let _turn = self.favourites.lock().await;
        let (is, one) = self.client.is_favourite(kind, id).await?;
        if is != on {
            self.client.toggle_favourite(kind, id).await?;
        }
        if on {
            self.database.add_favourite(&one).await?;
        } else {
            self.database.remove_favourite(kind, id).await?;
        }
        Ok(())
    }

    pub async fn show(&self, id: AnilistId) -> Result<ShowOnAnilist, TrackerError> {
        let of = format!("show:{}", id.0);
        self.kept(&of, async || self.client.of_show(id).await).await
    }

    /// Says whether one show is a good recommendation beside another.
    pub async fn recommend(
        &self,
        show: AnilistId,
        other: AnilistId,
        vote: Vote,
    ) -> Result<(), TrackerError> {
        self.client.recommend(show, other, vote).await?;
        let key = key(&format!("show:{}", show.0));
        let kept: Option<(ShowOnAnilist, i64)> = self.database.answer(&key).await?;
        if let Some((mut kept, at)) = kept {
            kept.votes.retain(|one| one.anilist_id != other);
            if vote != Vote::None {
                kept.votes.push(RecommendationVote {
                    anilist_id: other,
                    vote,
                });
            }
            self.database.put_answer(&key, &kept, at).await?;
        }
        Ok(())
    }

    /// The newest ones. They count as read from then on.
    pub async fn notifications(&self) -> Result<Vec<AnilistNotice>, TrackerError> {
        let all = self.client.notifications().await?;
        self.database
            .tracker_account_has_read(TrackerKind::Anilist)
            .await?;
        Ok(all)
    }
}
