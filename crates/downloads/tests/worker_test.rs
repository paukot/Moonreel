// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::panic)]

//! The worker, and the whole queue on top of it, with programs that stand in for the tools.

use std::collections::{HashMap, VecDeque};
use std::ffi::OsString;
use std::fs::{self, File};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use moonreel_common::ids::{
    AnilistId, EpisodeNumber, Mode, QualityPref, SourceRef, SourceRefKind, SourceShow, StreamLink,
    WantedShow,
};
use moonreel_downloads::drivers::env::ToolEnv;
use moonreel_downloads::job::{JobState, Tool};
use moonreel_downloads::{
    Chosen, Disk, DownloadCommand, DownloadError, DownloadEvent, DownloadItem, DownloadTarget,
    Downloads, DownloadsParts, FinishOrder, Gate, Lengths, News, Order, Outcome, Replaced, Runner,
    ShowNames, ShowTitles, StoredJobs, Tell, Trash, TrashError, Worker, WorkerParts,
};
use moonreel_engine::{
    Engine, EngineError, EngineHealth, EngineStatus, ModeScope, Resolved, SearchOpts, StartedBy,
};
use moonreel_storage::settings::{SettingsDefaults, SettingsStore, SubtitleHandling};
use moonreel_storage::{
    Conflict, Database, DownloadFile, DownloadRow, FileSubtitles, NewDownload, Placing,
    SubtitleWarning,
};
use moonreel_tools::discovery::{self, Discovery};
use moonreel_tools::process::Processes;
use serde_json::json;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;

#[path = "worker/finish.rs"]
mod finish;
use finish::placed;

/// Stands in every address, and must be found nowhere else.
const SECRET: &str = "secret-token";

/// What the engine finds for an episode, one after the other. The last one stays.
#[derive(Default)]
struct FakeEngine {
    scenarios: Mutex<HashMap<String, VecDeque<StreamLink>>>,
    resolves: AtomicUsize,
    /// What the next resolves reveal about the show. None once they are used up.
    named: Mutex<VecDeque<AnilistId>>,
    /// The shows whose address was asked for.
    asked: Mutex<Vec<WantedShow>>,
    curl: Mutex<Option<PathBuf>>,
}

/// Takes files away without a trace, or says that there is no trash.
#[derive(Default)]
struct Bin {
    fails: Mutex<Option<TrashError>>,
    has: Mutex<Vec<PathBuf>>,
}

#[async_trait]
impl Trash for Bin {
    async fn trash(&self, path: &Path) -> Result<(), TrashError> {
        if let Some(error) = *self.fails.lock().unwrap() {
            return Err(error);
        }
        fs::remove_file(path).unwrap();
        self.has.lock().unwrap().push(path.to_owned());
        Ok(())
    }
}

struct Room;

#[async_trait]
impl Disk for Room {
    async fn free(&self, _: &Path) -> Option<u64> {
        None
    }
}

fn link(scenario: &str) -> StreamLink {
    StreamLink {
        quality: "1080p".into(),
        server: "a".into(),
        url: format!("http://127.0.0.1:9/{SECRET}/{scenario}"),
        referer: Some(format!("http://127.0.0.1:9/{SECRET}")),
        origin: None,
        hls: true,
        audio_url: None,
        subtitle_url: None,
    }
}

fn with_audio(scenario: &str) -> StreamLink {
    StreamLink {
        audio_url: Some(format!("http://127.0.0.1:9/{SECRET}/audio")),
        ..link(scenario)
    }
}

#[async_trait]
impl Engine for FakeEngine {
    async fn source_ref(&self, show: WantedShow, _: Mode) -> Result<SourceRef, EngineError> {
        self.asked.lock().unwrap().push(show);
        Ok(SourceRef {
            provider: "made-up".into(),
            kind: SourceRefKind::Bridge {
                token: "show".into(),
            },
        })
    }

    async fn search(&self, _: &str, _: SearchOpts) -> Result<Vec<SourceShow>, EngineError> {
        panic!("a download never searches");
    }

    async fn episodes(
        &self,
        _: Option<AnilistId>,
        _: &SourceRef,
        _: Mode,
    ) -> Result<Vec<EpisodeNumber>, EngineError> {
        panic!("a download needs no list");
    }

    async fn refresh_episodes(
        &self,
        _: Option<AnilistId>,
        _: &SourceRef,
        _: Mode,
    ) -> Result<Vec<EpisodeNumber>, EngineError> {
        panic!("a download needs no list");
    }

    async fn resolve(
        &self,
        _: Option<AnilistId>,
        _: &SourceRef,
        episode: &EpisodeNumber,
        _: Mode,
    ) -> Result<Resolved, EngineError> {
        // The queue never counts as the user, or it would let a new pack be tested.
        assert_eq!(StartedBy::of_this_work(), StartedBy::Moonreel);
        self.resolves.fetch_add(1, Ordering::Relaxed);
        let mut scenarios = self.scenarios.lock().unwrap();
        let found = match scenarios.get_mut(&episode.0) {
            Some(links) if links.len() > 1 => links.pop_front().unwrap(),
            Some(links) => links[0].clone(),
            None => link("ok"),
        };
        Ok(Resolved {
            links: vec![found],
            anilist_id: self.named.lock().unwrap().pop_front(),
            title: None,
        })
    }

    async fn self_test(&self) -> EngineHealth {
        panic!("a download never tests the engine");
    }

    fn status(&self) -> EngineStatus {
        EngineStatus {
            pack: None,
            mode: None,
            mode_scope: ModeScope::default(),
            shell: None,
            curl: self.curl.lock().unwrap().clone(),
            user_agent: Some("Agent/1.0".into()),
        }
    }
}

struct Stage {
    root: TempDir,
    engine: Arc<FakeEngine>,
    trash: Arc<Bin>,
    database: Database,
    settings: Arc<SettingsStore>,
    env: ToolEnv,
}

impl Stage {
    async fn new(tools: &[&str]) -> Self {
        let root = TempDir::new().unwrap();
        let bin = root.path().join("bin");
        fs::create_dir(&bin).unwrap();
        let database = Database::open(&root.path().join("test.db")).await.unwrap();
        let defaults = SettingsDefaults {
            downloads_folder: root.path().join("videos").to_string_lossy().into_owned(),
            pre_release: false,
        };
        let settings = SettingsStore::load(database.clone(), defaults).await;
        let stage = Self {
            engine: Arc::default(),
            trash: Arc::default(),
            database,
            settings: Arc::new(settings.unwrap()),
            env: ToolEnv {
                inherited: [("PATH".to_owned(), OsString::from(&bin))].into(),
                home: root.path().to_owned(),
                scratch: root.path().join("scratch"),
            },
            root,
        };
        tools.iter().for_each(|tool| stage.install(tool));
        stage
    }

    fn install(&self, tool: &str) {
        let place = self.root.path().join("bin").join(tool);
        symlink(env!("CARGO_BIN_EXE_fake-download-tool"), place).unwrap();
    }

    fn finds(&self, episode: &str, links: impl IntoIterator<Item = StreamLink>) {
        let mut scenarios = self.engine.scenarios.lock().unwrap();
        scenarios.insert(episode.into(), links.into_iter().collect());
    }

    async fn worker(&self) -> Worker {
        self.worker_in(Vec::new()).await
    }

    /// `more` replaces variables that Moonreel was started with.
    async fn worker_in(&self, more: Vec<(String, OsString)>) -> Worker {
        let mut env = self.env.clone();
        env.inherited.extend(more.clone());
        let bin = self.root.path().join("bin");
        let discovery = Discovery::new(
            Processes::default(),
            bin.into(),
            more.into_iter()
                .map(|(name, value)| (name.into(), value))
                .collect(),
            self.env.scratch.clone(),
            HashMap::new(),
        );
        // Now, since a test may stop the clock later.
        discovery.find(discovery::Tool::Ffmpeg).await;
        discovery.find(discovery::Tool::YtDlp).await;
        Worker::new(WorkerParts {
            engine: self.engine.clone(),
            discovery: Arc::new(discovery),
            processes: Processes::default(),
            settings: self.settings.clone(),
            env,
            jobs: Arc::new(StoredJobs {
                database: self.database.clone(),
                settings: self.settings.clone(),
            }),
            trash: self.trash.clone(),
        })
    }

    fn order(&self, episode: &str) -> Order {
        Order {
            id: 1,
            created_at: 5,
            temp_dir: self.root.path().join("tmp").to_string_lossy().into_owned(),
            anilist_id: AnilistId(7),
            episode: EpisodeNumber(episode.into()),
            mode: Mode::Sub,
            quality: QualityPref::Best,
            subtitles: SubtitleHandling::Embed,
            expected: Some(100.0),
        }
    }

    fn folder(&self) -> PathBuf {
        self.root.path().join("tmp/moonreel-1")
    }

    fn video(&self) -> Vec<u8> {
        fs::read(self.folder().join("video.mp4")).unwrap()
    }

    /// The starts of tools: name, arguments, names of variables.
    fn calls(&self) -> Vec<[String; 3]> {
        let log = fs::read_to_string(self.root.path().join("calls.log")).unwrap_or_default();
        let fields = |line: &str| {
            let fields: Vec<_> = line.split('\t').map(String::from).collect();
            fields.try_into().unwrap()
        };
        log.lines().map(fields).collect()
    }

    fn starts_of_ytdlp(&self) -> usize {
        let calls = self.calls();
        calls.iter().filter(|call| call[0] == "yt-dlp").count()
    }

    /// Runs episode 1 to its end, and gives what it said as well.
    async fn run(&self, worker: &Worker) -> (Outcome, Vec<News>) {
        let (tell, mut news) = mpsc::unbounded_channel();
        let tell: Tell = Box::new(move |new| tell.send(new).unwrap());
        let outcome = worker
            .run(self.order("1"), CancellationToken::new(), tell)
            .await;
        let mut said = Vec::new();
        while let Ok(new) = news.try_recv() {
            said.push(new);
        }
        (outcome, said)
    }

    /// Runs it until its tool goes no further, and stops it there.
    async fn stop_half_way(&self, worker: &Worker) {
        let stop = CancellationToken::new();
        let run = worker.run(self.order("1"), stop.clone(), Box::new(|_| {}));
        let (outcome, ()) = tokio::join!(run, async {
            self.until_a_tool_waits().await;
            stop.cancel();
        });
        assert!(matches!(outcome, Outcome::Stopped), "{outcome:?}");
        self.assert_nothing_runs();
    }

    async fn until_a_tool_waits(&self) {
        let sign = self.root.path().join("waits");
        while fs::remove_file(&sign).is_err() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    async fn set(&self, key: &str, value: serde_json::Value) {
        self.settings.set(key, &value).await.unwrap();
    }

    fn assert_nothing_runs(&self) {
        // Every process of a job has this lock as its standard input. A killed one that nobody
        // waits for, such as the child of a tool, may still be on its way out.
        let lock = File::open(self.folder().join("lock")).unwrap();
        lock.lock().unwrap();
    }
}

const PACKETS: usize = 600;

/// What the stand-in for yt-dlp writes, in the container of the one for ffmpeg.
fn whole(fragments: u8) -> Vec<u8> {
    let mut video = b"MP4".to_vec();
    for number in 0..fragments {
        let mut packet = [number; 188];
        packet[0] = 0x47;
        video.extend(packet.repeat(PACKETS));
    }
    video
}

fn has_begun(news: &News) -> bool {
    matches!(news, News::Progress(_))
}

fn code(outcome: &Outcome) -> &'static str {
    match outcome {
        Outcome::Failed(error) => error.code(),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn an_episode_is_downloaded_and_gets_the_right_container() {
    let stage = Stage::new(&["yt-dlp", "ffmpeg"]).await;

    let (outcome, news) = stage.run(&stage.worker().await).await;

    let size = whole(10).len() as u64;
    assert!(
        matches!(outcome, Outcome::Downloaded { bytes } if bytes == size),
        "{outcome:?}"
    );
    assert_eq!(stage.video(), whole(10));
    let started = News::Started(Some(Chosen {
        tool: Tool::YtDlp,
        quality: "1080p".into(),
    }));
    assert_eq!(news[..3], [News::Answered, News::Subtitles(None), started]);
    assert!(news.iter().any(has_begun));
    let calls = stage.calls();
    assert_eq!([&calls[0][0], &calls[1][0]], ["yt-dlp", "ffmpeg"]);
    assert_eq!(calls[0][2], "HOME LANG PATH TEMP TMPDIR");
}

#[tokio::test]
async fn a_stopped_download_goes_on_where_it_was() {
    let stage = Stage::new(&["yt-dlp", "ffmpeg"]).await;
    stage.finds("1", [link("half"), link("ok")]);
    let worker = stage.worker().await;
    stage.stop_half_way(&worker).await;
    let part = stage.folder().join("video.mp4.part");
    assert_eq!(fs::read(&part).unwrap().len(), 5 * 188 * PACKETS);

    let (outcome, news) = stage.run(&worker).await;

    assert!(matches!(outcome, Outcome::Downloaded { .. }), "{outcome:?}");
    assert_eq!(stage.video(), whole(10));
    let first = news.iter().find_map(|news| match news {
        News::Progress(progress) => progress.fragments_done,
        _ => None,
    });
    assert_eq!(first, Some(5));
    assert_eq!(stage.engine.resolves.load(Ordering::Relaxed), 2);
}

/// The first job there is, for episode 1 of `show`.
async fn store_job(stage: &Stage, show: u32) {
    let job = NewDownload {
        anilist_id: AnilistId(show),
        title: "Show".into(),
        episode: EpisodeNumber("1".into()),
        mode: Mode::Sub,
        quality: QualityPref::Best,
        subtitles: SubtitleHandling::Embed,
        temp_dir: String::new(),
        target_path: String::new(),
    };
    let rows = stage.database.add_downloads(&[job], 5).await.unwrap();
    assert_eq!(rows[0].id, stage.order("1").id);
}

#[tokio::test]
async fn links_of_another_show_are_dropped_and_looked_for_once_more() {
    let (own, other) = (AnilistId(7), AnilistId(8));
    // What the job is stored for, what the resolves reveal, and which shows are asked for.
    let cases = [
        // The job stayed with its show, as the wrong address did not.
        (7, vec![other, own], vec![own, own], true),
        // It went along with the address.
        (8, vec![other], vec![own], true),
        // It had gone along before, and what was asked for is the other show now.
        (8, vec![own, other], vec![own, other], true),
        (7, vec![other, other], vec![own, own], false),
    ];
    for (stored, named, asked, is_found) in cases {
        let stage = Stage::new(&["yt-dlp", "ffmpeg"]).await;
        store_job(&stage, stored).await;
        stage.finds("1", [link("forbidden"), link("ok")]);
        if named.len() == 1 {
            stage.finds("1", [link("ok")]);
        }
        stage.engine.named.lock().unwrap().extend(named);

        let (outcome, news) = stage.run(&stage.worker().await).await;

        let wanted: Vec<_> = asked.into_iter().map(WantedShow::Anilist).collect();
        assert_eq!(*stage.engine.asked.lock().unwrap(), wanted);
        if is_found {
            assert!(matches!(outcome, Outcome::Downloaded { .. }), "{outcome:?}");
            assert_eq!(stage.video(), whole(10));
        } else {
            assert_eq!(code(&outcome), "engine.result_shifted");
            assert_eq!(news, []);
            assert!(stage.calls().is_empty());
        }
    }
}

#[tokio::test]
async fn parts_of_another_stream_are_not_gone_on_with() {
    let other_server = StreamLink {
        server: "b".into(),
        ..link("ok")
    };
    let cases = [
        (other_server, 10),
        (link("recut"), 12),
        // yt-dlp finds nothing left to fetch in these, and ends well at once.
        (link("shorter"), 3),
        (link("shorter-unnamed"), 3),
    ];
    for (then, fragments) in cases {
        let stage = Stage::new(&["yt-dlp", "ffmpeg"]).await;
        stage.finds("1", [link("half"), then]);
        let worker = stage.worker().await;
        stage.stop_half_way(&worker).await;
        // Those of the first stream, to be told from the ones that come.
        let part = stage.folder().join("video.mp4.part");
        fs::write(&part, vec![0xAA; 5 * 188 * PACKETS]).unwrap();

        let (outcome, _) = stage.run(&worker).await;

        assert!(matches!(outcome, Outcome::Downloaded { .. }), "{outcome:?}");
        assert_eq!(stage.video(), whole(fragments));
        stage.assert_nothing_runs();
    }
}

#[tokio::test]
async fn how_a_stream_is_cut_is_written_down_while_it_downloads() {
    let stage = Stage::new(&["yt-dlp", "ffmpeg"]).await;
    stage.finds("1", [link("half")]);
    let worker = stage.worker().await;
    let stop = CancellationToken::new();
    let run = worker.run(stage.order("1"), stop.clone(), Box::new(|_| {}));
    let (outcome, ()) = tokio::join!(run, async {
        stage.until_a_tool_waits().await;
        // It says so before its first fragment, but it is another program that writes.
        loop {
            let record = fs::read_to_string(stage.folder().join("parts.json"));
            if record.unwrap().contains(r#""cut":{"fragments":10}"#) {
                break stop.cancel();
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    });
    assert!(matches!(outcome, Outcome::Stopped), "{outcome:?}");
}

#[tokio::test]
async fn a_download_starts_over_when_yt_dlp_has_no_use_for_its_parts() {
    let stage = Stage::new(&["yt-dlp", "ffmpeg"]).await;
    stage.finds("1", [link("half"), link("no-data"), link("ok")]);
    let worker = stage.worker().await;
    stage.stop_half_way(&worker).await;

    assert_eq!(code(&stage.run(&worker).await.0), "downloads.tool_failed");
    assert!(!stage.folder().join("video.mp4.part").exists());

    stage.run(&worker).await;
    assert_eq!(stage.video(), whole(10));
}

#[tokio::test]
async fn a_change_of_container_that_was_cut_off_is_done_again_without_the_engine() {
    let stage = Stage::new(&["yt-dlp", "ffmpeg"]).await;
    let worker = stage.worker().await;
    let hold = stage.root.path().join("hold-remux");
    fs::write(&hold, "").unwrap();
    stage.stop_half_way(&worker).await;
    fs::remove_file(hold).unwrap();
    assert!(!stage.folder().join("unfinished.mp4").exists());
    // As a kill would leave it.
    fs::write(stage.folder().join("unfinished.mp4"), "MP4 half").unwrap();

    let (_, news) = stage.run(&worker).await;

    assert_eq!(news[0], News::Started(None));
    assert_eq!(stage.video(), whole(10));
    assert_eq!(stage.engine.resolves.load(Ordering::Relaxed), 1);
    let names: Vec<_> = stage.calls().into_iter().map(|[name, ..]| name).collect();
    assert_eq!(names, ["yt-dlp", "ffmpeg", "ffmpeg"]);
}

#[tokio::test]
async fn ffmpeg_takes_streams_with_their_own_sound_and_starts_over_each_time() {
    let stage = Stage::new(&["yt-dlp", "ffmpeg"]).await;
    stage.finds("1", [with_audio("half"), with_audio("ok")]);
    let worker = stage.worker().await;
    stage.stop_half_way(&worker).await;
    assert!(!stage.folder().join("unfinished.mp4").exists());

    let (outcome, news) = stage.run(&worker).await;

    assert!(matches!(outcome, Outcome::Downloaded { .. }), "{outcome:?}");
    assert_eq!(stage.video(), b"MP4 of 2");
    let News::Started(Some(chosen)) = &news[2] else {
        panic!("{news:?}")
    };
    assert_eq!(chosen.tool, Tool::Ffmpeg);
}

#[tokio::test]
async fn a_stream_that_yt_dlp_would_give_to_ffmpeg_is_fetched_by_moonreels_own() {
    for scenario in ["delegated", "encrypted", "two-formats"] {
        let stage = Stage::new(&["yt-dlp", "ffmpeg"]).await;
        stage.finds("1", [link(scenario)]);

        let (outcome, news) = stage.run(&stage.worker().await).await;

        assert!(matches!(outcome, Outcome::Downloaded { .. }), "{outcome:?}");
        assert_eq!(stage.video(), b"MP4 of 1", "{scenario}");
        let tools: Vec<_> = news
            .iter()
            .filter_map(|news| match news {
                News::Started(chosen) => Some(chosen.as_ref()?.tool),
                _ => None,
            })
            .collect();
        assert_eq!(tools, [Tool::YtDlp, Tool::Ffmpeg]);
        assert!(news.iter().any(has_begun));
        assert_eq!(stage.engine.resolves.load(Ordering::Relaxed), 1);
        let calls = stage.calls();
        assert!(calls[0][1].contains("--ffmpeg-location no-ffmpeg"));
        assert!(calls[1][1].contains("-progress pipe:1"));
    }
}

#[tokio::test]
async fn ffmpeg_does_it_alone_without_yt_dlp_but_nothing_goes_without_ffmpeg() {
    let stage = Stage::new(&["ffmpeg"]).await;
    let (outcome, _) = stage.run(&stage.worker().await).await;
    assert!(matches!(outcome, Outcome::Downloaded { .. }), "{outcome:?}");
    assert_eq!(stage.video(), b"MP4 of 1");

    let stage = Stage::new(&["yt-dlp"]).await;
    let (outcome, _) = stage.run(&stage.worker().await).await;
    assert_eq!(code(&outcome), "downloads.tool_missing");
    assert_eq!(stage.engine.resolves.load(Ordering::Relaxed), 0);
}

#[tokio::test]
async fn a_tool_that_was_missing_is_looked_for_again() {
    let stage = Stage::new(&[]).await;
    let worker = stage.worker().await;
    let (outcome, _) = stage.run(&worker).await;
    assert_eq!(code(&outcome), "downloads.tool_missing");

    for tool in ["ffmpeg", "yt-dlp"] {
        stage.install(tool);
        let (outcome, _) = stage.run(&worker).await;
        assert!(matches!(outcome, Outcome::Downloaded { .. }), "{outcome:?}");
        assert_eq!(stage.calls()[0][0], tool);
        fs::remove_file(stage.root.path().join("calls.log")).unwrap();
        fs::remove_dir_all(stage.folder()).unwrap();
    }
}

#[tokio::test]
async fn a_tool_that_could_not_be_started_is_looked_for_again() {
    let stage = Stage::new(&["yt-dlp", "ffmpeg"]).await;
    let worker = stage.worker().await;
    // Still there, but no program any more.
    let ytdlp = stage.root.path().join("bin/yt-dlp");
    fs::remove_file(&ytdlp).unwrap();
    fs::write(&ytdlp, "").unwrap();
    let (outcome, _) = stage.run(&worker).await;
    assert_eq!(code(&outcome), "downloads.tool_missing");

    let (outcome, _) = stage.run(&worker).await;
    assert!(matches!(outcome, Outcome::Downloaded { .. }), "{outcome:?}");
    assert_eq!(stage.calls()[0][0], "ffmpeg");
}

#[tokio::test]
async fn a_failure_is_named_and_never_quotes_a_tool() {
    let cases = [
        (link("forbidden"), "downloads.tool_failed"),
        (link("full"), "downloads.disk_full"),
        (with_audio("forbidden"), "downloads.tool_failed"),
        (with_audio("full"), "downloads.disk_full"),
        // ffmpeg would leave a hole in the episode, and end well.
        (with_audio("skips"), "downloads.tool_failed"),
    ];
    for (link, expected) in cases {
        let stage = Stage::new(&["yt-dlp", "ffmpeg"]).await;
        stage.finds("1", [link]);
        let (outcome, _) = stage.run(&stage.worker().await).await;
        assert_eq!(code(&outcome), expected);
        assert!(!format!("{outcome:?}").contains(SECRET), "{outcome:?}");
        assert!(!stage.folder().join("video.mp4").exists());
        stage.assert_nothing_runs();
    }
}

#[tokio::test]
async fn nonsense_between_the_reports_does_no_harm() {
    let stage = Stage::new(&["yt-dlp", "ffmpeg"]).await;
    stage.finds("1", [link("noisy")]);
    let (outcome, _) = stage.run(&stage.worker().await).await;
    assert!(matches!(outcome, Outcome::Downloaded { .. }), "{outcome:?}");
    assert_eq!(stage.video(), whole(10));
}

#[tokio::test]
async fn a_tool_that_gets_nowhere_is_ended() {
    let stage = Stage::new(&["yt-dlp", "ffmpeg"]).await;
    stage.finds("1", [link("silent")]);
    let worker = stage.worker().await;
    let ((outcome, _), ()) = tokio::join!(stage.run(&worker), async {
        while stage.starts_of_ytdlp() == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        // The two minutes then pass as soon as nothing else happens. Not sooner, since the
        // database would run into its own time limit.
        tokio::time::pause();
    });
    assert_eq!(code(&outcome), "downloads.stalled");
    stage.assert_nothing_runs();
}

#[tokio::test]
async fn ffmpeg_is_not_started_past_a_proxy_it_cannot_use() {
    let stage = Stage::new(&["yt-dlp", "ffmpeg"]).await;
    stage.finds(
        "1",
        [with_audio("ok"), link("delegated"), link("encrypted")],
    );
    stage
        .set("network.proxy", json!("socks5://127.0.0.1:9"))
        .await;
    let worker = stage.worker().await;

    let (outcome, news) = stage.run(&worker).await;
    assert_eq!(code(&outcome), "downloads.proxy_unsupported");
    assert!(stage.calls().is_empty());
    // The queue is to know that the engine works.
    assert_eq!(news, [News::Answered, News::Subtitles(None)]);

    // Nor for a stream that yt-dlp cannot read, or only so slowly that it would count as stalled.
    for runs in 1..=2 {
        let (outcome, _) = stage.run(&worker).await;
        assert_eq!(code(&outcome), "downloads.proxy_unsupported");
        let calls = stage.calls();
        assert_eq!(calls.len(), runs);
        let [name, _, variables] = &calls[runs - 1];
        assert_eq!(name, "yt-dlp");
        assert!(variables.contains("all_proxy"), "{variables}");
    }
}

/// Counts how many runs there are at once.
struct Counted {
    worker: Worker,
    now: AtomicUsize,
    most: Arc<AtomicUsize>,
}

#[async_trait]
impl Runner for Counted {
    async fn run(&self, order: Order, stop: CancellationToken, tell: Tell) -> Outcome {
        let now = self.now.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(now, Ordering::SeqCst);
        let outcome = self.worker.run(order, stop, tell).await;
        self.now.fetch_sub(1, Ordering::SeqCst);
        outcome
    }

    async fn finish(&self, order: FinishOrder, stop: CancellationToken, gate: Gate) -> Outcome {
        self.worker.finish(order, stop, gate).await
    }
}

struct Names;

#[async_trait]
impl ShowNames for Names {
    async fn titles(&self, _: AnilistId) -> ShowTitles {
        ShowTitles {
            title: "--exec ../../Show".into(),
            ..ShowTitles::default()
        }
    }

    async fn lengths(&self, _: AnilistId, _: &EpisodeNumber) -> Lengths {
        Lengths::default()
    }
}

struct Opened {
    downloads: Downloads,
    events: mpsc::UnboundedReceiver<DownloadEvent>,
    most: Arc<AtomicUsize>,
}

impl Stage {
    async fn open(&self) -> Opened {
        let (events, received) = mpsc::unbounded_channel();
        let most = Arc::new(AtomicUsize::new(0));
        let runner = Counted {
            worker: self.worker().await,
            now: AtomicUsize::new(0),
            most: most.clone(),
        };
        let downloads = Downloads::new(DownloadsParts {
            store: Arc::new(StoredJobs {
                database: self.database.clone(),
                settings: self.settings.clone(),
            }),
            runner: Arc::new(runner),
            names: Arc::new(Names),
            disk: Arc::new(Room),
            events,
        });
        downloads.begin();
        Opened {
            downloads,
            events: received,
            most,
        }
    }
}

impl Opened {
    /// Reads events until so many jobs are downloaded, and gives them all.
    async fn until_downloaded(&mut self, wanted: usize) -> Vec<DownloadEvent> {
        let mut heard = Vec::new();
        loop {
            let list = self.downloads.list().await.unwrap();
            let done = list
                .jobs
                .iter()
                .filter(|job| job.status.state == JobState::Completed);
            if done.count() >= wanted {
                return heard;
            }
            heard.push(self.events.recv().await.unwrap());
        }
    }
}

#[tokio::test]
async fn a_season_is_downloaded_two_at_a_time_across_a_restart() {
    let stage = Stage::new(&["yt-dlp", "ffmpeg"]).await;
    let episodes: Vec<String> = (1..=24).map(|number| number.to_string()).collect();
    // These are half done when the app ends.
    stage.finds("9", [link("half"), link("ok")]);
    stage.finds("10", [link("half"), link("ok")]);
    let items = episodes.iter().map(|episode| DownloadItem {
        anilist_id: AnilistId(7),
        episode: EpisodeNumber(episode.clone()),
        mode: Mode::Sub,
        quality: QualityPref::Best,
        subtitles: SubtitleHandling::Embed,
    });

    let mut first = stage.open().await;
    let enqueued = first.downloads.enqueue(items.collect()).await.unwrap();
    assert_eq!(enqueued.added.len(), 24);
    let mut heard = first.until_downloaded(8).await;
    while stage.starts_of_ytdlp() < 10 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    first.downloads.close().await;
    let stored = stage.database.downloads().await.unwrap();
    let placed = stored.iter().filter(|row| row.state == JobState::Completed);
    assert_eq!(placed.count(), 8);
    let waiting = stored.iter().filter(|row| row.state == JobState::Queued);
    assert_eq!(waiting.count(), 16);

    let mut second = stage.open().await;
    // The list of a new start does not hold those that are done.
    heard.extend(second.until_downloaded(16).await);
    let list = second.downloads.list().await.unwrap();
    second.downloads.close().await;
    assert_eq!(list.jobs.len(), 16);

    let files = stage.database.download_files(None).await.unwrap();
    let mut found: Vec<_> = files.iter().map(|one| &one.file.episode.0).collect();
    found.sort_by_key(|episode| episode.parse::<u32>().unwrap());
    assert_eq!(found, episodes.iter().collect::<Vec<_>>());
    let videos = stage.root.path().join("videos");
    for DownloadFile { file, .. } in &files {
        let path = Path::new(&file.path);
        assert!(path.starts_with(&videos), "{path:?}");
        assert_eq!(path.components().count(), videos.components().count() + 2);
        assert_eq!(fs::read(path).unwrap(), whole(10), "{path:?}");
        assert_eq!(file.size_bytes, whole(10).len() as u64);
    }
    let left = fs::read_dir(videos.join(".moonreel-tmp")).unwrap();
    assert_eq!(left.count(), 0);
    assert_eq!(first.most.load(Ordering::SeqCst), 2);
    assert_eq!(second.most.load(Ordering::SeqCst), 2);
    // Twice only for the two that were cut off.
    assert_eq!(stage.starts_of_ytdlp(), 26);

    assert!(!format!("{heard:?}{list:?}").contains(SECRET));
    let files = ["test.db", "test.db-wal"].map(|name| fs::read(stage.root.path().join(name)));
    for file in files.into_iter().flatten() {
        assert!(!String::from_utf8_lossy(&file).contains(SECRET));
    }
}

#[tokio::test]
async fn a_cancelled_download_leaves_nothing_and_a_paused_one_its_parts() {
    let stage = Stage::new(&["yt-dlp", "ffmpeg"]).await;
    stage.finds("1", [link("half")]);
    let opened = stage.open().await;
    let downloads = &opened.downloads;
    let item = DownloadItem {
        anilist_id: AnilistId(7),
        episode: EpisodeNumber("1".into()),
        mode: Mode::Sub,
        quality: QualityPref::Best,
        subtitles: SubtitleHandling::Embed,
    };
    let id = downloads.enqueue(vec![item]).await.unwrap().added[0].id;
    let folder = stage
        .root
        .path()
        .join(format!("videos/.moonreel-tmp/moonreel-{id}"));
    stage.until_a_tool_waits().await;

    let command = |command| downloads.command(DownloadTarget::Job(id), command);
    let list = command(DownloadCommand::Pause).await.unwrap();
    assert_eq!(list.jobs[0].status.state, JobState::Paused);
    // Waits for the tool of the paused job, whose slot it needs no more.
    command(DownloadCommand::Resume).await.unwrap();
    stage.until_a_tool_waits().await;
    assert!(folder.join("video.mp4.part").exists());

    let list = command(DownloadCommand::Cancel).await.unwrap();
    assert!(list.jobs.is_empty());
    downloads.close().await;
    assert!(!folder.exists());
    assert!(stage.database.downloads().await.unwrap().is_empty());
    let after = downloads.list().await;
    assert!(matches!(after, Err(DownloadError::Internal(_))));
}

/// Serves a folder on this computer. While `is_shut`, segments from the sixth on have to wait.
async fn serve(
    folder: PathBuf,
    is_shut: watch::Receiver<bool>,
    asked: Arc<Mutex<Vec<String>>>,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let (folder, mut is_shut, asked) = (folder.clone(), is_shut.clone(), asked.clone());
            tokio::spawn(async move {
                let mut request = vec![0; 8192];
                let length = stream.read(&mut request).await.unwrap_or_default();
                let request = String::from_utf8_lossy(&request[..length]).into_owned();
                let path = request.split(' ').nth(1).unwrap_or("/none");
                // Asked as a proxy it gets the whole address.
                let name = path.rsplit('/').next().unwrap_or_default().to_owned();
                let has_referer = request.contains("https://page.example");
                asked.lock().unwrap().push(name.clone());
                let number: Option<u32> = name.get(5..8).and_then(|number| number.parse().ok());
                if number >= Some(5) {
                    is_shut.wait_for(|is_shut| !is_shut).await.unwrap();
                }
                let (status, body) = match fs::read(folder.join(name)) {
                    Ok(body) if has_referer => ("200 OK", body),
                    _ => ("403 Forbidden", Vec::new()),
                };
                let length = body.len();
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
                );
                // The tool may have been stopped meanwhile.
                let _ = stream.write_all(head.as_bytes()).await;
                let _ = stream.write_all(&body).await;
            });
        }
    });
    address
}

fn run_tool(name: &str, args: &str, folder: &Path) -> String {
    let done = std::process::Command::new(name)
        .args(args.split(' '))
        .current_dir(folder)
        .output()
        .unwrap();
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    String::from_utf8(done.stdout).unwrap() + &String::from_utf8_lossy(&done.stderr)
}

/// The real programs, against this computer and with a made-up video of 20 seconds.
struct Real {
    stage: Stage,
    worker: Worker,
    media: PathBuf,
    server: String,
    shut: watch::Sender<bool>,
    asked: Arc<Mutex<Vec<String>>>,
}

const HLS: &str = "-g 50 -f hls -hls_time 2 -hls_playlist_type vod";
const VIDEO: &str = "-f lavfi -i testsrc2=s=320x180:r=25:d=20";
const SOUND: &str = "-f lavfi -i sine=d=20 -c:a aac";

impl Real {
    async fn new() -> Self {
        let stage = Stage::new(&[]).await;
        let bin = stage.root.path().join("bin");
        for tool in ["yt-dlp", "ffmpeg", "ffprobe"] {
            let path = std::env::var_os("PATH").unwrap();
            let mut places = std::env::split_paths(&path).map(|folder| folder.join(tool));
            let place = places.find(|place| place.is_file()).unwrap();
            symlink(place, bin.join(tool)).unwrap();
        }
        let media = stage.root.path().join("media");
        fs::create_dir(&media).unwrap();
        let (shut, is_shut) = watch::channel(false);
        let asked = Arc::new(Mutex::new(Vec::new()));
        let server = serve(media.clone(), is_shut, asked.clone()).await;
        let path = "/usr/local/bin:/usr/bin:/bin".into();
        let worker = stage.worker_in(vec![(String::from("PATH"), path)]).await;
        Self {
            stage,
            worker,
            media,
            server,
            shut,
            asked,
        }
    }

    fn make(&self, args: &str) {
        run_tool("ffmpeg", &format!("-v error {args}"), &self.media);
    }

    /// Both in one.
    fn make_both(&self) {
        self.make(&format!(
            "{VIDEO} {SOUND} -pix_fmt yuv420p {HLS} -hls_segment_filename both-%03d.ts both.m3u8"
        ));
    }

    fn make_apart(&self) {
        self.make(&format!(
            "{VIDEO} -pix_fmt yuv420p {HLS} -hls_segment_filename only-%03d.ts video.m3u8"
        ));
        self.make(&format!(
            "{SOUND} {HLS} -hls_segment_filename tone-%03d.ts sound.m3u8"
        ));
    }

    fn link(&self, name: &str) -> StreamLink {
        StreamLink {
            url: format!("{}/{name}", self.server),
            referer: Some("https://page.example".into()),
            ..link("")
        }
    }

    fn link_apart(&self) -> StreamLink {
        StreamLink {
            audio_url: Some(format!("{}/sound.m3u8", self.server)),
            ..self.link("video.m3u8")
        }
    }

    fn has_asked_for(&self, end: &str) -> bool {
        let asked = self.asked.lock().unwrap();
        asked.iter().any(|name| name.ends_with(end))
    }

    /// Stops when `tool` has the first five fragments and waits for the sixth.
    async fn stop_half_way(&self, tool: Tool) {
        self.shut.send(true).unwrap();
        self.asked.lock().unwrap().clear();
        let stop = CancellationToken::new();
        let state = self.stage.folder().join("video.mp4.ytdl");
        let half = async {
            loop {
                let has_five =
                    fs::read_to_string(&state).is_ok_and(|text| text.contains("\"index\": 5"));
                if self.has_asked_for("005.ts") && (has_five || tool == Tool::Ffmpeg) {
                    return stop.cancel();
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        let run = self
            .worker
            .run(self.stage.order("1"), stop.clone(), Box::new(|_| {}));
        let (outcome, ()) = tokio::join!(run, half);
        assert!(matches!(outcome, Outcome::Stopped), "{outcome:?}");
        self.stage.assert_nothing_runs();
        self.shut.send(false).unwrap();
        self.asked.lock().unwrap().clear();
    }

    /// The video has all of its frames, its sound and its length, in the right container.
    fn assert_whole(&self, seconds: f64) {
        let folder = self.stage.folder();
        let about = run_tool(
            "ffprobe",
            "-v error -show_entries format=format_name,duration:stream=codec_name -of csv=p=0 video.mp4",
            &folder,
        );
        let last = about.lines().last().unwrap();
        let duration: f64 = last.rsplit(',').next().unwrap().parse().unwrap();
        assert!(
            about.contains("h264") && about.contains("aac") && about.contains("mp4"),
            "{about}"
        );
        assert!((duration - seconds).abs() < 0.5, "{about}");
        // Says so when a frame is broken or missing.
        let decoded = run_tool("ffmpeg", "-v error -xerror -i video.mp4 -f null -", &folder);
        assert_eq!(decoded, "");
    }
}

#[tokio::test]
#[ignore = "needs yt-dlp, ffmpeg and ffprobe"]
async fn the_real_tools_stop_go_on_and_leave_a_whole_video() {
    let real = Real::new().await;
    real.make_both();
    real.make_apart();
    let (both, apart) = (real.link("both.m3u8"), real.link_apart());

    let runs = [
        (&both, Tool::YtDlp, ""),
        (&apart, Tool::Ffmpeg, ""),
        // No other proxy is needed than the server itself.
        (&both, Tool::YtDlp, &real.server),
        (&apart, Tool::Ffmpeg, &real.server),
    ];
    for (link, tool, proxy) in runs {
        real.stage.set("network.proxy", json!(proxy)).await;
        real.stage.finds("1", [link.clone()]);
        real.stop_half_way(tool).await;

        let (outcome, news) = real.stage.run(&real.worker).await;
        assert!(matches!(outcome, Outcome::Downloaded { .. }), "{outcome:?}");
        assert!(
            news.iter()
                .any(|news| matches!(news, News::Progress(now) if now.fraction.is_some()))
        );
        real.assert_whole(20.0);
        assert_eq!(real.has_asked_for("-000.ts"), tool == Tool::Ffmpeg);
        fs::remove_dir_all(real.stage.folder()).unwrap();
    }
}

#[tokio::test]
#[ignore = "needs yt-dlp, ffmpeg and ffprobe"]
async fn the_real_yt_dlp_does_not_take_old_parts_for_a_shorter_stream() {
    let real = Real::new().await;
    real.make_both();
    real.stage.finds("1", [real.link("both.m3u8")]);
    real.stop_half_way(Tool::YtDlp).await;

    let playlist = fs::read_to_string(real.media.join("both.m3u8")).unwrap();
    let (start, _) = playlist.split_once("both-003.ts").unwrap();
    let (start, _) = start.rsplit_once("#EXTINF").unwrap();
    fs::write(
        real.media.join("both.m3u8"),
        format!("{start}#EXT-X-ENDLIST\n"),
    )
    .unwrap();

    let (outcome, _) = real.stage.run(&real.worker).await;
    assert!(matches!(outcome, Outcome::Downloaded { .. }), "{outcome:?}");
    real.assert_whole(6.0);
    assert!(real.has_asked_for("-000.ts"));
}

#[tokio::test]
#[ignore = "needs yt-dlp, ffmpeg and ffprobe"]
async fn the_real_ffmpeg_does_not_get_away_with_a_hole() {
    let real = Real::new().await;
    real.make_apart();
    fs::remove_file(real.media.join("only-003.ts")).unwrap();
    real.stage.finds("1", [real.link_apart()]);

    let (outcome, _) = real.stage.run(&real.worker).await;
    let Outcome::Failed(error) = outcome else {
        panic!("{outcome:?}")
    };
    assert!(
        error
            .to_string()
            .contains("a part of the episode is missing"),
        "{error}"
    );
    assert!(!real.stage.folder().join("video.mp4").exists());
}

#[tokio::test]
#[ignore = "needs yt-dlp, ffmpeg, ffprobe and curl"]
async fn the_real_tools_make_one_file_of_an_episode_and_its_subtitles() {
    let real = Real::new().await;
    // Large enough to be believed.
    real.make(&format!(
        "{VIDEO} {SOUND} -pix_fmt yuv420p -b:v 2M -minrate 2M -maxrate 2M -bufsize 2M \
         -x264-params nal-hrd=cbr {HLS} -hls_segment_filename both-%03d.ts both.m3u8"
    ));
    *real.stage.engine.curl.lock().unwrap() = Some("/usr/bin/curl".into());
    for (name, text) in [
        ("a.vtt", "WEBVTT\n\n00:01.000 --> 00:02.000\nHello\n"),
        ("a.srt", "1\n00:00:01,000 --> 00:00:02,000\nHello\n"),
        (
            "a.ass",
            "[Script Info]\nScriptType: v4.00+\n\n[Events]\n\
             Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n\
             Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,Hello\n",
        ),
    ] {
        fs::write(real.media.join(name), text).unwrap();
        let link = StreamLink {
            subtitle_url: Some(format!("{}/{name}", real.server)),
            ..real.link("both.m3u8")
        };
        real.stage.finds("1", [link]);
        let (outcome, news) = real.stage.run(&real.worker).await;
        assert!(matches!(outcome, Outcome::Downloaded { .. }), "{outcome:?}");
        assert!(news.contains(&News::Subtitles(None)), "{news:?}");

        let mut order = real.stage.finish_order();
        order.lengths.exact = Some(20.0);
        let placing = placed(real.stage.finish_with(&real.worker, &order).await);
        assert_eq!(placing.subtitles, FileSubtitles::Embedded, "{name}");
        assert_eq!(placing.incomplete, None);
        let folder = real.stage.root.path().join("videos");
        let about = run_tool(
            "ffprobe",
            "-v error -show_entries stream=codec_name:stream_tags=language -of csv=p=0 Show.mp4",
            &folder,
        );
        assert!(about.contains("mov_text,eng"), "{about}");
        let decoded = run_tool("ffmpeg", "-v error -xerror -i Show.mp4 -f null -", &folder);
        assert_eq!(decoded, "");
        fs::remove_file(folder.join("Show.mp4")).unwrap();
        fs::remove_dir_all(real.stage.folder()).unwrap();
    }
}

/// With pycryptodomex yt-dlp does it itself.
#[tokio::test]
#[ignore = "needs yt-dlp, ffmpeg and ffprobe"]
async fn an_encrypted_stream_becomes_a_whole_video_with_the_real_tools() {
    let real = Real::new().await;
    fs::write(real.media.join("key.bin"), [7; 16]).unwrap();
    fs::write(real.media.join("key.info"), "key.bin\nkey.bin\n").unwrap();
    real.make(&format!(
        "{VIDEO} {SOUND} -pix_fmt yuv420p {HLS} -hls_key_info_file key.info \
         -hls_segment_filename safe-%03d.ts safe.m3u8"
    ));
    for proxy in ["", &real.server] {
        real.stage.set("network.proxy", json!(proxy)).await;
        real.stage.finds("1", [real.link("safe.m3u8")]);
        let (outcome, news) = real.stage.run(&real.worker).await;
        assert!(matches!(outcome, Outcome::Downloaded { .. }), "{outcome:?}");
        assert!(news.iter().any(has_begun));
        real.assert_whole(20.0);
        fs::remove_dir_all(real.stage.folder()).unwrap();
    }
}
