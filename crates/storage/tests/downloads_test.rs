// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref};
use moonreel_storage::settings::SubtitleHandling;
use moonreel_storage::{Database, DownloadRow, DownloadState, DownloadTool, NewDownload};
use tempfile::TempDir;

async fn open(folder: &TempDir) -> Database {
    Database::open(&folder.path().join("test.db"))
        .await
        .unwrap()
}

fn job(episode: &str) -> NewDownload {
    NewDownload {
        anilist_id: AnilistId(7),
        title: "Show".into(),
        episode: EpisodeNumber(episode.into()),
        mode: Mode::Dub,
        quality: QualityPref::Height(720),
        subtitles: SubtitleHandling::Sidecar,
        temp_dir: "/videos/.moonreel-tmp".into(),
    }
}

fn ids(rows: &[DownloadRow]) -> Vec<i64> {
    rows.iter().map(|row| row.id).collect()
}

#[tokio::test]
async fn a_job_is_read_back_as_it_was_written() {
    let folder = TempDir::new().unwrap();
    let database = open(&folder).await;
    let mut rows = database
        .add_downloads(&[job("1"), job("12.5")], 5)
        .await
        .unwrap();
    assert_eq!(database.downloads().await.unwrap(), rows);
    assert_eq!(rows[1].episode, EpisodeNumber("12.5".into()));
    assert_eq!(rows[1].state, DownloadState::Queued);

    let row = &mut rows[0];
    row.title = "Other".into();
    row.state = DownloadState::Failed;
    row.tool = Some(DownloadTool::YtDlp);
    row.received_bytes = 9;
    row.total_bytes = Some(u64::MAX >> 1);
    row.quality_actual = Some("720p".into());
    row.attempts = 4;
    row.error_code = Some("downloads.tool_failed".into());
    row.error_params = Some("{}".into());
    row.not_before = Some(77);
    row.downloaded = true;
    database.save_download(row, 6).await.unwrap();

    assert_eq!(open(&folder).await.downloads().await.unwrap(), rows);
}

#[tokio::test]
async fn jobs_keep_the_order_they_were_put_in_and_new_ones_come_last() {
    let folder = TempDir::new().unwrap();
    let database = open(&folder).await;
    let rows = database
        .add_downloads(&[job("1"), job("2"), job("3")], 5)
        .await
        .unwrap();
    let [a, b, c] = ids(&rows)[..] else {
        unreachable!()
    };

    database.order_downloads(&[c, a, b]).await.unwrap();
    let new = database.add_downloads(&[job("4")], 5).await.unwrap()[0].id;
    database.delete_download(a).await.unwrap();

    assert_eq!(ids(&database.downloads().await.unwrap()), [c, b, new]);
}

#[tokio::test]
async fn only_what_was_running_goes_back_into_the_queue() {
    use DownloadState::*;
    let folder = TempDir::new().unwrap();
    let database = open(&folder).await;
    let states = [
        Queued,
        Resolving,
        Downloading,
        Finishing,
        Paused,
        Failed,
        Completed,
        Cancelled,
    ];
    let jobs = vec![job("1"); states.len()];
    for (mut row, state) in database
        .add_downloads(&jobs, 5)
        .await
        .unwrap()
        .into_iter()
        .zip(states)
    {
        row.state = state;
        database.save_download(&row, 5).await.unwrap();
    }

    database.requeue_downloads().await.unwrap();

    let after: Vec<_> = database.downloads().await.unwrap();
    let after: Vec<_> = after.iter().map(|row| row.state).collect();
    assert_eq!(
        after,
        [
            Queued, Queued, Queued, Queued, Paused, Failed, Completed, Cancelled
        ]
    );
}

#[tokio::test]
async fn a_row_that_cannot_be_read_does_not_hide_the_others() {
    let folder = TempDir::new().unwrap();
    let database = open(&folder).await;
    let rows = database
        .add_downloads(&[job("1"), job("2")], 5)
        .await
        .unwrap();
    let mut plain = plain(&folder).await;
    sqlx::query("UPDATE downloads SET state = 'moving' WHERE id = ?")
        .bind(rows[0].id)
        .execute(&mut plain)
        .await
        .unwrap();

    assert_eq!(ids(&database.downloads().await.unwrap()), [rows[1].id]);
}

async fn plain(folder: &TempDir) -> sqlx::SqliteConnection {
    use sqlx::ConnectOptions;
    sqlx::sqlite::SqliteConnectOptions::new()
        .filename(folder.path().join("test.db"))
        .connect()
        .await
        .unwrap()
}
