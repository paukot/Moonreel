// SPDX-License-Identifier: GPL-3.0-or-later

//! What an AniList account holds beside its list, kept for a while so that a page that is opened
//! again asks nobody (docs/08-metadata-and-trackers.md, The AniList account).

use std::sync::Arc;

use moonreel_common::ids::AnilistId;
use moonreel_storage::{Database, Favourite, FavouriteKind, TrackerKind};

use crate::TrackerError;
use crate::anilist::AnilistTracker;
pub use crate::anilist_account::{
    AnilistNews, AnilistNotice, AnilistProfile, FollowedEntry, NamedShow, ProfilePart,
    RecommendationVote, ShowOnAnilist, Vote,
};
pub use crate::anilist_social::{
    ActivityKind, ActivityLikes, ActivityPage, AnilistActivity, AnilistPerson, FollowingPage,
};
use crate::kept::{HOUR_S, Kept};

pub struct AnilistAccount {
    client: Arc<AnilistTracker>,
    kept: Kept,
    /// Held while the favourites are read, so that nothing changes them meanwhile.
    favourites: tokio::sync::Mutex<()>,
}

impl AnilistAccount {
    pub fn new(
        client: Arc<AnilistTracker>,
        database: Database,
        now: Box<dyn Fn() -> i64 + Send + Sync>,
    ) -> Self {
        Self {
            client,
            kept: Kept {
                tracker: TrackerKind::Anilist,
                database,
                now,
            },
            favourites: tokio::sync::Mutex::default(),
        }
    }

    pub async fn profile(&self) -> Result<AnilistProfile, TrackerError> {
        let ask = async || self.client.profile().await;
        self.kept.or_ask("profile", HOUR_S, ask).await
    }

    /// Copies the favourites, unless that was done within the hour. Whether it was done now.
    pub async fn refresh_favourites(&self) -> Result<bool, TrackerError> {
        const READ: &str = "favourites";
        let _turn = self.favourites.lock().await;
        let database = &self.kept.database;
        let ask = async || self.client.favourites().await;
        let keep = async |all: Vec<Favourite>, now| {
            database.replace_favourites(&all).await?;
            let key = self.kept.key(READ);
            Ok(database.put_answer(&key, &(), now).await?)
        };
        self.kept.refresh(READ, HOUR_S, ask, keep).await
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
            self.kept.database.add_favourite(&one).await?;
        } else {
            self.kept.database.remove_favourite(kind, id).await?;
        }
        Ok(())
    }

    pub async fn show(&self, id: AnilistId) -> Result<ShowOnAnilist, TrackerError> {
        let of = format!("show:{}", id.0);
        let ask = async || self.client.of_show(id).await;
        self.kept.or_ask(&of, HOUR_S, ask).await
    }

    /// Says whether one show is a good recommendation beside another.
    pub async fn recommend(
        &self,
        show: AnilistId,
        other: AnilistId,
        vote: Vote,
    ) -> Result<(), TrackerError> {
        self.client.recommend(show, other, vote).await?;
        let key = self.kept.key(&format!("show:{}", show.0));
        let database = &self.kept.database;
        let kept: Option<(ShowOnAnilist, i64)> = database.answer(&key).await?;
        if let Some((mut kept, at)) = kept {
            kept.votes.retain(|one| one.anilist_id != other);
            if vote != Vote::None {
                kept.votes.push(RecommendationVote {
                    anilist_id: other,
                    vote,
                });
            }
            database.put_answer(&key, &kept, at).await?;
        }
        Ok(())
    }

    /// Not kept: it is about what others do now.
    pub async fn activity(&self, page: u32) -> Result<ActivityPage, TrackerError> {
        self.client.activity(page).await
    }

    /// Whom the user follows, by name.
    pub async fn following(&self, page: u32) -> Result<FollowingPage, TrackerError> {
        let user = self.kept.user().await?.and_then(|id| id.parse().ok());
        let Some(user) = user else {
            return Err(TrackerError::AuthExpired("not signed in to AniList".into()));
        };
        self.client.following(user, page).await
    }

    /// Likes what somebody did, or takes that back.
    pub async fn like(&self, activity: u32, on: bool) -> Result<ActivityLikes, TrackerError> {
        self.client.like(activity, on).await
    }

    /// The newest ones. They count as read from then on.
    pub async fn notifications(&self) -> Result<Vec<AnilistNotice>, TrackerError> {
        let all = self.client.notifications().await?;
        self.kept
            .database
            .tracker_account_has_read(TrackerKind::Anilist)
            .await?;
        Ok(all)
    }
}
