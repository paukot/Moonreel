// SPDX-License-Identifier: GPL-3.0-or-later

//! The way of a video from its job folder to its place.

use moonreel_player::{Progress, SessionStore};
use moonreel_storage::{AnicliHistory, DownloadState, Incomplete};
use tokio::sync::oneshot;

use super::*;

pub(super) fn placed(outcome: Outcome) -> Placing {
    match outcome {
        Outcome::Placed(placing) => placing,
        other => panic!("{other:?}"),
    }
}

fn with_subtitles(name: &str) -> StreamLink {
    StreamLink {
        subtitle_url: Some(format!("http://127.0.0.1:9/{SECRET}/{name}")),
        ..link("ok")
    }
}

impl Stage {
    /// With all of the tools, and a video with subtitles in the job folder.
    async fn finished() -> (Self, Worker) {
        Self::finished_with(&["yt-dlp", "ffmpeg", "ffprobe", "curl"]).await
    }

    async fn finished_with(tools: &[&str]) -> (Self, Worker) {
        let stage = Self::new(tools).await;
        let curl = stage.root.path().join("bin/curl");
        *stage.engine.curl.lock().unwrap() = Some(curl);
        stage.finds("1", [with_subtitles("subs")]);
        let worker = stage.worker().await;
        let (outcome, _) = stage.run(&worker).await;
        assert!(matches!(outcome, Outcome::Downloaded { .. }), "{outcome:?}");
        (stage, worker)
    }

    fn videos(&self) -> PathBuf {
        self.root.path().join("videos")
    }

    fn target(&self) -> PathBuf {
        self.videos().join("Show.mp4")
    }

    /// The names in the folder of the user, in order.
    fn placed_names(&self) -> Vec<String> {
        let Ok(found) = fs::read_dir(self.videos()) else {
            return Vec::new();
        };
        let name = |entry: std::io::Result<fs::DirEntry>| {
            let name = entry.unwrap().file_name();
            name.into_string().unwrap()
        };
        let mut names: Vec<_> = found.map(name).collect();
        names.sort();
        names
    }

    /// Something of the user's.
    fn put_file(&self, name: &str, text: &str) {
        fs::create_dir_all(self.videos()).unwrap();
        fs::write(self.videos().join(name), text).unwrap();
    }

    /// What ffprobe is to say.
    fn probes(&self, streams: &[&str], format: &str, seconds: &str) {
        let streams: Vec<_> = streams
            .iter()
            .map(|kind| json!({"codec_type": kind}))
            .collect();
        let report = json!({
            "streams": streams,
            "format": {"format_name": format, "duration": seconds},
        });
        fs::write(self.root.path().join("probe.json"), report.to_string()).unwrap();
    }

    pub(super) fn finish_order(&self) -> FinishOrder {
        let Order {
            id,
            created_at,
            temp_dir,
            anilist_id,
            episode,
            mode,
            quality,
            subtitles,
            ..
        } = self.order("1");
        FinishOrder {
            row: DownloadRow {
                id,
                anilist_id,
                title: "Show".into(),
                episode,
                mode,
                quality,
                subtitles,
                state: DownloadState::Finishing,
                tool: None,
                received_bytes: 0,
                total_bytes: None,
                quality_actual: None,
                attempts: 0,
                error_code: None,
                error_params: None,
                not_before: None,
                downloaded: true,
                temp_dir,
                target_path: self.target().to_string_lossy().into_owned(),
                placing: None,
                subtitle_warning: None,
                was_invalid: false,
                keeps_anyway: false,
                conflict: None,
                created_at,
            },
            lengths: Lengths {
                exact: Some(1440.0),
                usual: None,
            },
            replaces: None,
        }
    }

    /// With a queue that lets it.
    pub(super) async fn finish_with(&self, worker: &Worker, order: &FinishOrder) -> Outcome {
        let gate: Gate = Box::new(|_| answer(true));
        worker
            .finish(order.clone(), CancellationToken::new(), gate)
            .await
    }
}

fn answer(may: bool) -> oneshot::Receiver<bool> {
    let (send, receive) = oneshot::channel();
    send.send(may).unwrap();
    receive
}

fn embedded() -> Vec<u8> {
    [whole(10), b"SUBS".to_vec()].concat()
}

#[tokio::test]
async fn the_subtitles_are_put_into_the_file() {
    let (stage, worker) = Stage::finished().await;
    let placing = placed(stage.finish_with(&worker, &stage.finish_order()).await);
    assert_eq!(
        placing,
        Placing {
            size_bytes: embedded().len() as u64,
            subtitles: FileSubtitles::Embedded,
            sidecar: None,
            incomplete: None,
        }
    );
    assert_eq!(stage.placed_names(), ["Show.mp4"]);
    assert_eq!(fs::read(stage.target()).unwrap(), embedded());
    assert!(!format!("{:?}", stage.calls()).contains("Hello"));
}

#[tokio::test]
async fn subtitles_that_cannot_go_into_the_file_lie_beside_it() {
    let (stage, worker) = Stage::finished().await;
    fs::write(stage.root.path().join("no-embedding"), "").unwrap();
    // This one is the user's.
    stage.put_file("Show.en.vtt", "something else");
    let placing = placed(stage.finish_with(&worker, &stage.finish_order()).await);
    assert_eq!(placing.subtitles, FileSubtitles::Sidecar);
    assert_eq!(placing.sidecar.as_deref(), Some("Show.en.2.vtt"));
    assert_eq!(
        stage.placed_names(),
        ["Show.en.2.vtt", "Show.en.vtt", "Show.mp4"]
    );
    let left = fs::read_to_string(stage.videos().join("Show.en.vtt"));
    assert_eq!(left.unwrap(), "something else");
    assert_eq!(fs::read(stage.target()).unwrap(), whole(10));
}

#[tokio::test]
async fn the_setting_decides_where_the_subtitles_go() {
    for (handling, expected) in [
        (SubtitleHandling::Sidecar, vec!["Show.en.vtt", "Show.mp4"]),
        (SubtitleHandling::None, vec!["Show.mp4"]),
    ] {
        let (stage, worker) = Stage::finished().await;
        let mut order = stage.finish_order();
        order.row.subtitles = handling;
        placed(stage.finish_with(&worker, &order).await);
        assert_eq!(stage.placed_names(), expected);
        assert_eq!(fs::read(stage.target()).unwrap(), whole(10));
    }
}

#[tokio::test]
async fn an_episode_comes_without_subtitles_that_cannot_be_fetched() {
    for (name, expected) in [
        ("subs", None),
        ("gone", Some(SubtitleWarning::FetchFailed)),
        ("page", Some(SubtitleWarning::FetchFailed)),
    ] {
        let stage = Stage::new(&["yt-dlp", "ffmpeg", "curl"]).await;
        stage.finds("1", [with_subtitles(name)]);
        let curl = stage.root.path().join("bin/curl");
        *stage.engine.curl.lock().unwrap() = Some(curl);
        let (outcome, news) = stage.run(&stage.worker().await).await;
        assert!(matches!(outcome, Outcome::Downloaded { .. }), "{outcome:?}");
        assert!(news.contains(&News::Subtitles(expected)), "{news:?}");
        let has = stage.folder().join("subs.vtt").exists();
        assert_eq!(has, expected.is_none(), "{name}");
    }
}

#[tokio::test]
async fn a_file_that_has_the_name_already_is_left_alone() {
    let (stage, worker) = Stage::finished().await;
    stage.put_file("Show.mp4", "mine");
    let outcome = stage.finish_with(&worker, &stage.finish_order()).await;
    assert_eq!(code(&outcome), "downloads.file_exists");
    assert_eq!(fs::read(stage.target()).unwrap(), b"mine");

    // One that comes while the queue is asked.
    fs::remove_file(stage.target()).unwrap();
    let target = stage.target();
    let gate: Gate = Box::new(move |_| {
        fs::write(&target, "mine").unwrap();
        answer(true)
    });
    let order = stage.finish_order();
    let outcome = worker.finish(order, CancellationToken::new(), gate).await;
    assert_eq!(code(&outcome), "downloads.file_exists");
    assert_eq!(fs::read(stage.target()).unwrap(), b"mine");
    assert_eq!(stage.placed_names(), ["Show.mp4"]);
}

#[tokio::test]
async fn nothing_is_placed_without_the_word_of_the_queue() {
    let (stage, worker) = Stage::finished().await;
    let mut order = stage.finish_order();
    order.row.subtitles = SubtitleHandling::Sidecar;
    let no: Gate = Box::new(|_| answer(false));
    // The queue is gone.
    let silent: Gate = Box::new(|_| oneshot::channel().1);
    for gate in [no, silent] {
        let stop = CancellationToken::new();
        let outcome = worker.finish(order.clone(), stop, gate).await;
        assert!(matches!(outcome, Outcome::Stopped), "{outcome:?}");
        assert!(stage.placed_names().is_empty());
    }

    let stop = CancellationToken::new();
    let stops = stop.clone();
    let gate: Gate = Box::new(move |_| {
        stops.cancel();
        answer(true)
    });
    let outcome = worker.finish(order.clone(), stop, gate).await;
    assert!(matches!(outcome, Outcome::Stopped), "{outcome:?}");
    assert!(stage.placed_names().is_empty());

    placed(stage.finish_with(&worker, &order).await);
    assert_eq!(stage.placed_names(), ["Show.en.vtt", "Show.mp4"]);
}

#[tokio::test]
async fn what_was_placed_before_the_app_ended_is_not_placed_again() {
    let (stage, worker) = Stage::finished().await;
    let mut order = stage.finish_order();
    let placing = placed(stage.finish_with(&worker, &order).await);
    order.row.placing = Some(placing.clone());
    stage.put_file(".moonreel-1.part", "half");
    let calls = stage.calls().len();
    assert_eq!(placed(stage.finish_with(&worker, &order).await), placing);
    assert_eq!(stage.calls().len(), calls);
    assert_eq!(stage.placed_names(), ["Show.mp4"]);

    // Without the file and without the video there is nothing to do.
    fs::remove_file(stage.target()).unwrap();
    let outcome = stage.finish_with(&worker, &order).await;
    assert!(matches!(outcome, Outcome::NothingThere), "{outcome:?}");
}

#[tokio::test]
async fn a_file_is_replaced_by_way_of_the_trash() {
    for (fails, is_replaced) in [
        (None, true),
        (Some(TrashError::Unavailable), true),
        (Some(TrashError::Denied), false),
    ] {
        let (stage, worker) = Stage::finished().await;
        stage.put_file("Show.mp4", "mine");
        *stage.trash.fails.lock().unwrap() = fails;
        let mut order = stage.finish_order();
        order.row.conflict = Some(Conflict::Replace);
        let outcome = stage.finish_with(&worker, &order).await;
        let trashed = stage.trash.has.lock().unwrap().len();
        assert_eq!(trashed, usize::from(fails.is_none()));
        if is_replaced {
            placed(outcome);
            assert_eq!(fs::read(stage.target()).unwrap(), embedded());
        } else {
            assert_eq!(code(&outcome), "downloads.permission_denied");
            assert_eq!(fs::read(stage.target()).unwrap(), b"mine");
        }
    }
}

#[tokio::test]
async fn a_whole_file_takes_the_place_of_a_short_one_and_its_subtitles() {
    let (stage, worker) = Stage::finished().await;
    stage.put_file("Show.mp4", "short");
    stage.put_file("Show.en.vtt", "old");
    let mut order = stage.finish_order();
    order.replaces = Some(Replaced {
        sidecar: Some("Show.en.vtt".into()),
    });
    placed(stage.finish_with(&worker, &order).await);
    assert_eq!(stage.placed_names(), ["Show.mp4"]);
    assert_eq!(fs::read(stage.target()).unwrap(), embedded());
    assert!(stage.trash.has.lock().unwrap().is_empty());

    // Cut off before the old subtitles were gone.
    stage.put_file("Show.en.vtt", "old");
    order.row.placing = Some(Placing {
        size_bytes: embedded().len() as u64,
        subtitles: FileSubtitles::Embedded,
        sidecar: None,
        incomplete: None,
    });
    placed(stage.finish_with(&worker, &order).await);
    assert_eq!(stage.placed_names(), ["Show.mp4"]);
}

#[tokio::test]
async fn an_old_file_of_the_same_size_is_not_taken_for_the_new_one() {
    let old = "x".repeat(embedded().len());
    for conflict in [Some(Conflict::Replace), None] {
        let (stage, worker) = Stage::finished().await;
        stage.put_file("Show.mp4", &old);
        let mut order = stage.finish_order();
        order.row.conflict = conflict;
        order.replaces = conflict.is_none().then(Replaced::default);
        // Cut off after the queue had said yes, and before anything was moved.
        order.row.placing = Some(Placing {
            size_bytes: old.len() as u64,
            subtitles: FileSubtitles::Embedded,
            sidecar: None,
            incomplete: None,
        });
        placed(stage.finish_with(&worker, &order).await);
        assert!(fs::read(stage.target()).unwrap() == embedded());
        let trashed = stage.trash.has.lock().unwrap().len();
        assert_eq!(trashed, usize::from(conflict.is_some()));
    }
}

#[tokio::test]
async fn a_file_that_is_there_is_taken_as_it_is() {
    let (stage, worker) = Stage::finished().await;
    let mine = String::from_utf8(vec![b'x'; 2 * 1024 * 1024]).unwrap();
    stage.put_file("Show.mp4", &mine);
    stage.put_file("Show.en.srt", "1");
    let mut order = stage.finish_order();
    order.row.conflict = Some(Conflict::Adopt);
    let placing = placed(stage.finish_with(&worker, &order).await);
    assert_eq!(placing.size_bytes, mine.len() as u64);
    assert_eq!(placing.sidecar.as_deref(), Some("Show.en.srt"));
    assert_eq!(fs::read(stage.target()).unwrap(), mine.as_bytes());

    fs::remove_file(stage.videos().join("Show.en.srt")).unwrap();
    stage.probes(&["video", "audio", "subtitle"], "mov,mp4", "1440");
    let placing = placed(stage.finish_with(&worker, &order).await);
    assert_eq!(placing.subtitles, FileSubtitles::Embedded);
    assert!(stage.folder().join("video.mp4").exists());
}

#[tokio::test]
async fn a_video_that_is_no_episode_is_not_placed() {
    let good = ["video", "audio"];
    let short = Some(Incomplete {
        found_s: 700.0,
        expected_s: 1440.0,
    });
    let cases: [(&[&str], &str, &str, Option<Incomplete>); 5] = [
        (&good, "mov,mp4", "700.0", short),
        (&good, "mov,mp4", "N/A", None),
        (&good, "mpegts", "1440", None),
        (&["video"], "mov,mp4", "1440", None),
        (&["audio"], "mov,mp4", "1440", None),
    ];
    for (streams, format, seconds, expected) in cases {
        let (stage, worker) = Stage::finished().await;
        stage.probes(streams, format, seconds);
        let mut order = stage.finish_order();
        let outcome = stage.finish_with(&worker, &order).await;
        let Outcome::Failed(DownloadError::OutputInvalid(found)) = outcome else {
            panic!("{outcome:?}")
        };
        assert_eq!(found, expected);
        assert!(stage.placed_names().is_empty());

        // Only a short one can be kept.
        order.row.keeps_anyway = true;
        let outcome = stage.finish_with(&worker, &order).await;
        if expected.is_some() {
            assert_eq!(placed(outcome).incomplete, expected);
        } else {
            assert_eq!(code(&outcome), "downloads.output_invalid");
        }
    }

    let (stage, worker) = Stage::finished().await;
    fs::write(stage.root.path().join("cut-off"), "").unwrap();
    let outcome = stage.finish_with(&worker, &stage.finish_order()).await;
    assert_eq!(code(&outcome), "downloads.output_invalid");
    fs::write(stage.folder().join("video.mp4"), "tiny").unwrap();
    let outcome = stage.finish_with(&worker, &stage.finish_order()).await;
    assert_eq!(code(&outcome), "downloads.output_invalid");
}

#[tokio::test]
async fn a_video_is_placed_without_ffprobe() {
    let (stage, worker) = Stage::finished_with(&["yt-dlp", "ffmpeg", "curl"]).await;
    let placing = placed(stage.finish_with(&worker, &stage.finish_order()).await);
    assert_eq!(placing.subtitles, FileSubtitles::Embedded);
}

/// `/dev/shm` is a file system of its own.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_video_gets_to_another_disk() {
    use std::os::unix::fs::MetadataExt;

    let (stage, worker) = Stage::finished().await;
    let other = tempfile::tempdir_in("/dev/shm").unwrap();
    let device = |path: &Path| fs::metadata(path).unwrap().dev();
    assert_ne!(device(other.path()), device(stage.root.path()));
    let target = other.path().join("Show/Show.mp4");
    let mut order = stage.finish_order();
    order.row.target_path = target.to_string_lossy().into_owned();
    placed(stage.finish_with(&worker, &order).await);
    assert_eq!(fs::read(&target).unwrap(), embedded());
    // As after a move. By that a later run knows that the file is placed.
    assert!(!stage.folder().join("video.mp4").exists());
    let names = fs::read_dir(target.parent().unwrap()).unwrap();
    assert_eq!(names.count(), 1);
}

/// What the queue has put away is what a playback session finds, without asking the engine.
#[tokio::test]
async fn a_finished_download_is_there_for_the_player() {
    let stage = Stage::new(&["yt-dlp", "ffmpeg", "ffprobe", "curl"]).await;
    *stage.engine.curl.lock().unwrap() = Some(stage.root.path().join("bin/curl"));
    let item = |episode: &str| DownloadItem {
        anilist_id: AnilistId(7),
        episode: EpisodeNumber(episode.into()),
        mode: Mode::Dub,
        quality: QualityPref::Best,
        subtitles: SubtitleHandling::Sidecar,
    };
    for episode in ["1", "2"] {
        stage.finds(episode, [with_subtitles("subs")]);
    }
    let mut opened = stage.open().await;
    let items = vec![item("1"), item("2")];
    opened.downloads.enqueue(items).await.unwrap();
    opened.until_downloaded(2).await;
    opened.downloads.close().await;
    let resolves = stage.engine.resolves.load(Ordering::SeqCst);

    let (database, settings) = (stage.database.clone(), stage.settings.clone());
    // Never the history of the one who runs the tests.
    let history = stage.root.path().join("ani-hsts");
    let history = AnicliHistory::new(history, database.clone(), settings.clone());
    let player = Progress {
        database,
        settings,
        history: Arc::new(history),
    };
    let first = EpisodeNumber("1".into());
    let found = async |mode| player.local_file(AnilistId(7), &first, mode).await;
    let file = found(Mode::Dub).await.unwrap().unwrap();
    assert_eq!(fs::read(&file.path).unwrap(), whole(10));
    let sidecar = fs::read_to_string(file.sidecar.unwrap()).unwrap();
    assert!(sidecar.starts_with("WEBVTT"), "{sidecar}");
    assert_eq!(file.quality, "1080p");
    assert_eq!(found(Mode::Sub).await, Ok(None));
    let known = player.known_episodes(AnilistId(7), &first, Mode::Dub);
    assert_eq!(known.await, ["1", "2"].map(|one| EpisodeNumber(one.into())));
    assert_eq!(stage.engine.resolves.load(Ordering::SeqCst), resolves);
}
