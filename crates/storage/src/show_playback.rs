// SPDX-License-Identifier: GPL-3.0-or-later

//! How the user plays a show (docs/07-data-and-storage.md): kept for each, so that the next
//! episode begins as the last one was left.

use moonreel_common::ids::AnilistId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Database, StorageError};

/// A track, by what it says about itself: the number a player gives it differs from file to file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum TrackChoice {
    Off,
    Track {
        lang: Option<String>,
        title: Option<String>,
    },
}

/// What was never chosen is None.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ShowPlayback {
    pub audio: Option<TrackChoice>,
    pub subtitles: Option<TrackChoice>,
    /// In seconds.
    pub subtitle_delay: Option<f64>,
    pub speed: Option<f64>,
}

type Row = (Option<String>, Option<String>, Option<f64>, Option<f64>);

/// A choice that cannot be read counts as none.
fn read(text: Option<String>) -> Option<TrackChoice> {
    serde_json::from_str(&text?).ok()
}

fn written(choice: Option<&TrackChoice>) -> Option<String> {
    choice.map(|choice| serde_json::json!(choice).to_string())
}

impl Database {
    /// None for a show nothing was chosen for.
    pub async fn show_playback(&self, id: AnilistId) -> Result<Option<ShowPlayback>, StorageError> {
        let row: Option<Row> = sqlx::query_as(
            "SELECT audio, subtitles, subtitle_delay, speed FROM show_playback_prefs
             WHERE anilist_id = ?",
        )
        .bind(id.0)
        .fetch_optional(self.reader())
        .await?;
        Ok(
            row.map(|(audio, subtitles, subtitle_delay, speed)| ShowPlayback {
                audio: read(audio),
                subtitles: read(subtitles),
                subtitle_delay,
                speed,
            }),
        )
    }

    pub async fn put_show_playback(
        &self,
        id: AnilistId,
        playback: &ShowPlayback,
        now: i64,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO show_playback_prefs
               (anilist_id, audio, subtitles, subtitle_delay, speed, updated_at)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT (anilist_id) DO UPDATE SET
               audio = excluded.audio, subtitles = excluded.subtitles,
               subtitle_delay = excluded.subtitle_delay, speed = excluded.speed,
               updated_at = excluded.updated_at",
        )
        .bind(id.0)
        .bind(written(playback.audio.as_ref()))
        .bind(written(playback.subtitles.as_ref()))
        .bind(playback.subtitle_delay)
        .bind(playback.speed)
        .bind(now)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    pub async fn delete_show_playback(&self, id: AnilistId) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM show_playback_prefs WHERE anilist_id = ?")
            .bind(id.0)
            .execute(self.writer()?)
            .await?;
        Ok(())
    }
}
