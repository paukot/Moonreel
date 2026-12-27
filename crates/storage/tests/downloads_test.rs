// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref};
use moonreel_storage::settings::SubtitleHandling;
use moonreel_storage::{
    Conflict, Database, DownloadRow, DownloadState, DownloadTool, FileSubtitles, Incomplete,
    NewDownload, NewFile, Placing, SubtitleWarning,
};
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
        target_path: "/videos/Show/Show Episode 1.mp4".into(),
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
    row.mode = Mode::Sub;
    row.temp_dir = "/other".into();
    row.target_path = "/other/Show.mp4".into();
    row.placing = Some(Placing {
        size_bytes: 9,
        subtitles: FileSubtitles::Sidecar,
        sidecar: Some("Show.en.vtt".into()),
        incomplete: Some(Incomplete {
            found_s: 60.5,
            expected_s: 1440.0,
        }),
    });
    row.subtitle_warning = Some(SubtitleWarning::KeptBeside);
    row.was_invalid = true;
    row.keeps_anyway = true;
    row.conflict = Some(Conflict::Replace);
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

fn file(show: u32, episode: &str, path: &str) -> NewFile {
    NewFile {
        anilist_id: AnilistId(show),
        title: "Show".into(),
        episode: EpisodeNumber(episode.into()),
        mode: Mode::Dub,
        path: path.into(),
        size_bytes: 5,
        quality: Some("720p".into()),
        subtitles: FileSubtitles::Embedded,
        sidecar: None,
        incomplete: None,
    }
}

#[tokio::test]
async fn a_completed_job_and_its_file_are_stored_together() {
    let folder = TempDir::new().unwrap();
    let database = open(&folder).await;
    let mut row = database
        .add_downloads(&[job("1")], 5)
        .await
        .unwrap()
        .remove(0);
    row.state = DownloadState::Completed;
    let new = NewFile {
        subtitles: FileSubtitles::Sidecar,
        sidecar: Some("a.en.vtt".into()),
        incomplete: Some(Incomplete {
            found_s: 60.5,
            expected_s: 1440.0,
        }),
        ..file(7, "1", "/v/a.mp4")
    };
    database.complete_download(&row, &new, 9).await.unwrap();

    assert_eq!(database.downloads().await.unwrap(), [row.clone()]);
    let stored = database
        .downloaded_file(AnilistId(7), &EpisodeNumber("1".into()), Mode::Dub)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (&stored.file, stored.missing, stored.added_at),
        (&new, false, 9)
    );
    assert_eq!(
        database.download_file(stored.id).await.unwrap(),
        Some(stored.clone())
    );

    // The next file of the episode takes the place of this one, as a row of its own.
    database.set_file_found(stored.id, None).await.unwrap();
    let again = file(7, "1", "/v/b.mp4");
    database.complete_download(&row, &again, 10).await.unwrap();
    database.set_file_found(stored.id, None).await.unwrap();
    let files = database.download_files(None).await.unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!((&files[0].file, files[0].missing), (&again, false));
    assert_ne!(files[0].id, stored.id);
}

#[tokio::test]
async fn a_file_that_is_gone_is_marked_until_it_is_back() {
    let folder = TempDir::new().unwrap();
    let database = open(&folder).await;
    for new in [
        file(7, "10", "/v/10.mp4"),
        file(7, "2", "/v/2.mp4"),
        file(8, "1", "/v/1.mp4"),
    ] {
        let queued = NewDownload {
            anilist_id: new.anilist_id,
            ..job(&new.episode.0)
        };
        let added = database.add_downloads(&[queued], 5).await;
        let row = added.unwrap().remove(0);
        database.complete_download(&row, &new, 9).await.unwrap();
    }
    let files = database.download_files(Some(AnilistId(7))).await.unwrap();
    let episodes: Vec<_> = files
        .iter()
        .map(|one| one.file.episode.0.as_str())
        .collect();
    assert_eq!(episodes, ["2", "10"]);

    database.set_file_found(files[0].id, None).await.unwrap();
    assert!(
        database
            .download_file(files[0].id)
            .await
            .unwrap()
            .unwrap()
            .missing
    );
    database
        .set_file_found(files[0].id, Some(77))
        .await
        .unwrap();
    let back = database.download_file(files[0].id).await.unwrap().unwrap();
    assert_eq!((back.missing, back.file.size_bytes), (false, 77));

    database.delete_download_file(files[0].id).await.unwrap();
    assert_eq!(database.download_files(None).await.unwrap().len(), 2);
}

async fn plain(folder: &TempDir) -> sqlx::SqliteConnection {
    use sqlx::ConnectOptions;
    sqlx::sqlite::SqliteConnectOptions::new()
        .filename(folder.path().join("test.db"))
        .connect()
        .await
        .unwrap()
}
