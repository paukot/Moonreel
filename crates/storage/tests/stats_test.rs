// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_common::ids::AnilistId;
use moonreel_storage::{Database, ScoreShare, ShowWatched, StatsRange, TimeShare, WatchStats};
use sqlx::ConnectOptions;
use sqlx::sqlite::SqliteConnectOptions;
use tempfile::TempDir;

const SHOWS: &str = r#"
INSERT INTO shows (anilist_id, title_romaji, format, season_year, genres, detail_extra_json,
                   is_adult, fetched_at) VALUES
  (1, 'One', 'TV', 2026, '["Action","Drama"]',
   '{"studios":[{"name":"Moss"},{"name":"Kelp"}]}', 0, 1),
  (2, 'Two', 'MOVIE', 2020, '["Drama"]', '{"studios":[{"name":"Kelp"}]}', 0, 1),
  (3, 'Three', 'OVA', NULL, '["Action"]', NULL, 1, 1);
"#;

/// Days before today, show, episode and seconds. Today is written at noon where the test runs.
const SITTINGS: [(i64, u32, &str, f64); 11] = [
    (0, 1, "1", 600.0),
    (0, 1, "1", 300.0),
    (1, 1, "2", 1200.0),
    (2, 2, "1", 3000.0),
    (10, 2, "2", 100.0),
    (11, 2, "2", 100.0),
    (12, 2, "2", 100.0),
    (13, 2, "2", 100.0),
    (40, 3, "1", 500.0),
    (400, 1, "3", 1000.0),
    (401, 9, "1", 250.0),
];

const ENTRIES: &str = "
INSERT INTO library_entries (anilist_id, status, progress, score, finished_on, created_at,
                             updated_at) VALUES
  (1, 'completed', 3, 85, '2026-12-25', 1, 1),
  (2, 'completed', 1, 90, '2020-01-01', 1, 1),
  (3, 'watching', 1, 5, NULL, 1, 1),
  (4, 'planning', 0, NULL, NULL, 1, 1);
";

async fn watched() -> (TempDir, Database, i64) {
    let folder = TempDir::new().unwrap();
    let file = folder.path().join("test.db");
    let database = Database::open(&file).await.unwrap();
    let mut plain = SqliteConnectOptions::new()
        .filename(&file)
        .connect()
        .await
        .unwrap();
    sqlx::raw_sql(SHOWS).execute(&mut plain).await.unwrap();
    sqlx::raw_sql(ENTRIES).execute(&mut plain).await.unwrap();
    for (days, show, episode, seconds) in SITTINGS {
        sqlx::query(
            "INSERT INTO history_events
               (anilist_id, episode, started_at, ended_at, seconds_watched, backend)
             SELECT ?1, ?2, at, at + 60, ?3, 'mpv'
             FROM (SELECT unixepoch('2026-12-30 12:00', ?4 || ' days', 'utc') AS at)",
        )
        .bind(show)
        .bind(episode)
        .bind(seconds)
        .bind(-days)
        .execute(&mut plain)
        .await
        .unwrap();
    }
    let now = sqlx::query_scalar("SELECT unixepoch('2026-12-30 13:00', 'utc')")
        .fetch_one(&mut plain)
        .await
        .unwrap();
    (folder, database, now)
}

fn shares(of: &[TimeShare]) -> Vec<(&str, f64)> {
    of.iter()
        .map(|share| (share.name.as_str(), share.seconds))
        .collect()
}

#[tokio::test]
async fn a_month_has_the_sums_of_its_sittings() {
    let (_folder, database, now) = watched().await;

    let stats = database.watch_stats(StatsRange::Month, now).await.unwrap();

    assert_eq!((stats.seconds, stats.episodes, stats.shows), (5500.0, 4, 2));
    assert_eq!(stats.finished, 1);
    assert_eq!((stats.streak, stats.longest_streak), (3, 4));
    assert_eq!(
        shares(&stats.genres),
        [("Drama", 5500.0), ("Action", 2100.0)]
    );
    assert_eq!(shares(&stats.formats), [("MOVIE", 3400.0), ("TV", 2100.0)]);
    assert_eq!(shares(&stats.studios), [("Kelp", 5500.0), ("Moss", 2100.0)]);
    assert_eq!(shares(&stats.years), [("2020", 3400.0), ("2026", 2100.0)]);
    let most = database.most_watched(StatsRange::Month, now).await.unwrap();
    let show = |id, seconds, episodes| ShowWatched {
        anilist_id: AnilistId(id),
        seconds,
        episodes,
    };
    assert_eq!(most, [show(2, 3400.0, 2), show(1, 2100.0, 2)]);
}

#[tokio::test]
async fn the_days_and_the_scores_do_not_follow_the_range() {
    let (_folder, database, now) = watched().await;

    let month = database.watch_stats(StatsRange::Month, now).await.unwrap();
    let all = database.watch_stats(StatsRange::All, now).await.unwrap();

    assert_eq!((all.seconds, all.episodes, all.shows), (7250.0, 7, 4));
    assert_eq!(all.finished, 2);
    // What lies further back than 53 weeks is left out.
    assert_eq!(all.days.len(), 8);
    let today = all.days.last().unwrap();
    assert_eq!((today.day.as_str(), today.seconds), ("2026-12-30", 900.0));
    let score = |score, shows| ScoreShare { score, shows };
    assert_eq!(all.scores, [score(10, 1), score(90, 2)]);
    assert_eq!((month.days, month.scores), (all.days, all.scores));
    // The time counts, the name of a flagged show and what it is made of do not.
    assert_eq!(shares(&all.genres), [("Drama", 6500.0), ("Action", 3100.0)]);
}

#[tokio::test]
async fn a_streak_waits_for_today_and_ends_after_a_day_without() {
    let (_folder, database, now) = watched().await;
    let streak = async |days: i64| {
        let at = now + days * 24 * 60 * 60;
        let stats = database.watch_stats(StatsRange::All, at).await.unwrap();
        stats.streak
    };

    assert_eq!(streak(1).await, 3);
    assert_eq!(streak(2).await, 0);
}

#[tokio::test]
async fn nothing_watched_is_all_zero() {
    let folder = TempDir::new().unwrap();
    let database = Database::open(&folder.path().join("test.db"))
        .await
        .unwrap();

    let stats = database.watch_stats(StatsRange::Year, 1).await.unwrap();

    assert_eq!(stats, WatchStats::default());
}
