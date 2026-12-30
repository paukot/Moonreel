// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_common::ids::AnilistId;
use moonreel_storage::Database;
use sqlx::ConnectOptions;
use sqlx::sqlite::SqliteConnectOptions;
use tempfile::TempDir;

const SHOW: AnilistId = AnilistId(7);

#[tokio::test]
async fn a_choice_settles_a_guess_and_drops_its_episode_list() {
    let folder = TempDir::new().unwrap();
    let file = folder.path().join("test.db");
    let database = Database::open(&file).await.unwrap();
    let options = SqliteConnectOptions::new().filename(&file);
    let mut plain = options.connect().await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO source_refs (anilist_id, provider, kind, query, result_index, source_title,
                                  confidence, needs_check, updated_at)
           VALUES (7, 'made-up', 'fallback', 'q', 3, 'Title', 0.97, 1, 1);
         INSERT INTO source_episodes VALUES (7, 'made-up', 'any', '[\"1\"]', 1);",
    )
    .execute(&mut plain)
    .await
    .unwrap();
    let guess = database.latest_source(SHOW).await.unwrap().unwrap();
    assert!(guess.is_guess() && guess.needs_check);

    database.choose_source(SHOW, &guess).await.unwrap();

    let chosen = database.source_of(SHOW, "made-up").await.unwrap().unwrap();
    assert!(chosen.manual && !chosen.is_guess() && !chosen.needs_check);
    assert_eq!((chosen.title(), chosen.updated_at), ("Title", 1));
    let lists = sqlx::query_scalar("SELECT count(*) FROM source_episodes");
    let lists: i64 = lists.fetch_one(&mut plain).await.unwrap();
    assert_eq!(lists, 0);
}
