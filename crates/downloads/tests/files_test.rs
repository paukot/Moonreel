// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

//! The files the user has, on a real disk with a trash that is made up.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use moonreel_common::error::CommandError;
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref};
use moonreel_common::time::unix_now;
use moonreel_downloads::{
    DownloadEvent, Files, Lengths, Rescan, ShowNames, ShowTitles, Trash, TrashError,
    template_example,
};
use moonreel_storage::settings::{SettingsDefaults, SettingsStore, SubtitleHandling};
use moonreel_storage::{Database, FileSubtitles, Incomplete, NewDownload, NewFile};
use serde_json::json;
use tempfile::TempDir;
use tokio::sync::mpsc;

struct Names;

#[async_trait]
impl ShowNames for Names {
    async fn titles(&self, show: AnilistId) -> ShowTitles {
        let title = if show.0 == 7 { "Show" } else { "" };
        ShowTitles {
            title: title.into(),
            ..ShowTitles::default()
        }
    }

    async fn lengths(&self, _: AnilistId, _: &EpisodeNumber) -> Lengths {
        Lengths::default()
    }
}

#[derive(Default)]
struct Bin(Mutex<Option<TrashError>>);

#[async_trait]
impl Trash for Bin {
    async fn trash(&self, path: &Path) -> Result<(), TrashError> {
        match *self.0.lock().unwrap() {
            Some(error) => Err(error),
            None => {
                fs::rename(path, path.with_extension("trashed")).map_err(|_| TrashError::Failed)
            }
        }
    }
}

struct Stage {
    folder: TempDir,
    files: Files,
    trash: Arc<Bin>,
    events: mpsc::UnboundedReceiver<DownloadEvent>,
}

impl Stage {
    async fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let database = Database::open(&folder.path().join("test.db")).await;
        let database = database.unwrap();
        let defaults = SettingsDefaults {
            downloads_folder: folder.path().to_string_lossy().into_owned(),
            pre_release: false,
        };
        let settings = SettingsStore::load(database.clone(), defaults).await;
        let trash = Arc::new(Bin::default());
        let (told, events) = mpsc::unbounded_channel();
        Self {
            files: Files {
                database,
                settings: Arc::new(settings.unwrap()),
                names: Arc::new(Names),
                trash: trash.clone(),
                events: told,
            },
            folder,
            trash,
            events,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// A file of ten bytes with subtitles beside it. Gives its ID.
    async fn put(&self, show: u32, episode: &str) -> i64 {
        let stem = format!("{show}-{episode}");
        fs::write(self.path(&format!("{stem}.mp4")), "0123456789").unwrap();
        fs::write(self.path(&format!("{stem}.en.vtt")), "WEBVTT").unwrap();
        let (show, number) = (AnilistId(show), EpisodeNumber(episode.into()));
        let job = NewDownload {
            anilist_id: show,
            title: "Stored".into(),
            episode: number.clone(),
            mode: Mode::Sub,
            quality: QualityPref::Best,
            subtitles: SubtitleHandling::Sidecar,
            temp_dir: String::new(),
            target_path: String::new(),
        };
        let database = &self.files.database;
        let row = database.add_downloads(&[job], 5).await.unwrap().remove(0);
        let file = NewFile {
            anilist_id: show,
            title: "Stored".into(),
            episode: number.clone(),
            mode: Mode::Sub,
            path: self.path(&format!("{stem}.mp4")).to_string_lossy().into(),
            size_bytes: 10,
            quality: Some("1080p".into()),
            subtitles: FileSubtitles::Sidecar,
            sidecar: Some(format!("{stem}.en.vtt")),
            incomplete: Some(Incomplete {
                found_s: 700.0,
                expected_s: 1440.0,
            }),
        };
        database.complete_download(&row, &file, 9).await.unwrap();
        let stored = database.downloaded_file(show, &number, Mode::Sub).await;
        stored.unwrap().unwrap().id
    }

    async fn missing(&self) -> Vec<bool> {
        let files = self.files.list(None).await.unwrap();
        files.iter().map(|file| file.missing).collect()
    }

    /// The shows that something was told about.
    fn told(&mut self) -> BTreeSet<u32> {
        let mut shows = BTreeSet::new();
        while let Ok(event) = self.events.try_recv() {
            if let DownloadEvent::Library(show) = event {
                shows.insert(show.0);
            }
        }
        shows
    }
}

#[tokio::test]
async fn files_are_listed_with_the_title_of_their_show() {
    let stage = Stage::new().await;
    stage.put(7, "1").await;
    stage.put(8, "1").await;
    let files = stage.files.list(None).await.unwrap();
    let titles: Vec<_> = files.iter().map(|file| file.title.as_str()).collect();
    // The second show is not described, so what was stored has to do.
    assert_eq!(titles, ["Show", "Stored"]);
    assert_eq!(files[0].size_bytes, 10);
    assert_eq!(files[0].incomplete.unwrap().found_s, 700.0);
    let text = serde_json::to_string(&files).unwrap();
    assert!(!text.contains(".mp4") && !text.contains(".vtt"), "{text}");
    let of_one = stage.files.list(Some(AnilistId(8))).await.unwrap();
    assert_eq!(of_one, files[1..]);
}

#[tokio::test]
async fn a_deleted_file_goes_to_the_trash_with_its_subtitles() {
    let mut stage = Stage::new().await;
    let id = stage.put(7, "1").await;
    stage.files.delete(id, false).await.unwrap();
    assert!(!stage.path("7-1.mp4").exists());
    assert!(stage.path("7-1.trashed").exists());
    assert!(stage.path("7-1.en.trashed").exists());
    assert!(stage.files.list(None).await.unwrap().is_empty());
    assert_eq!(stage.told(), [7].into());
    // Pressed twice.
    stage.files.delete(id, false).await.unwrap();
    assert!(stage.told().is_empty());
}

#[tokio::test]
async fn nothing_is_deleted_for_good_without_the_word_of_the_user() {
    let mut stage = Stage::new().await;
    let id = stage.put(7, "1").await;
    for (error, code) in [
        (TrashError::Unavailable, "downloads.trash_unavailable"),
        (TrashError::Failed, "downloads.trash_unavailable"),
        (TrashError::Denied, "downloads.permission_denied"),
    ] {
        *stage.trash.0.lock().unwrap() = Some(error);
        let failed = stage.files.delete(id, false).await.unwrap_err();
        assert_eq!(failed.code(), code);
        assert!(stage.path("7-1.mp4").exists());
        assert!(stage.path("7-1.en.vtt").exists());
        assert_eq!(stage.missing().await, [false]);
    }
    assert!(stage.told().is_empty());

    stage.files.delete(id, true).await.unwrap();
    assert!(!stage.path("7-1.mp4").exists());
    assert!(!stage.path("7-1.en.vtt").exists());
    assert!(stage.missing().await.is_empty());
}

#[tokio::test]
async fn nothing_is_taken_where_the_database_cannot_be_written() {
    let mut stage = Stage::new().await;
    let id = stage.put(7, "1").await;
    stage.files.database.close().await;
    // As a newer version would have left it: `user_version` is the four bytes at 60 of the header.
    let database = stage.path("test.db");
    let mut bytes = fs::read(&database).unwrap();
    bytes[60..64].copy_from_slice(&999_u32.to_be_bytes());
    fs::write(&database, bytes).unwrap();
    stage.files.database = Database::open(&database).await.unwrap();

    for permanently in [false, true] {
        let failed = stage.files.delete(id, permanently).await.unwrap_err();
        assert_eq!(CommandError::from(failed).code, "storage.newer_schema");
        assert!(stage.path("7-1.mp4").exists());
        assert!(stage.path("7-1.en.vtt").exists());
    }
    assert!(stage.told().is_empty());
}

#[tokio::test]
async fn a_file_that_is_gone_is_only_forgotten() {
    let stage = Stage::new().await;
    let id = stage.put(7, "1").await;
    fs::remove_file(stage.path("7-1.mp4")).unwrap();
    stage.files.delete(id, false).await.unwrap();
    assert!(stage.files.list(None).await.unwrap().is_empty());
}

#[tokio::test]
async fn forgetting_a_file_that_is_back_touches_nothing() {
    let mut stage = Stage::new().await;
    let id = stage.put(7, "1").await;
    let (file, away) = (stage.path("7-1.mp4"), stage.path("elsewhere"));
    fs::rename(&file, &away).unwrap();
    stage.files.rescan().await.unwrap();
    fs::rename(&away, &file).unwrap();
    stage.told();

    assert!(!stage.files.forget(id).await.unwrap());
    assert!(file.exists() && stage.path("7-1.en.vtt").exists());
    assert_eq!(stage.missing().await, [false]);
    assert_eq!(stage.told(), [7].into());

    fs::remove_file(&file).unwrap();
    assert!(stage.files.forget(id).await.unwrap());
    assert!(stage.files.list(None).await.unwrap().is_empty());
    assert_eq!(stage.told(), [7].into());
    // Only the entry goes.
    assert!(stage.path("7-1.en.vtt").exists());
}

#[tokio::test]
async fn a_rescan_marks_what_is_gone_until_it_is_back() {
    let mut stage = Stage::new().await;
    stage.put(7, "1").await;
    stage.put(7, "2").await;
    stage.put(8, "1").await;
    let (from, to) = (stage.path("7-2.mp4"), stage.path("elsewhere"));
    fs::rename(&from, &to).unwrap();
    let found = |missing| Rescan {
        checked: 3,
        missing,
    };
    assert_eq!(stage.files.rescan().await.unwrap(), found(1));
    assert_eq!(stage.missing().await, [false, true, false]);
    assert_eq!(stage.told(), [7].into());
    assert_eq!(stage.files.rescan().await.unwrap(), found(1));
    assert!(stage.told().is_empty());

    fs::rename(&to, &from).unwrap();
    fs::write(stage.path("8-1.mp4"), "longer than before").unwrap();
    assert_eq!(stage.files.rescan().await.unwrap(), found(0));
    assert_eq!(stage.told(), [7, 8].into());
    let files = stage.files.list(None).await.unwrap();
    assert_eq!(files[2].size_bytes, 18);
}

#[tokio::test]
async fn the_start_looks_once_a_day() {
    let stage = Stage::new().await;
    stage.put(7, "1").await;
    fs::remove_file(stage.path("7-1.mp4")).unwrap();
    let settings = &stage.files.settings;
    let now = unix_now();
    // The last one comes from a clock that was wrong.
    for (last, looks) in [
        (now - 3600, false),
        (now - 90_000, true),
        (now + 90_000, true),
    ] {
        let id = stage.files.list(None).await.unwrap()[0].id;
        let database = &stage.files.database;
        database.set_file_found(id, Some(10)).await.unwrap();
        settings
            .set("downloads.last_rescan", &json!(last))
            .await
            .unwrap();
        stage.files.rescan_when_due().await;
        assert_eq!(stage.missing().await, [looks], "{last}");
        let stored = settings.internal().last_rescan.unwrap();
        assert_eq!(stored == last, !looks);
    }
}

#[tokio::test]
async fn cleaning_up_forgets_only_what_is_still_gone() {
    let mut stage = Stage::new().await;
    for episode in ["1", "2", "3"] {
        stage.put(7, episode).await;
    }
    for name in ["7-1.mp4", "7-2.mp4"] {
        fs::remove_file(stage.path(name)).unwrap();
    }
    stage.files.rescan().await.unwrap();
    fs::write(stage.path("7-2.mp4"), "0123456789").unwrap();
    // Not looked for yet, so not known to be missing.
    fs::remove_file(stage.path("7-3.mp4")).unwrap();
    stage.told();
    assert_eq!(stage.files.clean_missing().await.unwrap(), 1);
    let files = stage.files.list(None).await.unwrap();
    let left: Vec<_> = files.iter().map(|one| one.episode.0.as_str()).collect();
    assert_eq!(left, ["2", "3"]);
    assert_eq!(stage.missing().await, [false, false]);
    assert_eq!(stage.told(), [7].into());
}

#[tokio::test]
async fn a_file_is_shown_only_when_it_is_there() {
    let mut stage = Stage::new().await;
    let id = stage.put(7, "1").await;
    assert_eq!(stage.files.path(id).await.unwrap(), stage.path("7-1.mp4"));
    fs::remove_file(stage.path("7-1.mp4")).unwrap();
    let failed = stage.files.path(id).await.unwrap_err();
    assert_eq!(failed.code(), "downloads.file_missing");
    assert_eq!(stage.missing().await, [true]);
    assert_eq!(stage.told(), [7].into());
}

#[test]
fn a_template_has_an_example() {
    let example = |template| template_example(template);
    let found = example("{title}/{title} Episode {episode:02} [{quality}].mp4").unwrap();
    assert_eq!(
        found,
        "Frieren_ Beyond Journey's End/Frieren_ Beyond Journey's End Episode 07 [1080p].mp4"
    );
    assert_eq!(example("{nothing} {episode}.mp4"), None);
}
