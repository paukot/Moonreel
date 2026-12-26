// SPDX-License-Identifier: GPL-3.0-or-later

//! Continue watching: worked out from what was watched, never stored
//! (docs/07-data-and-storage.md, Rules the schema cannot express).

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use serde::Serialize;
use sqlx::{FromRow, SqliteConnection};
use ts_rs::TS;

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Airing {
    pub episode: u32,
    pub at: i64,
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

#[derive(FromRow)]
struct Row {
    episode: String,
    episode_sort: f64,
    position_s: f64,
    duration_s: Option<f64>,
    watched: bool,
    watched_at: Option<i64>,
    mode: Option<String>,
    updated_at: i64,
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
        let shows: Vec<Show> = sqlx::query_as(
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
             ORDER BY p.last_at DESC, p.anilist_id",
        )
        .bind(now - i64::from(days) * SECONDS_A_DAY)
        .fetch_all(&mut *reader)
        .await?;

        let mut found = Vec::new();
        for show in shows {
            let id = show.anilist_id;
            let rows: Vec<Row> = sqlx::query_as(
                "SELECT episode, episode_sort, position_s, duration_s, watched, watched_at, mode,
                        updated_at
                 FROM watch_progress WHERE anilist_id = ? ORDER BY updated_at DESC",
            )
            .bind(id.0)
            .fetch_all(&mut *reader)
            .await?;
            let last = last_watched(&rows);
            let watched_in = match last {
                Some(last) => mode(last, &rows),
                None => rows.iter().find_map(|row| row.mode.as_deref()),
            };
            let begun = started(&rows, last);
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
                // Nothing of it was watched, only opened.
                (None, None) => continue,
                (None, Some(last)) => {
                    let list = episode_list(&mut reader, id, watched_in).await?;
                    let unstarted = |episode, listed| ContinueEpisode {
                        episode,
                        seconds: 0.0,
                        duration: None,
                        listed,
                    };
                    match after(&list, last, &rows) {
                        Some(episode) => Some(unstarted(episode, true)),
                        // The stored list may be older than what has aired since.
                        None => {
                            let number = following(last, &rows);
                            awaited = show.awaits(number, now);
                            show.is_out(number, now)
                                .then(|| unstarted(EpisodeNumber(number.to_string()), false))
                        }
                    }
                }
            };
            if next.is_none() && is_over(&show, &rows) {
                continue;
            }
            let new = next
                .as_ref()
                .filter(|next| next.seconds <= 0.0)
                .zip(last.and_then(|last| last.watched_at))
                .and_then(|(next, watched_at)| {
                    let aired = aired_at(&show, &next.episode)?;
                    Some(aired > watched_at && aired <= now)
                })
                .unwrap_or(false);
            found.push(ContinueShow {
                anilist_id: id,
                next,
                mode: match played_in {
                    Some("sub") => Some(Mode::Sub),
                    Some("dub") => Some(Mode::Dub),
                    _ => None,
                },
                new,
                awaited,
            });
        }
        // Stable, so each part keeps its order.
        found.sort_by_key(|show| show.next.is_none());
        Ok(found)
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

/// The source's list for the mode that was watched, or else the newest one of the show.
async fn episode_list(
    connection: &mut SqliteConnection,
    id: AnilistId,
    mode: Option<&str>,
) -> Result<Vec<EpisodeNumber>, sqlx::Error> {
    let list: Option<String> = sqlx::query_scalar(
        "SELECT episodes FROM source_episodes WHERE anilist_id = ?
         ORDER BY mode IN ('any', coalesce(?, 'any')) DESC, fetched_at DESC LIMIT 1",
    )
    .bind(id.0)
    .bind(mode)
    .fetch_optional(connection)
    .await?;
    Ok(list
        .and_then(|list| serde_json::from_str(&list).ok())
        .unwrap_or_default())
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
    let mut number = last.episode_sort as u32 + 1;
    while is_watched(number) {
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
