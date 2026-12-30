// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_common::ids::AnilistId;
use moonreel_storage::{Database, ShowPlayback, TrackChoice};

const SHOW: AnilistId = AnilistId(7);

#[tokio::test]
async fn the_way_a_show_is_played_is_kept_until_it_is_forgotten() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("moonreel.db");
    let database = Database::open(&file).await.unwrap();
    assert_eq!(database.show_playback(SHOW).await.unwrap(), None);

    let mut playback = ShowPlayback {
        audio: Some(TrackChoice::Track {
            lang: Some("jpn".into()),
            title: None,
        }),
        subtitles: Some(TrackChoice::Off),
        ..ShowPlayback::default()
    };
    database
        .put_show_playback(SHOW, &playback, 1)
        .await
        .unwrap();
    playback.speed = Some(1.25);
    playback.subtitle_delay = Some(-0.5);
    database
        .put_show_playback(SHOW, &playback, 2)
        .await
        .unwrap();
    assert_eq!(database.show_playback(SHOW).await.unwrap(), Some(playback));

    database.delete_show_playback(SHOW).await.unwrap();
    assert_eq!(database.show_playback(SHOW).await.unwrap(), None);
}
