// SPDX-License-Identifier: GPL-3.0-or-later

//! Sums over what was watched here (docs/02-screens-and-flows.md, Statistics).

use moonreel_common::ids::AnilistId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::shows::not_flagged;
use crate::{Database, StorageError};

const DAY_S: i64 = 24 * 60 * 60;
/// 53 weeks, so that a year of whole weeks is always there.
const DAYS_SHOWN: i64 = 371;

/// How far back the sums go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum StatsRange {
    /// 30 days.
    Month,
    /// 365 days.
    Year,
    All,
}

impl StatsRange {
    fn begins(self, now: i64) -> i64 {
        match self {
            Self::Month => now - 30 * DAY_S,
            Self::Year => now - 365 * DAY_S,
            Self::All => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct DayWatched {
    /// Where the user is: `2026-12-30`.
    pub day: String,
    pub seconds: f64,
}

/// The time that went to one genre, format, studio or year.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct TimeShare {
    pub name: String,
    pub seconds: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ScoreShare {
    /// 10 to 100, in tens. What lies between counts for the higher one.
    pub score: u32,
    pub shows: u32,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, TS)]
#[ts(export)]
pub struct WatchStats {
    pub seconds: f64,
    pub episodes: u32,
    pub shows: u32,
    /// Shows of the list that were completed.
    pub finished: u32,
    /// Days in a row up to today, or to yesterday while nothing was watched today.
    pub streak: u32,
    pub longest_streak: u32,
    /// The days of the last 53 weeks on which something was watched, whatever the range.
    pub days: Vec<DayWatched>,
    /// The ten with the most time of each, that one first.
    pub genres: Vec<TimeShare>,
    pub formats: Vec<TimeShare>,
    pub studios: Vec<TimeShare>,
    pub years: Vec<TimeShare>,
    /// The user's own, of the whole list, whatever the range.
    pub scores: Vec<ScoreShare>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShowWatched {
    pub anilist_id: AnilistId,
    pub seconds: f64,
    pub episodes: u32,
}

/// The seconds of each value that `$from` finds for a show `s`.
macro_rules! time_by {
    ($name:literal, $from:literal) => {
        concat!(
            "SELECT ",
            $name,
            " AS name, sum(w.seconds) AS seconds FROM
               (SELECT anilist_id, sum(seconds_watched) AS seconds FROM history_events
                WHERE started_at >= ? GROUP BY anilist_id) AS w
             JOIN shows AS s ON s.anilist_id = w.anilist_id ",
            $from,
            " WHERE NOT s.is_adult AND ",
            $name,
            " IS NOT NULL GROUP BY 1 ORDER BY 2 DESC, 1 LIMIT 10"
        )
    };
}

impl Database {
    pub async fn watch_stats(
        &self,
        range: StatsRange,
        now: i64,
    ) -> Result<WatchStats, StorageError> {
        let from = range.begins(now);
        let (seconds, episodes, shows): (f64, u32, u32) = sqlx::query_as(
            "SELECT coalesce(sum(seconds), 0.0), count(*), count(DISTINCT anilist_id) FROM
               (SELECT anilist_id, sum(seconds_watched) AS seconds FROM history_events
                WHERE started_at >= ? GROUP BY anilist_id, episode)",
        )
        .bind(from)
        .fetch_one(self.reader())
        .await?;
        let finished = sqlx::query_scalar(
            "SELECT count(*) FROM library_entries WHERE status IN ('completed', 'rewatching')
               AND (?1 = 0 OR finished_on >= date(?1, 'unixepoch', 'localtime'))",
        )
        .bind(from)
        .fetch_one(self.reader())
        .await?;
        let days = sqlx::query_as(
            "SELECT date(started_at, 'unixepoch', 'localtime') AS day, sum(seconds_watched)
             FROM history_events WHERE started_at >= ? GROUP BY day ORDER BY day",
        )
        .bind(now - DAYS_SHOWN * DAY_S)
        .fetch_all(self.reader())
        .await?
        .into_iter()
        .map(|(day, seconds)| DayWatched { day, seconds })
        .collect();
        let (streak, longest_streak) = self.streaks(now).await?;
        let scores = sqlx::query_as(
            "SELECT (score + 9) / 10 * 10, count(*) FROM library_entries
             WHERE score > 0 GROUP BY 1 ORDER BY 1",
        )
        .fetch_all(self.reader())
        .await?
        .into_iter()
        .map(|(score, shows)| ScoreShare { score, shows })
        .collect();

        Ok(WatchStats {
            seconds,
            episodes,
            shows,
            finished,
            streak,
            longest_streak,
            days,
            genres: self
                .time_shares(time_by!("g.value", "JOIN json_each(s.genres) AS g"), from)
                .await?,
            formats: self.time_shares(time_by!("s.format", ""), from).await?,
            studios: self
                .time_shares(
                    time_by!(
                        "json_extract(o.value, '$.name')",
                        "JOIN json_each(s.detail_extra_json, '$.studios') AS o"
                    ),
                    from,
                )
                .await?,
            years: self
                .time_shares(time_by!("CAST(s.season_year AS TEXT)", ""), from)
                .await?,
            scores,
        })
    }

    async fn time_shares(
        &self,
        sql: &'static str,
        from: i64,
    ) -> Result<Vec<TimeShare>, StorageError> {
        let rows: Vec<(String, f64)> = sqlx::query_as(sql)
            .bind(from)
            .fetch_all(self.reader())
            .await?;
        Ok(rows
            .into_iter()
            .map(|(name, seconds)| TimeShare { name, seconds })
            .collect())
    }

    /// The one that goes on, and the longest ever.
    async fn streaks(&self, now: i64) -> Result<(u32, u32), StorageError> {
        // Days are counted, so that a month or a clock change breaks no row.
        let days: Vec<i64> = sqlx::query_scalar(
            "SELECT DISTINCT CAST(julianday(date(started_at, 'unixepoch', 'localtime')) AS INTEGER)
             FROM history_events ORDER BY 1",
        )
        .fetch_all(self.reader())
        .await?;
        let today: i64 = sqlx::query_scalar(
            "SELECT CAST(julianday(date(?, 'unixepoch', 'localtime')) AS INTEGER)",
        )
        .bind(now)
        .fetch_one(self.reader())
        .await?;
        let (mut last, mut row, mut longest) = (None, 0, 0);
        for day in days {
            row = if last == Some(day - 1) { row + 1 } else { 1 };
            longest = longest.max(row);
            last = Some(day);
        }
        let goes_on = last.is_some_and(|last| last >= today - 1);
        Ok((if goes_on { row } else { 0 }, longest))
    }

    /// The ten shows with the most time, that one first.
    pub async fn most_watched(
        &self,
        range: StatsRange,
        now: i64,
    ) -> Result<Vec<ShowWatched>, StorageError> {
        let rows: Vec<(u32, f64, u32)> = sqlx::query_as(concat!(
            "SELECT anilist_id, sum(seconds_watched), count(DISTINCT episode)
             FROM history_events WHERE started_at >= ? AND ",
            not_flagged!("anilist_id"),
            " GROUP BY anilist_id ORDER BY 2 DESC, 1 LIMIT 10"
        ))
        .bind(range.begins(now))
        .fetch_all(self.reader())
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, seconds, episodes)| ShowWatched {
                anilist_id: AnilistId(id),
                seconds,
                episodes,
            })
            .collect())
    }
}
