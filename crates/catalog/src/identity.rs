// SPDX-License-Identifier: GPL-3.0-or-later

//! Which AniList show an address of the source belongs to, once more than titles is known
//! (docs/08-metadata-and-trackers.md, Self-correction and Shows that are not identified yet).

use std::time::Duration;

use moonreel_common::error::CommandError;
use moonreel_common::ids::{AnilistId, EpisodeNumber, LocalId, Mode, SourceShow, WantedShow};
use moonreel_common::time::unix_now;
use moonreel_storage::{LibraryRules, ShowData, StoredSource, Word};
use serde::Deserialize;
use ts_rs::TS;

use crate::matcher::find_result;
use crate::results::{candidate, or_default, unmatched_result};
use crate::shows::{LIST_LIFETIME, older_than};
use crate::{Catalog, CatalogError, display_title};

/// How long a step that the user waits for is held up by AniList.
const SHOW_WAIT: Duration = Duration::from_secs(5);

/// The engine's code for an episode that is not there in the version that was asked for.
const NO_SOURCES: &str = "engine.no_sources";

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
    /// What is stored about these shows has changed. `replaced` is one of them, which had another
    /// address until the user gave it that of the show that was moved to it: what was going on
    /// there from the old address is no good, unlike what has come along.
    fn moved(&self, shows: &[AnilistId], replaced: Option<AnilistId>);
    /// The show has another address now, or none, because the old one was another show's: so said
    /// the user, or else a resolve. Told after `moved`, and it is about what is still recorded
    /// under this ID.
    fn readdressed(&self, show: AnilistId, by_user: bool);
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

    /// How long an episode of the show usually runs, in minutes, from what is kept of it:
    /// AniList is not asked.
    pub async fn episode_minutes(&self, id: AnilistId) -> Option<u32> {
        or_default(self.database.show(id).await)?.data.duration_min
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
    /// Everything that came with the guess goes along, unless the show has got another address or
    /// the user has settled it in the meantime. What is stored changes in one step, so one that
    /// was cut off is done by the next resolve, and a second one finds nothing left to move.
    pub async fn correct(
        &self,
        from: AnilistId,
        to: AnilistId,
        show: &SourceShow,
        moves: &impl Moves,
    ) -> Result<(), CatalogError> {
        // Before the move, which judges by it whether the show is completed, and before the lock:
        // what is decided below must not be as old as this wait.
        let title = self.name_of(to).await.unwrap_or_else(|| show.title.clone());
        let _one_at_a_time = self.moving.lock().await;
        let database = &self.database;
        let address = &show.source_ref;
        let wrong = database.source_of(from, &address.provider).await?;
        if wrong.is_some_and(|row| row.is_guess() && row.leads_to(address)) {
            let word = Word::Source(show);
            if self
                .move_show(from, to, &address.provider, word, &title, moves)
                .await?
            {
                moves.corrected(title);
                tracing::info!("a wrong match was corrected");
                return Ok(());
            }
        }

        let owner = database.source_by_address(address).await?;
        if owner.is_some_and(|row| row.manual && row.anilist_id != to) {
            return Ok(());
        }
        database
            .remember_shows(std::slice::from_ref(show), unix_now())
            .await?;
        // No session is switched. If another correction has moved the show, it has switched all
        // that began at this address, and what plays as `from` now is that show.
        Ok(())
    }

    /// Gives the address of `from` to `to` with what came with it. False when `from` has it no
    /// more. The lock `moving` has to be held.
    async fn move_show(
        &self,
        from: AnilistId,
        to: AnilistId,
        provider: &str,
        word: Word<'_>,
        title: &str,
        moves: &impl Moves,
    ) -> Result<bool, CatalogError> {
        let wrong = WantedShow::Anilist(from);
        let title = Some(title.to_owned()).filter(|title| !title.is_empty());
        moves.moving(wrong, to, title.clone()).await;
        let rules = LibraryRules::from(&*self.settings.current());
        let database = &self.database;
        let leaves = match word {
            Word::User => {
                let given = database.source_of(from, provider).await?;
                let had = database.source_of(to, provider).await?;
                had.zip(given).is_some_and(|(had, given)| {
                    let mut addresses = given.bridge().into_iter().chain(given.fallback());
                    !addresses.any(|address| had.leads_to(&address))
                })
            }
            Word::Source(_) => false,
        };
        let moved = database.move_show(from, to, provider, word, rules, unix_now());
        if !moved.await? {
            return Ok(false);
        }
        // Until now `from` led to this address, so a play can have begun there since.
        moves.moving(wrong, to, title).await;
        moves.moved(&[from, to], leaves.then_some(to));
        moves.readdressed(from, matches!(word, Word::User));
        Ok(true)
    }

    /// The title of a show in the user's language, as far as AniList tells.
    async fn name_of(&self, id: AnilistId) -> Option<String> {
        let show = self.known_show(id).await?;
        let language = self.settings.current().title_language;
        display_title(&show, language).map(String::from)
    }

    /// "Wrong show?": gives a show another AniList ID or another address, by the user's word.
    /// Answers with the show to open from here on.
    pub async fn rematch(
        &self,
        show: WantedShow,
        to: Rematch,
        moves: &impl Moves,
    ) -> Result<WantedShow, CatalogError> {
        // Asked before the lock, as in `correct`.
        let name = match to {
            Rematch::Anilist(to) if show != WantedShow::Anilist(to) => self.name_of(to).await,
            _ => None,
        };
        let _one_at_a_time = self.moving.lock().await;
        match (show, to) {
            (WantedShow::Anilist(id), Rematch::Source(result)) => {
                let old = self.database.latest_source(id).await?;
                let chosen = StoredSource::chosen(id, &result, unix_now());
                self.database.choose_source(id, &chosen).await?;
                self.database.delete_unmatched(&result.source_ref).await?;
                moves.moved(&[id], None);
                if old.is_some_and(|old| !old.leads_to(&result.source_ref)) {
                    moves.readdressed(id, true);
                }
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
                self.choose_id(from, to, name, moves).await?;
                Ok(WantedShow::Anilist(to))
            }
            (WantedShow::Local(id), Rematch::Anilist(to)) => {
                let address = self.database.unmatched_show(id).await?;
                let result = unmatched_result(address.ok_or(CatalogError::ResultGone)?, id);
                let title = name.or(Some(result.title.clone()).filter(|title| !title.is_empty()));
                let old = self.database.latest_source(to).await?;
                let chosen = StoredSource::chosen(to, &result, unix_now());
                self.database.choose_source(to, &chosen).await?;
                self.database.delete_unmatched(&result.source_ref).await?;
                moves.moving(show, to, title).await;
                moves.moved(&[to], None);
                if old.is_some_and(|old| !old.leads_to(&result.source_ref)) {
                    moves.readdressed(to, true);
                }
                Ok(WantedShow::Anilist(to))
            }
        }
    }

    /// The user says that the address of `from` is that of `to`. An error when `from` has none,
    /// as after a correction: there is nothing the choice could be kept with.
    async fn choose_id(
        &self,
        from: AnilistId,
        to: AnilistId,
        name: Option<String>,
        moves: &impl Moves,
    ) -> Result<(), CatalogError> {
        let database = &self.database;
        let source = database.latest_source(from).await?;
        let mut source = source.ok_or(CatalogError::ResultGone)?;
        if from == to {
            // A guess or an older choice stands since then. An address that was only looked up
            // becomes a choice now.
            if !source.is_guess() && !source.manual {
                source.updated_at = unix_now();
            }
            database.choose_source(to, &source).await?;
            moves.moved(&[to], None);
        } else {
            let title = name.unwrap_or_else(|| source.title().to_owned());
            let word = Word::User;
            if !self
                .move_show(from, to, &source.provider, word, &title, moves)
                .await?
            {
                return Err(CatalogError::ResultGone);
            }
        }
        if let Some(address) = source.fallback() {
            database.delete_unmatched(&address).await?;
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
        let mut named = source.resolve(show, first, mode).await;
        // Sub and dub of a show have the same ID, and not every show has a dub.
        if named.as_ref().is_err_and(|error| error.code == NO_SOURCES) {
            let other = match mode {
                Mode::Sub => Mode::Dub,
                Mode::Dub => Mode::Sub,
            };
            named = source.resolve(show, first, other).await;
            // An error about the version nobody asked for would only mislead.
            if named.as_ref().is_err_and(|error| error.code == NO_SOURCES) {
                return Err(CatalogError::NotIdentified);
            }
        }
        let id = named
            .map_err(CatalogError::Engine)?
            .ok_or(CatalogError::NotIdentified)?;
        identified.insert(show, id);
        // The page that follows needs it. Without it the show has the source's title.
        self.known_show(id).await;
        Ok(id)
    }
}
