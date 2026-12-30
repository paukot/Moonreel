// SPDX-License-Identifier: GPL-3.0-or-later

//! Search from anywhere in the app: what this computer has under some words, and what AniList has.

use moonreel_common::ids::AnilistId;
use moonreel_common::time::unix_now;
use moonreel_storage::OwnShow;
use serde::Serialize;
use ts_rs::TS;

use crate::anilist::{PersonRef, Priority, StudioRef};
use crate::cards::{CardOf, ShowCard};
use crate::results::{RESULTS_WAIT, or_default};
use crate::{Catalog, CatalogError};

/// How many of each kind there is room for.
const MOST: usize = 6;

/// The user's own shows under some words, the best match first.
#[derive(Debug, Clone, Default, Serialize, TS)]
#[ts(export)]
pub struct OwnResults {
    pub on_disk: Vec<ShowCard>,
    /// On one of the lists, and without a file.
    pub on_list: Vec<ShowCard>,
}

/// What AniList has under some words, the best match first.
#[derive(Debug, Clone, Default, Serialize, TS)]
#[ts(export)]
pub struct SearchResults {
    pub shows: Vec<ShowCard>,
    pub studios: Vec<StudioRef>,
    pub people: Vec<PersonRef>,
}

/// In small letters, with one space for all that is neither a letter nor a digit.
fn folded(text: &str) -> String {
    let small = text.to_lowercase();
    let words = small.split(|character: char| !character.is_alphanumeric());
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ")
}

/// How well a title fits: it begins with the words, a word of it does, or it has them all
/// somewhere. None when it does not.
fn fit(title: &str, wanted: &str) -> Option<u8> {
    let title = folded(title);
    if title.starts_with(wanted) {
        Some(0)
    } else if title.contains(&format!(" {wanted}")) {
        Some(1)
    } else if wanted.split(' ').all(|word| title.contains(word)) {
        Some(2)
    } else {
        None
    }
}

/// The best of `shows`, each group in the order it came in.
fn best(shows: Vec<OwnShow>, wanted: &str) -> (Vec<CardOf>, Vec<CardOf>) {
    let fitting = shows.into_iter().filter_map(|show| {
        let fits = show.titles.iter().filter_map(|title| fit(title, wanted));
        Some((fits.min()?, show.on_disk, show.id))
    });
    let mut fitting: Vec<(u8, bool, AnilistId)> = fitting.collect();
    fitting.sort_by_key(|(fit, ..)| *fit);
    let (on_disk, on_list): (Vec<_>, Vec<_>) =
        fitting.into_iter().partition(|(_, on_disk, _)| *on_disk);
    let first = |found: Vec<(u8, bool, AnilistId)>| {
        let ids = found.into_iter().take(MOST);
        ids.map(|(.., id)| CardOf::from(id)).collect()
    };
    (first(on_disk), first(on_list))
}

impl Catalog {
    /// The shows on this computer and on the lists whose titles have these words. Asks nobody.
    pub async fn search_own(&self, text: &str) -> Result<OwnResults, CatalogError> {
        let wanted = folded(text);
        if wanted.is_empty() {
            return Ok(OwnResults::default());
        }
        let (on_disk, on_list) = best(self.database.own_shows().await?, &wanted);
        Ok(OwnResults {
            on_disk: self.cards(&on_disk).await?,
            on_list: self.cards(&on_list).await?,
        })
    }

    /// Shows, studios and people, all in one request. None when another search began before this
    /// one was answered: it is not waited for any more, and not sent if its turn had not come.
    pub async fn search(&self, text: &str) -> Result<Option<SearchResults>, CatalogError> {
        self.searches.send_replace(());
        let mut searches = self.searches.subscribe();
        let text = text.trim();
        if text.is_empty() {
            return Ok(Some(SearchResults::default()));
        }
        tokio::select! {
            biased;
            _ = searches.changed() => Ok(None),
            found = self.search_all(text) => found.map(Some),
        }
    }

    async fn search_all(&self, text: &str) -> Result<SearchResults, CatalogError> {
        let asking = self.within(RESULTS_WAIT, async |anilist| {
            anilist.search(text, MOST, Priority::Visible).await
        });
        let found = asking.await?;
        // A show that is opened from here is drawn at once.
        or_default(
            self.database
                .put_listed_shows(&found.shows, unix_now())
                .await,
        );
        let shows: Vec<CardOf> = found
            .shows
            .iter()
            .map(|show| show.anilist_id.into())
            .collect();
        Ok(SearchResults {
            shows: self.listed_cards(&shows).await?,
            studios: found.studios,
            people: found.people,
        })
    }
}
