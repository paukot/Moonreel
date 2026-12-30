// SPDX-License-Identifier: GPL-3.0-or-later

//! Continue watching: worked out from what was watched, never stored
//! (docs/07-data-and-storage.md, Rules the schema cannot express).

use std::collections::HashMap;

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqliteConnection};
use ts_rs::TS;

use crate::shows::{id_list, not_flagged};
use crate::sources::mode_named;
use crate::{Database, StorageError};

const SECONDS_A_DAY: i64 = 24 * 60 * 60;
const SECONDS_A_WEEK: i64 = 7 * SECONDS_A_DAY;

/// A show the user is in the middle of.
#[derive(Debug, Clone, PartialEq)]
pub struct ContinueShow {
    pub anilist_id: AnilistId,
    /// None when no episode after the last watched one is known to be out.
    pub next: Option<ContinueEpisode>,
    /// For the play button: the mode of the started episode, else the one the show was watched
    /// in.
    pub mode: Option<Mode>,
    /// Whether the next episode came out after the last watched one was finished.
    pub new: bool,
    /// The airing a show without a next episode waits for, when AniList has named one.
    pub awaited: Option<Airing>,
}

/// An episode that is still to air, and when it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Airing {
    pub episode: u32,
    pub at: i64,
}

/// Where a show on a list is gone on with.
#[derive(Debug, Clone, PartialEq)]
pub struct UpNext {
    pub anilist_id: AnilistId,
    pub next: Option<ContinueEpisode>,
    pub mode: Option<Mode>,
    pub new: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContinueEpisode {
    pub episode: EpisodeNumber,
    /// 0 for an episode that was not started.
    pub seconds: f64,
    pub duration: Option<f64>,
    /// Whether the source has been seen to have it. One that is only known to have aired is not.
    pub listed: bool,
}

#[derive(FromRow)]
struct Show {
    #[sqlx(try_from = "u32")]
    anilist_id: AnilistId,
    is_finished: bool,
    episodes_total: Option<u32>,
    next_airing_episode: Option<u32>,
    next_airing_at: Option<i64>,
}

/// A show on a list, with what its list entry has counted.
#[derive(FromRow)]
struct Listed {
    #[sqlx(flatten)]
    show: Show,
    counted: u32,
}

#[derive(FromRow)]
struct Row {
    #[sqlx(try_from = "u32")]
    anilist_id: AnilistId,
    episode: String,
    episode_sort: f64,
    position_s: f64,
    duration_s: Option<f64>,
    watched: bool,
    watched_at: Option<i64>,
    mode: Option<String>,
    updated_at: i64,
}

/// A list of episodes a source gave.
#[derive(FromRow)]
struct SourceList {
    #[sqlx(try_from = "u32")]
    anilist_id: AnilistId,
    mode: String,
    episodes: String,
}

/// What is kept of the episodes of some shows. Read for all of them at once, so that a long
/// list costs as many queries as a short one.
struct Episodes {
    /// The newest first.
    rows: HashMap<AnilistId, Vec<Row>>,
    /// The newest first.
    lists: HashMap<AnilistId, Vec<SourceList>>,
}

impl Database {
    /// The shows watched in the last `days` days, the newest first. Those that wait for a new
    /// episode come after all others.
    pub async fn continue_watching(
        &self,
        days: u16,
        now: i64,
    ) -> Result<Vec<ContinueShow>, StorageError> {
        // One state of the database for all queries.
        let mut reader = self.reader().begin().await?;
        let shows: Vec<Show> = sqlx::query_as(concat!(
            "SELECT p.anilist_id, coalesce(s.status = 'FINISHED', 0) AS is_finished,
                    s.episodes_total, s.next_airing_episode, s.next_airing_at
             FROM (SELECT anilist_id, max(updated_at) AS last_at FROM watch_progress
                   GROUP BY anilist_id) AS p
             LEFT JOIN shows AS s ON s.anilist_id = p.anilist_id
             LEFT JOIN library_entries AS l ON l.anilist_id = p.anilist_id
             LEFT JOIN continue_hidden AS h ON h.anilist_id = p.anilist_id
             WHERE p.last_at >= ?
               AND coalesce(l.status, '') NOT IN ('completed', 'dropped')
               AND (h.hidden_at IS NULL OR h.hidden_at < p.last_at)
               AND ",
            not_flagged!("p.anilist_id"),
            " ORDER BY p.last_at DESC, p.anilist_id"
        ))
        .bind(now - i64::from(days) * SECONDS_A_DAY)
        .fetch_all(&mut *reader)
        .await?;

        let ids: Vec<AnilistId> = shows.iter().map(|show| show.anilist_id).collect();
        let episodes = Episodes::of(&mut reader, &ids).await?;

        let mut found = Vec::new();
        for show in shows {
            let rows = episodes.rows(show.anilist_id);
            // Nothing of it was watched, only opened.
            if last_watched(rows).is_none() && started(rows, None).is_none() {
                continue;
            }
            let standing = standing(&show, &episodes, now);
            if standing.next.is_none() && is_over(&show, rows) {
                continue;
            }
            found.push(standing);
        }
        // Stable, so each part keeps its order.
        found.sort_by_key(|show| show.next.is_none());
        Ok(found)
    }

    /// The episode each of these shows is gone on with, in their order. It is the one of
    /// Continue watching, and also there for a show that was not watched lately, or not at all:
    /// that one begins after what its list entry has counted.
    pub async fn up_next(&self, ids: &[AnilistId], now: i64) -> Result<Vec<UpNext>, StorageError> {
        let mut reader = self.reader().begin().await?;
        let shows: Vec<Listed> = sqlx::query_as(
            "SELECT j.value AS anilist_id, coalesce(s.status = 'FINISHED', 0) AS is_finished,
                    s.episodes_total, s.next_airing_episode, s.next_airing_at,
                    coalesce(l.progress, 0) AS counted
             FROM json_each(?) AS j
             LEFT JOIN shows AS s ON s.anilist_id = j.value
             LEFT JOIN library_entries AS l ON l.anilist_id = j.value
             ORDER BY j.key",
        )
        .bind(id_list(ids))
        .fetch_all(&mut *reader)
        .await?;
        let episodes = Episodes::of(&mut reader, ids).await?;
        let found = shows.iter().map(|Listed { show, counted }| {
            let rows = episodes.rows(show.anilist_id);
            if last_watched(rows).is_some() || started(rows, None).is_some() {
                let standing = standing(show, &episodes, now);
                UpNext {
                    anilist_id: show.anilist_id,
                    next: standing.next,
                    mode: standing.mode,
                    new: standing.new,
                }
            } else {
                UpNext {
                    anilist_id: show.anilist_id,
                    next: unwatched_from(show, &episodes, *counted, now),
                    mode: None,
                    new: false,
                }
            }
        });
        Ok(found.collect())
    }

    /// Takes a show out of Continue watching until it is watched again.
    pub async fn hide_from_continue(&self, id: AnilistId, now: i64) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO continue_hidden (anilist_id, hidden_at) VALUES (?, ?)
             ON CONFLICT (anilist_id) DO UPDATE SET hidden_at = excluded.hidden_at",
        )
        .bind(id.0)
        .bind(now)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }
}

impl Episodes {
    async fn of(connection: &mut SqliteConnection, ids: &[AnilistId]) -> Result<Self, sqlx::Error> {
        let ids = id_list(ids);
        let of_shows: Vec<Row> = sqlx::query_as(
            "SELECT anilist_id, episode, episode_sort, position_s, duration_s, watched,
                    watched_at, mode, updated_at
             FROM watch_progress WHERE anilist_id IN (SELECT value FROM json_each(?))
             ORDER BY anilist_id, updated_at DESC",
        )
        .bind(&ids)
        .fetch_all(&mut *connection)
        .await?;
        let of_sources: Vec<SourceList> = sqlx::query_as(
            "SELECT anilist_id, mode, episodes FROM source_episodes
             WHERE anilist_id IN (SELECT value FROM json_each(?))
             ORDER BY anilist_id, fetched_at DESC",
        )
        .bind(&ids)
        .fetch_all(connection)
        .await?;
        let mut rows: HashMap<AnilistId, Vec<Row>> = HashMap::new();
        for row in of_shows {
            rows.entry(row.anilist_id).or_default().push(row);
        }
        let mut lists: HashMap<AnilistId, Vec<SourceList>> = HashMap::new();
        for list in of_sources {
            lists.entry(list.anilist_id).or_default().push(list);
        }
        Ok(Self { rows, lists })
    }

    fn rows(&self, id: AnilistId) -> &[Row] {
        self.rows.get(&id).map_or(&[], Vec::as_slice)
    }

    /// The source's list for the mode that was watched, or else the newest one of the show.
    fn listed(&self, id: AnilistId, mode: Option<&str>) -> Vec<EpisodeNumber> {
        let lists = self.lists.get(&id).map_or(&[][..], Vec::as_slice);
        let of_mode = |list: &&SourceList| list.mode == "any" || Some(&*list.mode) == mode;
        lists
            .iter()
            .find(of_mode)
            .or(lists.first())
            .and_then(|list| serde_json::from_str(&list.episodes).ok())
            .unwrap_or_default()
    }
}

/// Where a show with a watched or a started episode stands.
fn standing(show: &Show, episodes: &Episodes, now: i64) -> ContinueShow {
    let rows = episodes.rows(show.anilist_id);
    let last = last_watched(rows);
    let watched_in = match last {
        Some(last) => mode(last, rows),
        None => rows.iter().find_map(|row| row.mode.as_deref()),
    };
    let begun = started(rows, last);
    // A started episode is gone on with as it was started.
    let played_in = begun.and_then(|row| row.mode.as_deref()).or(watched_in);
    let mut awaited = None;
    let next = match (begun, last) {
        (Some(row), _) => Some(ContinueEpisode {
            episode: EpisodeNumber(row.episode.clone()),
            seconds: row.position_s,
            duration: row.duration_s,
            listed: true,
        }),
        (None, None) => None,
        (None, Some(last)) => {
            let list = episodes.listed(show.anilist_id, watched_in);
            match after(&list, last, rows) {
                Some(episode) => Some(unstarted(episode, true)),
                // The stored list may be older than what has aired since.
                None => {
                    let number = following(last, rows);
                    awaited = show.awaits(number, now);
                    show.is_out(number, now)
                        .then(|| unstarted(EpisodeNumber(number.to_string()), false))
                }
            }
        }
    };
    let new = next
        .as_ref()
        .filter(|next| next.seconds <= 0.0)
        .zip(last.and_then(|last| last.watched_at))
        .and_then(|(next, watched_at)| {
            let aired = aired_at(show, &next.episode)?;
            Some(aired > watched_at && aired <= now)
        })
        .unwrap_or(false);
    ContinueShow {
        anilist_id: show.anilist_id,
        next,
        mode: played_in.and_then(mode_named),
        new,
        awaited,
    }
}

/// The first episode of a show of which no mark and no position is kept, after `counted` of
/// them: the list of the source says it, or AniList that the next number is out.
fn unwatched_from(
    show: &Show,
    episodes: &Episodes,
    counted: u32,
    now: i64,
) -> Option<ContinueEpisode> {
    let listed = episodes
        .listed(show.anilist_id, None)
        .into_iter()
        // A list may begin below 1, which a show nothing was watched of still begins with.
        .find(|episode| counted == 0 || episode.sort_value() > f64::from(counted));
    match listed {
        Some(episode) => Some(unstarted(episode, true)),
        None => {
            let number = counted.saturating_add(1);
            show.is_out(number, now)
                .then(|| unstarted(EpisodeNumber(number.to_string()), false))
        }
    }
}

fn unstarted(episode: EpisodeNumber, listed: bool) -> ContinueEpisode {
    ContinueEpisode {
        episode,
        seconds: 0.0,
        duration: None,
        listed,
    }
}

/// By time, so that going back to an earlier episode counts. Of episodes marked together it is
/// the last one.
fn last_watched(rows: &[Row]) -> Option<&Row> {
    rows.iter().filter(|row| row.watched).max_by(|a, b| {
        a.watched_at
            .cmp(&b.watched_at)
            .then(a.episode_sort.total_cmp(&b.episode_sort))
    })
}

/// The mode the show is watched in. A mark set by hand has none, so an older one tells it.
fn mode<'a>(last: &'a Row, rows: &'a [Row]) -> Option<&'a str> {
    let watched = rows.iter().filter(|row| row.watched);
    std::iter::once(last)
        .chain(watched)
        .find_map(|row| row.mode.as_deref())
}

/// The episode to go on with. One that was left for a later one, which was then watched, is
/// not in progress any more. `rows` has the newest first.
fn started<'a>(rows: &'a [Row], last: Option<&Row>) -> Option<&'a Row> {
    rows.iter().find(|row| {
        !row.watched
            && row.position_s > 0.0
            && last.is_none_or(|last| {
                row.episode_sort > last.episode_sort || Some(row.updated_at) > last.watched_at
            })
    })
}

/// The first episode after the last watched one that is not watched itself.
fn after(list: &[EpisodeNumber], last: &Row, rows: &[Row]) -> Option<EpisodeNumber> {
    let is_watched = |episode: &EpisodeNumber| {
        rows.iter()
            .any(|row| row.watched && row.episode == episode.0)
    };
    // The list may have lost the episode, so its place does not say where to go on.
    list.iter()
        .find(|episode| episode.sort_value() > last.episode_sort && !is_watched(episode))
        .cloned()
}

/// The first whole episode after the last watched one that is not watched itself.
fn following(last: &Row, rows: &[Row]) -> u32 {
    let is_watched = |number: u32| {
        let number = number.to_string();
        rows.iter().any(|row| row.watched && row.episode == number)
    };
    // One that is no number sorts last, and nothing follows it.
    let mut number = (last.episode_sort as u32).saturating_add(1);
    while number < u32::MAX && is_watched(number) {
        number += 1;
    }
    number
}

impl Show {
    /// The airing of the episode, while it is the next one AniList names and still to come.
    fn awaits(&self, number: u32, now: i64) -> Option<Airing> {
        let at = self.next_airing_at.filter(|at| *at > now)?;
        (self.next_airing_episode? == number).then_some(Airing {
            episode: number,
            at,
        })
    }

    /// Whether what is stored of AniList shows that the episode has come out.
    fn is_out(&self, number: u32, now: i64) -> bool {
        match self.next_airing_episode {
            Some(next) => {
                number < next || (number == next && self.next_airing_at.is_some_and(|at| at <= now))
            }
            None => self.is_finished && self.episodes_total.is_some_and(|all| number <= all),
        }
    }
}

/// When an episode came out, from the next airing that is stored. Earlier episodes are taken to
/// be a week apart each: a break makes this later than the truth, never earlier.
fn aired_at(show: &Show, episode: &EpisodeNumber) -> Option<i64> {
    let number: u32 = episode.0.parse().ok()?;
    let weeks = show.next_airing_episode?.checked_sub(number)?;
    Some(show.next_airing_at? - i64::from(weeks) * SECONDS_A_WEEK)
}

/// Whether the last episode of a finished show was watched: nothing will follow.
fn is_over(show: &Show, rows: &[Row]) -> bool {
    show.is_finished
        && show.episodes_total.is_some_and(|total| {
            rows.iter()
                .any(|row| row.watched && row.episode_sort >= f64::from(total))
        })
}
