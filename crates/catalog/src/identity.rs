// SPDX-License-Identifier: GPL-3.0-or-later

//! Giving what is known of a show to another AniList entry, by the user's word in "Wrong show?".

use std::time::Duration;

use moonreel_common::ids::AnilistId;
use moonreel_common::time::unix_now;
use moonreel_storage::{LibraryRules, ShowData};

use crate::results::or_default;
use crate::shows::{LIST_LIFETIME, older_than};
use crate::{Catalog, CatalogError, display_title};

/// How long a step that the user waits for is held up by AniList.
const SHOW_WAIT: Duration = Duration::from_secs(5);

/// What the rest of the app has to do when a show gets another ID.
pub trait Moves: Sync {
    /// Whatever plays as `from` goes on as `to`. When this returns, nothing more is recorded
    /// under the old ID.
    fn moving(
        &self,
        from: AnilistId,
        to: AnilistId,
        title: Option<String>,
    ) -> impl Future<Output = ()> + Send;
    /// What is stored about these shows has changed.
    fn moved(&self, shows: &[AnilistId]);
}

impl Catalog {
    /// What AniList says of a show, asked for if it is not there or old. An answer that does not
    /// come soon is done without.
    async fn known_show(&self, id: AnilistId) -> Option<ShowData> {
        let stored = or_default(self.database.show(id).await);
        if let Some(stored) = &stored
            && !older_than(stored.fetched_at, LIST_LIFETIME, unix_now())
        {
            return Some(stored.data.clone());
        }
        let asking = self.within(SHOW_WAIT, async |anilist| {
            self.refresh_show_from(&anilist, id).await
        });
        if let Err(error) = asking.await {
            tracing::info!(%error, "a show is used without fresh data of AniList");
            return stored.map(|stored| stored.data);
        }
        or_default(self.database.show(id).await).map(|stored| stored.data)
    }

    /// How long an episode of the show usually runs, in minutes, from what is kept of it:
    /// AniList is not asked.
    pub async fn episode_minutes(&self, id: AnilistId) -> Option<u32> {
        or_default(self.database.show(id).await)?.data.duration_min
    }

    /// The title of a show in the user's language, as far as AniList tells.
    async fn name_of(&self, id: AnilistId) -> Option<String> {
        let show = self.known_show(id).await?;
        let language = self.settings.current().title_language;
        display_title(&show, language).map(String::from)
    }

    /// "Wrong show?": gives the folders of `from` to `to`, and its address with what came with it.
    /// The same entry again settles a guess. An error when `from` has neither: there is nothing
    /// the choice could be kept with.
    pub async fn rematch(
        &self,
        from: AnilistId,
        to: AnilistId,
        moves: &impl Moves,
    ) -> Result<(), CatalogError> {
        // Asked before the lock: what is decided below must not be as old as this wait.
        let name = if from == to {
            None
        } else {
            self.name_of(to).await
        };
        let _one_at_a_time = self.moving.lock().await;
        let database = &self.database;
        let source = database.latest_source(from).await?;
        if source.is_none() && !database.has_local_groups(from).await? {
            return Err(CatalogError::ResultGone);
        }
        if from == to {
            if let Some(mut source) = source {
                // A guess or an older choice stands since then. An address that was only looked
                // up becomes a choice now.
                if !source.is_guess() && !source.manual {
                    source.updated_at = unix_now();
                }
                database.choose_source(to, &source).await?;
            }
            database.rematch_local_groups(to, to, unix_now()).await?;
            moves.moved(&[to]);
            return Ok(());
        }
        let title = name
            .or_else(|| source.as_ref().map(|source| source.title().to_owned()))
            .filter(|title| !title.is_empty());
        moves.moving(from, to, title.clone()).await;
        let moved = match source {
            Some(source) => {
                let rules = LibraryRules::from(&*self.settings.current());
                let moved = database.move_show(from, to, &source.provider, rules, unix_now());
                moved.await?
            }
            None => database.rematch_local_groups(from, to, unix_now()).await?,
        };
        if !moved {
            return Err(CatalogError::ResultGone);
        }
        // Until now `from` led to this address, so a play can have begun there since.
        moves.moving(from, to, title).await;
        moves.moved(&[from, to]);
        Ok(())
    }
}
