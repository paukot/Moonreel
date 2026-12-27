// SPDX-License-Identifier: GPL-3.0-or-later

//! Search results of the source as AniList shows (docs/08-metadata-and-trackers.md, Matching a
//! source result to AniList).

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use moonreel_common::ids::{AnilistId, LocalId, SourceRef, SourceRefKind, SourceShow, WantedShow};
use moonreel_common::time::unix_now;
use moonreel_storage::{Guess, GuessOutcome, ShowData, StorageError, StoredSource};
use serde::{Deserialize, Serialize};
use tokio::time::{Instant, timeout_at};
use ts_rs::TS;

use crate::anilist::{AnilistClient, Priority, ShowsById};
use crate::shows::{LIST_LIFETIME, older_than};
use crate::{Candidate, Catalog, CatalogError, Match, Moves, ShowInfo, find_match};

/// How long the results wait for AniList before they are shown without it.
const RESULTS_WAIT: Duration = Duration::from_secs(10);
/// Each title may count as a request of its own, of the 30 AniList allows in a minute.
const TITLES_IN_A_CALL: usize = 20;
/// As long as the engine keeps the results themselves.
const CANDIDATES_KEPT: Duration = Duration::from_secs(10 * 60);

/// What a search result is to AniList.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum MatchOutcome {
    Matched,
    /// A guess the user should look at.
    Tentative,
    Unmatched,
    /// AniList flags the show as adult, so the result is not shown.
    Hidden,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MatchedResult {
    pub outcome: MatchOutcome,
    /// None only for an unmatched result.
    pub anilist_id: Option<AnilistId>,
    /// Set when the source did not give the AniList ID. Opening a guess needs it.
    pub local_id: Option<LocalId>,
    /// How well the titles agree, 0 to 1. None when the source gave the ID.
    pub confidence: Option<f64>,
    /// None while AniList has not told.
    pub show: Option<ShowInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MatchedResults {
    /// In the order they were asked about.
    pub results: Vec<MatchedResult>,
    /// False when AniList did not answer about all of them, so asking again can give more.
    pub complete: bool,
    /// The seconds for which AniList holds all requests, when such a pause stands in the way of
    /// a complete answer.
    pub retry_after_s: Option<u32>,
}

/// The show a result was matched to, as the page got it.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, TS)]
#[ts(export)]
pub struct ResultGuess {
    pub anilist_id: AnilistId,
    pub confidence: f64,
    pub tentative: bool,
}

/// What AniList offered for a title. Kept for a while, so that asking again goes on where the
/// last call stopped.
#[derive(Debug, Default)]
pub(crate) struct Offers(Mutex<HashMap<String, (Instant, Vec<ShowData>)>>);

impl Offers {
    fn entries(&self) -> MutexGuard<'_, HashMap<String, (Instant, Vec<ShowData>)>> {
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        entries.retain(|_, (since, _)| since.elapsed() < CANDIDATES_KEPT);
        entries
    }

    fn of(&self, title: &str) -> Option<Vec<ShowData>> {
        let entries = self.entries();
        entries.get(title).map(|(_, shows)| shows.clone())
    }

    fn put(&self, titles: &[String], shows: Vec<Vec<ShowData>>) {
        let now = Instant::now();
        let shows = shows.into_iter().map(|shows| (now, shows));
        self.entries().extend(titles.iter().cloned().zip(shows));
    }
}

/// The IDs AniList has no show for that may be shown, and whether that is because it is flagged as
/// adult. Kept as long as what a list shows, so that they are not asked about in every search.
#[derive(Debug, Default)]
pub(crate) struct Missing(Mutex<HashMap<AnilistId, (Instant, bool)>>);

impl Missing {
    fn entries(&self) -> MutexGuard<'_, HashMap<AnilistId, (Instant, bool)>> {
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        entries.retain(|_, (since, _)| since.elapsed() < LIST_LIFETIME);
        entries
    }

    pub(crate) fn is_adult(&self, id: AnilistId) -> Option<bool> {
        self.entries().get(&id).map(|(_, adult)| *adult)
    }

    pub(crate) fn learn(&self, asked: &[AnilistId], found: &ShowsById) {
        let now = Instant::now();
        let mut entries = self.entries();
        for id in asked {
            if found.shows.iter().any(|show| show.anilist_id == *id) {
                entries.remove(id);
            } else {
                entries.insert(*id, (now, found.adult.contains(id)));
            }
        }
    }
}

/// A failure of the cache costs what is cached, not the answer.
pub(crate) fn or_default<T: Default>(result: Result<T, StorageError>) -> T {
    result.unwrap_or_else(|error| {
        tracing::warn!(%error, "the catalog could not use the database");
        T::default()
    })
}

pub(crate) fn candidate(show: &ShowData) -> Candidate {
    let named = [&show.title_romaji, &show.title_english];
    Candidate {
        id: show.anilist_id,
        titles: named
            .into_iter()
            .flatten()
            .chain(&show.synonyms)
            .cloned()
            .collect(),
        year: show.season_year,
    }
}

/// A result without an AniList ID, as it is stored.
pub(crate) fn unmatched_result(source_ref: SourceRef, id: LocalId) -> SourceShow {
    let title = match &source_ref.kind {
        SourceRefKind::Fallback { title, .. } => title.clone(),
        SourceRefKind::Bridge { .. } => String::new(),
    };
    SourceShow {
        source_ref,
        title,
        anilist_id: None,
        local_id: Some(id),
        mal_id: None,
    }
}

/// A search with one result does not tell its title: what is there is what was searched for.
fn title_is_known(result: &SourceShow) -> bool {
    !matches!(&result.source_ref.kind, SourceRefKind::Fallback { title, .. } if title.is_empty())
}

/// The same show found by another search has another address, but the same title. In one search
/// two results with the same title are two shows.
fn is_found_again(settled: &StoredSource, show: &SourceShow) -> bool {
    let query = |address: Option<SourceRef>| match address?.kind {
        SourceRefKind::Fallback { query, .. } => Some(query),
        SourceRefKind::Bridge { .. } => None,
    };
    let same_search = query(settled.fallback())
        .is_some_and(|of| Some(of) == query(Some(show.source_ref.clone())));
    let known = settled.source_title.as_deref().unwrap_or_default().trim();
    // A result that came alone has no title, and two of them need not be one show.
    !same_search && !known.is_empty() && known.to_lowercase() == show.title.trim().to_lowercase()
}

impl Catalog {
    /// Says which AniList shows the results of one search are. It always answers, if need be
    /// with bare IDs, and a newer call ends the wait of an older one.
    pub async fn match_results(&self, results: &[SourceShow]) -> MatchedResults {
        let mut newer = self.matching.subscribe();
        let mut this = 0;
        self.matching.send_modify(|last| {
            *last += 1;
            this = *last;
        });

        let mut cached = HashMap::new();
        let mut unknown = Vec::new();
        // Flagged in an earlier run: it stays hidden until AniList says otherwise.
        let mut flagged = HashSet::new();
        for id in results.iter().filter_map(|result| result.anilist_id) {
            if cached.contains_key(&id) || unknown.contains(&id) {
                continue;
            }
            let stored = or_default(self.database.show(id).await);
            // Not by the age of the whole row, which a list does not renew.
            let old = stored
                .as_ref()
                .is_none_or(|stored| older_than(stored.seen_at, LIST_LIFETIME, unix_now()));
            if old && self.missing.is_adult(id).is_none() {
                unknown.push(id);
            }
            if let Some(stored) = stored {
                cached.insert(id, stored.data);
            } else if or_default(self.database.is_flagged(id).await) {
                flagged.insert(id);
            }
        }
        let mut seen = HashSet::new();
        let titles: Vec<_> = results
            .iter()
            .filter(|result| result.anilist_id.is_none() && !result.title.trim().is_empty())
            .filter(|result| seen.insert(&result.title))
            .filter(|result| self.offers.of(&result.title).is_none())
            .map(|result| result.title.clone())
            .collect();

        let now = &titles[..titles.len().min(TITLES_IN_A_CALL)];
        let mut shown = Vec::new();
        let mut adult = Vec::new();
        let asked = {
            let asking = self.within(RESULTS_WAIT, async |anilist| {
                self.ask_about(&anilist, &unknown, now, &mut shown, &mut adult)
                    .await
            });
            tokio::select! {
                asked = asking => asked,
                _ = newer.wait_for(|last| *last != this) => {
                    Err(CatalogError::Network("a newer search has begun".into()))
                }
            }
        };
        if let Err(error) = &asked {
            tracing::info!(%error, "results are shown without all of AniList's data");
        }

        // Not a part of the wait, which can end at any point: from now on they are known, and no
        // later search comes back to them.
        for id in adult {
            if let Err(error) = self.forget_adult(id).await {
                tracing::error!(%error, "a flagged show was not removed");
            }
        }
        for show in &shown {
            cached.insert(show.anilist_id, show.clone());
        }
        let results = results
            .iter()
            .map(|result| {
                if let Some(id) = result.anilist_id {
                    let hidden = self.missing.is_adult(id) == Some(true)
                        || (flagged.contains(&id) && !cached.contains_key(&id));
                    let show = cached.get(&id).filter(|_| !hidden);
                    return MatchedResult {
                        outcome: if hidden {
                            MatchOutcome::Hidden
                        } else {
                            MatchOutcome::Matched
                        },
                        anilist_id: Some(id),
                        local_id: None,
                        confidence: None,
                        show: show.cloned().map(ShowInfo::from),
                    };
                }
                let offered = self.offers.of(&result.title).unwrap_or_default();
                let candidates: Vec<_> = offered.iter().map(candidate).collect();
                let (outcome, guess) = match find_match(&result.title, &candidates) {
                    Match::Matched { id, confidence } if title_is_known(result) => {
                        (MatchOutcome::Matched, Some((id, confidence)))
                    }
                    Match::Matched { id, confidence } | Match::Tentative { id, confidence } => {
                        (MatchOutcome::Tentative, Some((id, confidence)))
                    }
                    Match::Unmatched => (MatchOutcome::Unmatched, None),
                };
                let show = guess.and_then(|(id, _)| {
                    let mut offered = offered.into_iter();
                    offered.find(|show| show.anilist_id == id)
                });
                shown.extend(show.clone());
                MatchedResult {
                    outcome,
                    anilist_id: guess.map(|(id, _)| id),
                    local_id: result.local_id,
                    confidence: guess.map(|(_, confidence)| confidence),
                    show: show.map(ShowInfo::from),
                }
            })
            .collect();
        or_default(self.database.put_listed_shows(&shown, unix_now()).await);
        let complete = asked.is_ok() && now.len() == titles.len();
        let held = self.anilist.held_for();
        let held = u32::try_from(held.as_millis().div_ceil(1000)).unwrap_or(u32::MAX);
        MatchedResults {
            results,
            complete,
            retry_after_s: (!complete && held > 0).then_some(held),
        }
    }

    /// Keeps what has come when the wait is over before the end. The shows of `adult` are to be
    /// removed.
    async fn ask_about(
        &self,
        anilist: &AnilistClient,
        ids: &[AnilistId],
        titles: &[String],
        shows: &mut Vec<ShowData>,
        adult: &mut Vec<AnilistId>,
    ) -> Result<(), CatalogError> {
        let found = anilist.by_ids(ids, Priority::Visible).await?;
        self.missing.learn(ids, &found);
        shows.extend(found.shows);
        adult.extend(found.adult);
        for titles in titles.chunks(crate::anilist::TITLES_AT_ONCE) {
            let found = anilist.by_titles(titles, Priority::Visible).await?;
            self.offers.put(titles, found);
        }
        Ok(())
    }

    /// Gives up after `wait`, and as soon as AniList asks for a pause that lasts longer. What is
    /// asked has to use the client it is given.
    pub(crate) async fn within<T>(
        &self,
        wait: Duration,
        ask: impl AsyncFnOnce(AnilistClient) -> Result<T, CatalogError>,
    ) -> Result<T, CatalogError> {
        let deadline = Instant::now() + wait;
        let answer = timeout_at(deadline, ask(self.anilist.until(deadline))).await;
        answer.unwrap_or_else(|_| Err(CatalogError::Network("no answer in time".into())))
    }

    /// Keeps the match of a result the user opens or plays, and says which page it has. The
    /// source's or the user's word about its address comes before the guess. A guess is not kept
    /// where the show has another address that is settled: the result is then opened as what the
    /// source calls it.
    pub async fn open_result(
        &self,
        result: &SourceShow,
        guess: ResultGuess,
        moves: &impl Moves,
    ) -> Result<WantedShow, CatalogError> {
        // No correction decides by an address that is replaced here.
        let _one_at_a_time = self.moving.lock().await;
        let database = &self.database;
        let Some(id) = result.local_id else {
            return Ok(WantedShow::Anilist(
                result.anilist_id.unwrap_or(guess.anilist_id),
            ));
        };
        // The show can have been found at another place since the search. The row is gone when
        // the show has got an ID.
        let address = database.unmatched_show(id).await?;
        let address = address.unwrap_or_else(|| result.source_ref.clone());
        let owner = database.source_by_address(&address).await?;
        if let Some(owner) = owner.filter(StoredSource::is_settled) {
            return Ok(WantedShow::Anilist(owner.anilist_id));
        }
        let show = unmatched_result(address, id);
        let known = WantedShow::Anilist(guess.anilist_id);
        let provider = &show.source_ref.provider;
        let settled = database.source_of(guess.anilist_id, provider).await?;
        if let Some(settled) = settled.filter(StoredSource::is_settled) {
            let same = is_found_again(&settled, &show);
            return Ok(if same { known } else { WantedShow::Local(id) });
        }
        let kept = Guess {
            confidence: guess.confidence.clamp(0.0, 1.0),
            needs_check: guess.tentative,
        };
        let kept = database.remember_guess(guess.anilist_id, &show, kept, unix_now());
        match kept.await? {
            GuessOutcome::Refused => return Ok(WantedShow::Local(id)),
            GuessOutcome::Kept => {}
            // The engine may still hold the list of the other address.
            GuessOutcome::Replaced => moves.moved(&[guess.anilist_id], None),
        }
        Ok(known)
    }

    /// The shows AniList finds for a title the user typed, best first.
    pub async fn search_metadata(&self, title: &str) -> Result<Vec<ShowInfo>, CatalogError> {
        let title = title.trim();
        if title.is_empty() {
            return Ok(Vec::new());
        }
        let titles = [title.to_owned()];
        let asking = self.within(RESULTS_WAIT, async |anilist| {
            anilist.by_titles(&titles, Priority::Visible).await
        });
        let found = asking.await?;
        let shows: Vec<_> = found.into_iter().flatten().collect();
        // The one that is chosen is needed right after.
        or_default(self.database.put_listed_shows(&shows, unix_now()).await);
        Ok(shows.into_iter().map(ShowInfo::from).collect())
    }
}
