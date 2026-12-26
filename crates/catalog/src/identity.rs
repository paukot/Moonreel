// SPDX-License-Identifier: GPL-3.0-or-later

//! Which AniList show an address of the source belongs to, once more than titles is known
//! (docs/08-metadata-and-trackers.md, Self-correction and Shows that are not identified yet).

use std::time::Duration;

use moonreel_common::error::CommandError;
use moonreel_common::ids::{AnilistId, EpisodeNumber, LocalId, Mode, SourceShow, WantedShow};
use moonreel_common::time::unix_now;
use moonreel_storage::{LibraryRules, ShowData, StoredSource};
use serde::Deserialize;
use ts_rs::TS;

use crate::matcher::find_result;
use crate::results::{candidate, or_default, unmatched_result};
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
        from: WantedShow,
        to: AnilistId,
        title: Option<String>,
    ) -> impl Future<Output = ()> + Send;
    /// What is stored about these shows has changed.
    fn moved(&self, shows: &[AnilistId]);
    /// A wrong guess was corrected without the user.
    fn corrected(&self, title: String);
}

/// The source, as far as naming a show needs it.
pub trait Source: Sync {
    fn episodes(
        &self,
        show: LocalId,
        mode: Mode,
    ) -> impl Future<Output = Result<Vec<EpisodeNumber>, CommandError>> + Send;
    /// The ID that resolving the episode reveals.
    fn resolve(
        &self,
        show: LocalId,
        episode: &EpisodeNumber,
        mode: Mode,
    ) -> impl Future<Output = Result<Option<AnilistId>, CommandError>> + Send;
}

/// What the user chose in "Wrong show?".
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Rematch {
    /// Another AniList entry for the same source result.
    Anilist(AnilistId),
    /// Another source result for the same show.
    Source(SourceShow),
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

    /// The titles to look for a show at the source, in the order of docs/04-engine-ani-cli.md.
    pub async fn titles_of(&self, id: AnilistId) -> Vec<String> {
        let Some(show) = self.known_show(id).await else {
            return Vec::new();
        };
        let mut titles = Vec::<String>::new();
        let named = show.title_english.into_iter().chain(show.title_romaji);
        for title in named.chain(show.synonyms) {
            let same = |known: &String| known.to_lowercase() == title.to_lowercase();
            if !title.trim().is_empty() && !titles.iter().any(same) {
                titles.push(title);
            }
        }
        titles
    }

    /// The place of the show among results that carry no ID, if one of them surely is it.
    pub async fn find_among(&self, id: AnilistId, titles: &[String]) -> Option<usize> {
        let show = or_default(self.database.show(id).await)?;
        find_result(&candidate(&show.data), titles)
    }

    /// The source says that the show at an address, whose ID was guessed to be `from`, is `to`.
    /// Everything that came with the guess goes along. Each step can be done again: one that was
    /// cut off is finished by the next resolve, and a second one finds nothing left to move.
    pub async fn correct(
        &self,
        from: AnilistId,
        to: AnilistId,
        show: &SourceShow,
        moves: &impl Moves,
    ) -> Result<(), CatalogError> {
        let _one_at_a_time = self.moving.lock().await;
        let database = &self.database;
        let provider = &show.source_ref.provider;
        let confirmed = std::slice::from_ref(show);
        let guess = database.source_of(from, provider).await?;
        if !guess.is_some_and(|row| row.is_guess()) {
            database.remember_shows(confirmed, unix_now()).await?;
            return Ok(());
        }

        // Before the move, which judges by it whether the show is completed.
        let known = self.known_show(to).await;
        let title = self.name_of(known.as_ref());
        moves
            .moving(WantedShow::Anilist(from), to, title.clone())
            .await;
        self.move_show(from, to, provider).await?;
        // After it: an address that was moved is not confirmed.
        database.remember_shows(confirmed, unix_now()).await?;
        database.forget_source(from, provider).await?;
        moves.moved(&[from, to]);
        moves.corrected(title.unwrap_or_else(|| show.title.clone()));
        tracing::info!("a wrong match was corrected");
        Ok(())
    }

    /// Moves what was recorded under `from`, if it came with the address of this provider.
    async fn move_show(
        &self,
        from: AnilistId,
        to: AnilistId,
        provider: &str,
    ) -> Result<(), CatalogError> {
        if self.database.came_with_source(from, provider).await? {
            let rules = LibraryRules::from(&*self.settings.current());
            self.database
                .rekey_show(from, to, rules, unix_now())
                .await?;
        }
        Ok(())
    }

    fn name_of(&self, show: Option<&ShowData>) -> Option<String> {
        let language = self.settings.current().title_language;
        show.and_then(|show| display_title(show, language))
            .map(String::from)
    }

    /// "Wrong show?": gives a show another AniList ID or another address, by the user's word.
    /// Answers with the show to open from here on.
    pub async fn rematch(
        &self,
        show: WantedShow,
        to: Rematch,
        moves: &impl Moves,
    ) -> Result<WantedShow, CatalogError> {
        let _one_at_a_time = self.moving.lock().await;
        match (show, to) {
            (WantedShow::Anilist(id), Rematch::Source(result)) => {
                let chosen = StoredSource::chosen(id, &result, unix_now());
                self.database.choose_source(id, &chosen).await?;
                self.database.delete_unmatched(&result.source_ref).await?;
                moves.moved(&[id]);
                Ok(show)
            }
            // Nothing is stored about a show without an ID, so another result is another show.
            (WantedShow::Local(_), Rematch::Source(result)) => {
                let known = result.anilist_id.map(WantedShow::Anilist);
                Ok(known
                    .or(result.local_id.map(WantedShow::Local))
                    .unwrap_or(show))
            }
            (WantedShow::Anilist(from), Rematch::Anilist(to)) => {
                self.choose_id(from, to, moves).await?;
                Ok(WantedShow::Anilist(to))
            }
            (WantedShow::Local(id), Rematch::Anilist(to)) => {
                let address = self.database.unmatched_show(id).await?;
                let result = unmatched_result(address.ok_or(CatalogError::ResultGone)?, id);
                let title = self.name_of(self.known_show(to).await.as_ref());
                let chosen = StoredSource::chosen(to, &result, unix_now());
                self.database.choose_source(to, &chosen).await?;
                self.database.delete_unmatched(&result.source_ref).await?;
                moves.moving(show, to, title).await;
                moves.moved(&[to]);
                Ok(WantedShow::Anilist(to))
            }
        }
    }

    /// The user says that the address of `from` is that of `to`.
    async fn choose_id(
        &self,
        from: AnilistId,
        to: AnilistId,
        moves: &impl Moves,
    ) -> Result<(), CatalogError> {
        let database = &self.database;
        // A show that has no address yet has none that is wrong.
        let Some(source) = database.latest_source(from).await? else {
            return Ok(());
        };
        if from != to {
            let title = self.name_of(self.known_show(to).await.as_ref());
            moves.moving(WantedShow::Anilist(from), to, title).await;
            self.move_show(from, to, &source.provider).await?;
        }
        database.choose_source(to, &source).await?;
        if from == to {
            moves.moved(&[to]);
        } else {
            database.forget_source(from, &source.provider).await?;
            moves.moved(&[from, to]);
        }
        Ok(())
    }

    /// Learns the AniList ID of a show that has none, by resolving its first listed episode
    /// once. The links are thrown away.
    pub async fn identify(
        &self,
        show: LocalId,
        source: &impl Source,
    ) -> Result<AnilistId, CatalogError> {
        // Two actions on one page ask only once.
        let mut identified = self.identified.lock().await;
        if let Some(id) = identified.get(&show) {
            return Ok(*id);
        }
        let mode = self.settings.current().mode;
        let episodes = source.episodes(show, mode).await;
        let episodes = episodes.map_err(CatalogError::Engine)?;
        let first = episodes.first().ok_or(CatalogError::NotIdentified)?;
        let id = source
            .resolve(show, first, mode)
            .await
            .map_err(CatalogError::Engine)?
            .ok_or(CatalogError::NotIdentified)?;
        identified.insert(show, id);
        // The page that follows needs it. Without it the show has the source's title.
        self.known_show(id).await;
        Ok(id)
    }
}
