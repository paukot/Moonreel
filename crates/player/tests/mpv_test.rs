// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used, clippy::panic)]

//! The mpv back end against src/bin/fake-mpv.rs.

use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use moonreel_common::ids::EpisodeNumber;
use moonreel_player::mpv::{Mpv, MpvParts, MpvSettings};
use moonreel_player::port::{Media, PlayerPort, PortCommand, PortError, PortEvent, PortEvents};
use moonreel_player::rules::is_the_end;
use moonreel_player::segments::{BySort, SkipSegment};
use moonreel_player::{LocalFile, NextOffer, Unavailable};
use moonreel_storage::SegmentKind;
use moonreel_tools::discovery::{Discovery, Tool};
use moonreel_tools::process::Processes;
use serde_json::Value;
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

struct Setup {
    mpv: Mpv,
    settings: Arc<Mutex<MpvSettings>>,
    processes: Processes,
    folder: TempDir,
    /// How much of the log was read. It is never emptied: the fake may be writing.
    known: Cell<usize>,
}

impl Setup {
    fn new() -> Self {
        Self::with("", env!("CARGO_BIN_EXE_fake-mpv").into())
    }

    fn with(mode: &str, program: PathBuf) -> Self {
        let user_paths = HashMap::from([(Tool::Mpv, program)]);
        Self::finding(user_paths, "".into(), mode)
    }

    fn finding(user_paths: HashMap<Tool, PathBuf>, search_path: OsString, mode: &str) -> Self {
        let folder = TempDir::new().unwrap();
        let settings = Arc::new(Mutex::new(MpvSettings {
            flatpak: false,
            extra_args: vec!["--fs".into()],
            key_next: "Shift+n".into(),
            key_cancel_next: "ESC".into(),
            key_skip: "TAB".into(),
            hints: BySort {
                intro: Some("{{key}} skips the intro".into()),
                outro: Some("{{key}} skips the outro".into()),
                recap: Some("{{key}} skips the recap".into()),
            },
            chapter_names: BySort {
                intro: Some("Intro".into()),
                outro: Some("Outro".into()),
                recap: Some("Recap".into()),
            },
            countdown: Some("Episode {{episode}} in {{seconds}}. {{key}} cancels".into()),
        }));
        let processes = Processes::default();
        let current = settings.clone();
        let mpv = Mpv::new(MpvParts {
            discovery: Arc::new(Discovery::new(
                processes.clone(),
                search_path,
                Vec::new(),
                folder.path().to_owned(),
                user_paths,
            )),
            processes: processes.clone(),
            env: vec![
                ("FAKE_MPV".into(), mode.into()),
                ("FAKE_MPV_LOG".into(), folder.path().join("log").into()),
            ],
            home: folder.path().to_owned(),
            sockets: folder.path().join("sockets"),
            settings: Box::new(move || current.lock().unwrap().clone()),
        });
        Self {
            mpv,
            settings,
            processes,
            folder,
            known: Cell::new(0),
        }
    }

    async fn load(&self, what: &str) -> PortEvents {
        self.mpv.load(media(what)).await.unwrap()
    }

    /// What mpv was told, since the last call.
    fn told(&self) -> String {
        let log = fs::read_to_string(self.folder.path().join("log")).unwrap();
        let known = self.known.replace(log.len());
        log[known..].into()
    }

    /// Waits until the log has `count` whole lines, and gives all of them.
    async fn lines(&self, count: usize) -> String {
        let lines = async {
            loop {
                let log = fs::read_to_string(self.folder.path().join("log")).unwrap_or_default();
                if log.matches('\n').count() >= count {
                    break log;
                }
                tokio::task::yield_now().await;
            }
        };
        let lines = tokio::time::timeout(Duration::from_secs(20), lines).await;
        lines.unwrap_or_else(|_| panic!("mpv did not write {count} lines"))
    }

    /// Waits until no mpv runs any more.
    async fn mpv_is_gone(&self) {
        let log = fs::File::open(self.folder.path().join("log")).unwrap();
        let gone = async {
            while log.try_lock().is_err() {
                tokio::task::yield_now().await;
            }
        };
        let gone = tokio::time::timeout(Duration::from_secs(20), gone).await;
        assert!(gone.is_ok(), "mpv still runs");
    }

    fn starts(&self) -> usize {
        self.told().matches("started ").count()
    }
}

fn media(what: &str) -> Media {
    Media {
        title: "Big Show Episode 2".into(),
        show: "Big Show".into(),
        episode: "2".into(),
        url: format!("https://example.invalid/{what}"),
        is_file: false,
        referer: Some("https://referer.invalid/".into()),
        origin: None,
        hls: true,
        audio_url: None,
        subtitle_url: None,
        extra_subtitles: Vec::new(),
        start: 5.0,
        paused: false,
        volume: 80,
        muted: false,
        speed: 1.0,
        subtitles_visible: true,
        subtitle_scale: 1.0,
    }
}

async fn next(events: &mut PortEvents) -> Option<PortEvent> {
    let next = tokio::time::timeout(Duration::from_secs(20), events.recv());
    next.await.unwrap_or_else(|_| panic!("no event"))
}

async fn some(events: &mut PortEvents, count: usize) -> Vec<PortEvent> {
    let mut seen = Vec::new();
    for _ in 0..count {
        seen.push(next(events).await.unwrap());
    }
    seen
}

/// Every file of the fake starts with these. None of them is the 77 of the file before.
fn beginning() -> Vec<PortEvent> {
    vec![
        PortEvent::Duration(100.0),
        PortEvent::Loaded,
        PortEvent::Position(5.0),
    ]
}

#[tokio::test]
async fn an_episode_is_loaded_step_by_step() {
    let setup = Setup::new();

    let mut events = setup.load("plays").await;

    assert_eq!(some(&mut events, 3).await, beginning());
    insta::assert_snapshot!(setup.told());
}

#[tokio::test]
async fn what_happens_in_mpv_is_told() {
    let rows = [
        ("ends", vec![PortEvent::EndOfFile]),
        ("fails", vec![PortEvent::Failed("loading failed".into())]),
        // By the user, in mpv.
        ("stops", vec![PortEvent::Closed]),
        ("quits", vec![PortEvent::Closed]),
        ("hangs up", vec![PortEvent::ControlLost]),
        ("junk", vec![]),
        (
            "keys",
            vec![
                PortEvent::NextPressed,
                PortEvent::SkipPressed,
                PortEvent::CancelNextPressed,
            ],
        ),
        (
            "changes",
            vec![
                PortEvent::Paused(true),
                PortEvent::Volume(100),
                PortEvent::Muted(true),
                PortEvent::Speed(1.5),
                PortEvent::SubtitlesVisible(false),
                PortEvent::Buffering(true),
                PortEvent::BufferedUntil(20.5),
            ],
        ),
    ];
    for (what, expected) in rows {
        let setup = Setup::new();
        let mut events = setup.load(what).await;
        let mut all = if what == "fails" { vec![] } else { beginning() };
        all.extend(expected);
        assert_eq!(some(&mut events, all.len()).await, all, "{what}");
    }
}

#[tokio::test]
async fn the_next_episode_uses_the_same_mpv_and_hears_nothing_of_the_last() {
    let setup = Setup::new();
    let mut first = setup.load("plays").await;
    some(&mut first, 3).await;

    setup.mpv.command(PortCommand::Unload).await.unwrap();
    let mut second = setup.load("plays").await;

    assert_eq!(some(&mut second, 3).await, beginning());
    // The listener of the first one was let go, and its stop was not told.
    assert_eq!(next(&mut first).await, None);
    assert_eq!(setup.starts(), 1);
}

#[tokio::test]
async fn a_jump_is_told_where_it_ends() {
    let setup = Setup::new();
    let mut events = setup.load("plays").await;
    some(&mut events, 3).await;

    setup.mpv.command(PortCommand::SeekTo(42.0)).await.unwrap();

    assert_eq!(
        some(&mut events, 3).await,
        [
            PortEvent::Seeking,
            PortEvent::Position(42.0),
            PortEvent::Seeked(42.0)
        ]
    );
}

#[tokio::test]
async fn the_skip_key_is_taken_for_the_session_and_given_back() {
    let setup = Setup::new();

    setup.load("plays").await;

    let told = setup.told();
    assert!(told.contains(r#"["keybind","TAB","script-message moonreel skip"]"#));

    setup.mpv.stop().await;

    let told = setup.told();
    assert!(told.contains(r#"["keybind","TAB","ignore"]"#), "{told}");
}

#[tokio::test]
async fn an_offer_to_skip_is_shown_and_taken_away() {
    let setup = Setup::new();
    setup.load("plays").await;
    setup.told();
    let offer = |kind| setup.mpv.command(PortCommand::SkipOffer(kind));

    offer(Some(SegmentKind::MixedEd)).await.unwrap();
    assert_eq!(
        setup.told(),
        "[\"show-text\",\"TAB skips the outro\",5000]\n"
    );

    offer(None).await.unwrap();
    assert_eq!(setup.told(), "[\"show-text\",\"\",1]\n");

    // There is nothing of Moonreel's left to take away, and what mpv shows stays.
    offer(None).await.unwrap();
    assert_eq!(setup.told(), "");
}

#[tokio::test]
async fn the_hint_names_the_key_that_is_bound() {
    let setup = Setup::new();
    setup.load("plays").await;
    // Changed while the session holds its keys: the new one is bound from the next session on.
    setup.settings.lock().unwrap().key_skip = "s".into();
    setup.told();

    let offer = PortCommand::SkipOffer(Some(SegmentKind::MixedEd));
    setup.mpv.command(offer).await.unwrap();

    assert_eq!(
        setup.told(),
        "[\"show-text\",\"TAB skips the outro\",5000]\n"
    );
}

#[tokio::test]
async fn there_is_no_hint_for_a_key_that_mpv_did_not_take() {
    let setup = Setup::new();
    setup.settings.lock().unwrap().key_skip = "Tabulator".into();
    setup.load("plays").await;
    setup.told();

    let offer = PortCommand::SkipOffer(Some(SegmentKind::Op));
    setup.mpv.command(offer).await.unwrap();

    assert_eq!(setup.told(), "");
}

#[tokio::test]
async fn segments_are_chapters_of_the_file() {
    let setup = Setup::new();
    setup.load("plays").await;
    setup.told();
    let segment = |kind, start, end| SkipSegment { kind, start, end };
    let segments = vec![
        segment(SegmentKind::Recap, 0.0, 10.0),
        // It begins where the recap ends.
        segment(SegmentKind::Op, 10.0, 30.0),
        segment(SegmentKind::Ed, 80.0, 100.0),
    ];

    let chapters = PortCommand::Chapters(segments);
    setup.mpv.command(chapters).await.unwrap();

    let told: serde_json::Value = serde_json::from_str(setup.told().trim()).unwrap();
    let chapter = |time: f64, title: &str| serde_json::json!({ "time": time, "title": title });
    assert_eq!(
        told,
        serde_json::json!([
            "set_property",
            "chapter-list",
            [
                chapter(0.0, "Recap"),
                chapter(10.0, "Intro"),
                chapter(30.0, ""),
                chapter(80.0, "Outro"),
                chapter(100.0, ""),
            ]
        ])
    );
}

#[tokio::test]
async fn commands_reach_mpv_as_values() {
    let setup = Setup::new();
    setup.load("plays").await;
    setup.told();

    for command in [
        PortCommand::Pause(true),
        PortCommand::SeekBy(-5.0),
        PortCommand::Volume(30),
        PortCommand::Muted(true),
        PortCommand::Speed(1.5),
        PortCommand::SubtitlesVisible(false),
        PortCommand::SubtitleDelay(0.5),
        PortCommand::AudioDelay(-0.5),
    ] {
        setup.mpv.command(command).await.unwrap();
    }

    insta::assert_snapshot!(setup.told());
}

#[tokio::test]
async fn the_countdown_takes_its_key_only_while_it_runs() {
    let setup = Setup::new();
    let mut events = setup.load("ends").await;
    some(&mut events, 4).await;
    setup.told();

    let offer = NextOffer {
        episode: EpisodeNumber("2.5".into()),
        seconds: 1,
    };
    let countdown = PortCommand::Countdown(Some(offer));
    setup.mpv.command(countdown).await.unwrap();
    // The text comes from a task of its own.
    let mut told = String::new();
    while !told.contains("show-text") {
        tokio::task::yield_now().await;
        told += &setup.told();
    }
    assert!(told.contains(r#"["show-text","Episode 2.5 in 1. ESC cancels",1500]"#));
    assert!(told.contains(r#"["keybind","ESC","script-message moonreel cancel-next"]"#));

    setup
        .mpv
        .command(PortCommand::Countdown(None))
        .await
        .unwrap();
    let told = setup.told();
    assert!(told.contains(r#"["keybind","ESC","ignore"]"#), "{told}");
    assert!(!told.contains("Shift+n"));
}

#[tokio::test]
async fn a_stopped_mpv_has_no_window_and_waits_ten_minutes() {
    let setup = Setup::new();
    let mut events = setup.load("plays").await;
    some(&mut events, 3).await;
    setup.told();

    setup.mpv.stop().await;

    assert_eq!(next(&mut events).await, None);
    let told = setup.told();
    let gives_back = r#"["keybind","Shift+n","show-text \"the user's own\""]"#;
    assert!(told.contains(gives_back), "{told}");
    assert!(told.contains(r#"["set_property","force-window",false]"#));
    assert!(!told.contains("quit"));

    // It is used again, and then has its window back.
    setup.load("plays").await;
    let told = setup.told();
    assert!(!told.contains("started "));
    assert!(told.contains(r#"["set_property","force-window","immediate"]"#));

    setup.mpv.stop().await;
    setup.told();
    tokio::time::pause();
    tokio::time::sleep(Duration::from_secs(599)).await;
    assert_eq!(setup.told(), "");
    tokio::time::sleep(Duration::from_secs(2)).await;
    tokio::time::resume();
    let mut told = String::new();
    while !told.contains("quit") {
        tokio::task::yield_now().await;
        told += &setup.told();
    }
}

#[tokio::test]
async fn an_mpv_that_the_user_closed_is_started_again() {
    let setup = Setup::new();
    let mut events = setup.load("quits").await;
    some(&mut events, 4).await;

    let mut events = setup.load("plays").await;

    assert_eq!(some(&mut events, 3).await, beginning());
    assert_eq!(setup.starts(), 2);
}

#[tokio::test]
async fn other_arguments_need_another_mpv() {
    let setup = Setup::new();
    setup.load("plays").await;
    setup.settings.lock().unwrap().extra_args.clear();

    setup.load("plays").await;

    assert_eq!(setup.starts(), 2);
}

#[tokio::test]
async fn an_mpv_that_does_not_start_is_an_error_and_leaves_nothing() {
    for (mode, reason, waits_for_a_timer) in [
        ("ends at once", "mpv ended at once", false),
        ("no socket", "no control socket: ", true),
    ] {
        let setup = Setup::with(mode, env!("CARGO_BIN_EXE_fake-mpv").into());
        // The version check runs on the real clock.
        assert!(setup.mpv.info().await.available);
        // A paused clock jumps ahead while a real process takes its time to end.
        if waits_for_a_timer {
            tokio::time::pause();
        }

        let PortError(error) = setup.mpv.load(media("plays")).await.err().unwrap();

        assert!(error.starts_with(reason), "{error}");
        if waits_for_a_timer {
            tokio::time::resume();
        }
        // Returns once every process is gone.
        setup.processes.shutdown().await;
    }
}

#[tokio::test]
async fn quitting_ends_mpv_and_removes_the_socket() {
    let setup = Setup::new();
    setup.load("plays").await;

    setup.mpv.quit().await;

    assert!(setup.told().ends_with("[\"quit\"]\n"));
    let sockets = setup.folder.path().join("sockets");
    assert_eq!(fs::read_dir(sockets).unwrap().count(), 0);
}

#[tokio::test]
async fn the_socket_is_closed_to_other_users() {
    let setup = Setup::new();
    let sockets = setup.folder.path().join("sockets");
    fs::create_dir(&sockets).unwrap();
    fs::set_permissions(&sockets, fs::Permissions::from_mode(0o777)).unwrap();

    setup.load("plays").await;

    let mode = fs::metadata(&sockets).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);

    let setup = Setup::new();
    symlink(&sockets, setup.folder.path().join("sockets")).unwrap();
    assert!(setup.mpv.load(media("plays")).await.is_err());
}

#[tokio::test]
async fn an_mpv_that_is_missing_is_looked_for_again() {
    let folder = TempDir::new().unwrap();
    let program = folder.path().join("mpv");
    let setup = Setup::with("", program.clone());
    let info = setup.mpv.info().await;
    assert_eq!(info.reason, Some(Unavailable::NotInstalled));
    assert!(setup.mpv.load(media("plays")).await.is_err());

    symlink(env!("CARGO_BIN_EXE_fake-mpv"), &program).unwrap();

    let info = setup.mpv.info().await;
    assert!(info.available);
    assert_eq!(info.version.as_deref(), Some("0.42.0"));
    setup.load("plays").await;
}

#[tokio::test]
async fn a_file_ends_before_the_next_is_prepared_when_mpv_resets_options() {
    let setup = Setup::with("resets", env!("CARGO_BIN_EXE_fake-mpv").into());
    let mut events = setup.load("plays").await;
    some(&mut events, 3).await;
    setup.told();

    // Another quality: nothing has unloaded the file.
    let mut events = setup.load("plays").await;

    let told = setup.told();
    let place = |what: &str| told.find(what).unwrap();
    assert!(place(r#"["stop"]"#) < place("options undone"));
    assert!(place("options undone") < place("set_property"));
    assert_eq!(some(&mut events, 3).await, beginning());
}

#[tokio::test]
async fn a_stopped_mpv_is_kept_when_it_resets_options() {
    let setup = Setup::with("resets", env!("CARGO_BIN_EXE_fake-mpv").into());
    let mut events = setup.load("plays").await;
    some(&mut events, 3).await;

    setup.mpv.stop().await;

    let told = setup.told();
    assert!(told.contains("options undone"), "{told}");
    assert!(!told.contains("quit"), "{told}");
    setup.load("plays").await;
    assert_eq!(setup.starts(), 0);
}

#[tokio::test]
async fn an_mpv_that_hangs_is_killed_within_the_time_of_a_stop() {
    // The second one is given up long before.
    for (seconds, in_time) in [(2.0, true), (0.1, false)] {
        let setup = Setup::new();
        let mut events = setup.load("hangs").await;
        some(&mut events, 3).await;
        tokio::time::pause();

        let patience = Duration::from_secs_f64(seconds);
        let stopped = tokio::time::timeout(patience, setup.mpv.stop()).await;

        assert_eq!(stopped.is_ok(), in_time);
        tokio::time::resume();
        setup.mpv_is_gone().await;
    }
}

#[tokio::test]
async fn arguments_that_mpv_cannot_start_with_are_given_up() {
    let setup = Setup::new();
    setup.settings.lock().unwrap().extra_args = vec!["-vo".into(), "gpu".into()];

    let mut events = setup.load("plays").await;
    assert_eq!(some(&mut events, 3).await, beginning());

    // They have not changed, so there is no reason for another one.
    setup.load("plays").await;
    assert_eq!(setup.starts(), 1);
}

/// Answers every request with the first half of the file, and then drops the connection.
async fn serve_half(file: PathBuf) -> String {
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = server.local_addr().unwrap();
    let bytes = fs::read(file).unwrap();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = server.accept().await {
            let mut request = vec![0; 4096];
            let read = stream.read(&mut request).await.unwrap_or(0);
            let asks_for_a_part = String::from_utf8_lossy(&request[..read])
                .lines()
                .any(|line| line.starts_with("Range: bytes=") && line != "Range: bytes=0-");
            if asks_for_a_part {
                continue;
            }
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nContent-Length: {}\r\n\r\n",
                bytes.len()
            );
            // mpv may have left already.
            let _ = stream.write_all(head.as_bytes()).await;
            let _ = stream.write_all(&bytes[..bytes.len() / 2]).await;
        }
    });
    format!("http://{address}/clip.mp4")
}

fn make_clip(file: &Path) {
    let made = std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x180:rate=24",
        ])
        .args(["-t", "40", "-c:v", "mpeg4", "-movflags", "+faststart"])
        .arg(file)
        .status()
        .unwrap();
    assert!(made.success());
}

/// What a session keeps of the events.
#[derive(Default)]
struct Followed {
    position: f64,
    duration: Option<f64>,
}

impl Followed {
    async fn until(&mut self, events: &mut PortEvents, wanted: impl Fn(&PortEvent) -> bool) {
        loop {
            let event = next(events).await.unwrap();
            match &event {
                PortEvent::Position(seconds) => self.position = *seconds,
                PortEvent::Duration(seconds) => self.duration = Some(*seconds),
                _ => {}
            }
            if wanted(&event) {
                return;
            }
        }
    }

    fn is_the_end(&self) -> bool {
        is_the_end(self.position, self.duration)
    }
}

/// Run by hand (docs/15-testing.md, Player). Plays a local clip, without a window.
#[tokio::test]
#[ignore = "needs mpv and ffmpeg"]
async fn a_real_mpv_plays_what_the_fake_one_pretends_to() {
    let search_path = std::env::var_os("PATH").unwrap();
    let setup = Setup::finding(HashMap::new(), search_path, "");
    // The last ones would take the control away, if they counted.
    setup.settings.lock().unwrap().extra_args = [
        "--no-config",
        "--vo=null",
        "--ao=null",
        "--idle=no",
        "--keep-open=yes",
        "--input-ipc-server=/nowhere/mpv.sock",
        "a film.mkv",
        "--",
    ]
    .map(String::from)
    .to_vec();
    let clip = setup.folder.path().join("a clip.mp4");
    make_clip(&clip);
    let local = Media {
        // Data, whatever it looks like.
        title: "--quit ${path} \"; quit".into(),
        url: clip.to_str().unwrap().into(),
        hls: false,
        ..media("")
    };

    let mut events = setup.mpv.load(local.clone()).await.unwrap();
    let mut whole = Followed::default();
    let has_started = |event: &PortEvent| matches!(event, PortEvent::Position(at) if *at >= 5.0);
    whole.until(&mut events, has_started).await;
    setup.mpv.command(PortCommand::SeekTo(38.0)).await.unwrap();
    let is_over = |event: &PortEvent| *event == PortEvent::EndOfFile;
    whole.until(&mut events, is_over).await;
    assert!(whole.is_the_end(), "{}", whole.position);

    // The same mpv, and a stream that breaks off: it reports that as the end, too.
    let half = Media {
        url: serve_half(clip).await,
        start: 0.0,
        speed: 8.0,
        ..local
    };
    let mut events = setup.mpv.load(half).await.unwrap();
    let mut broken = Followed::default();
    broken.until(&mut events, is_over).await;
    assert_eq!(broken.duration.map(f64::round), Some(40.0));
    assert!(!broken.is_the_end(), "{}", broken.position);

    setup.mpv.stop().await;
    setup.mpv.quit().await;
    setup.processes.shutdown().await;
}

/// Run by hand, like the one above.
#[tokio::test]
#[ignore = "needs mpv and ffmpeg"]
async fn a_real_mpv_takes_another_quality_whatever_the_user_has_set() {
    let clip = TempDir::new().unwrap();
    let file = clip.path().join("clip.mp4");
    make_clip(&file);
    for extra_args in [
        vec!["--no-config", "--vo=null", "--ao=null"],
        vec![
            "--no-config",
            "--vo=null",
            "--ao=null",
            "--reset-on-next-file=all",
        ],
    ] {
        let search_path = std::env::var_os("PATH").unwrap();
        let setup = Setup::finding(HashMap::new(), search_path, "");
        let extra_args = extra_args.into_iter().map(String::from).collect();
        setup.settings.lock().unwrap().extra_args = extra_args;
        let local = Media {
            url: file.to_str().unwrap().into(),
            hls: false,
            ..media("")
        };
        let mut first = setup.mpv.load(local.clone()).await.unwrap();
        let plays = |event: &PortEvent| matches!(event, PortEvent::Position(at) if *at > 5.0);
        Followed::default().until(&mut first, plays).await;

        let first_again = local.clone();
        let there = Media {
            start: 30.0,
            paused: true,
            ..local
        };
        let mut second = setup.mpv.load(there).await.unwrap();

        let mut followed = Followed::default();
        let is_there = |event: &PortEvent| matches!(event, PortEvent::Position(_));
        followed.until(&mut second, is_there).await;
        assert!(
            (29.0..31.0).contains(&followed.position),
            "{}",
            followed.position
        );
        // Told with the position it stands at, and not taken back.
        setup.mpv.command(PortCommand::SeekTo(35.0)).await.unwrap();
        let jumped = |event: &PortEvent| {
            assert_ne!(*event, PortEvent::Paused(false));
            matches!(event, PortEvent::Seeked(_))
        };
        followed.until(&mut second, jumped).await;

        // Still the first one after a stop.
        setup.mpv.stop().await;
        setup.mpv.load(first_again).await.unwrap();
        let sockets = fs::read_dir(setup.folder.path().join("sockets")).unwrap();
        let sockets: Vec<_> = sockets.map(|one| one.unwrap().file_name()).collect();
        assert_eq!(sockets.len(), 1);
        assert!(sockets[0].to_str().unwrap().ends_with("-0.sock"));
        setup.mpv.quit().await;
    }
}

/// Run by hand, like the one above.
#[tokio::test]
#[ignore = "needs mpv and ffmpeg"]
async fn a_real_mpv_plays_a_downloaded_file_with_its_own_subtitles_only() {
    let search_path = std::env::var_os("PATH").unwrap();
    let setup = Setup::finding(HashMap::new(), search_path, "");
    let extra_args = ["--no-config", "--vo=null", "--ao=null", "--sub-auto=fuzzy"];
    setup.settings.lock().unwrap().extra_args = extra_args.map(String::from).to_vec();
    let place = |name: &str| setup.folder.path().join(format!("It's 100% #a, {name}"));
    let text = |path: PathBuf| path.to_str().unwrap().to_owned();
    make_clip(&place("Episode 1.mp4"));
    for number in ["1", "10"] {
        let subtitles = "WEBVTT\n\n00:00.000 --> 00:30.000\nhere\n";
        fs::write(place(&format!("Episode {number}.en.vtt")), subtitles).unwrap();
    }
    let sidecar = text(place("Episode 1.en.vtt"));
    let mut file = LocalFile {
        path: text(place("Episode 1.mp4")),
        sidecar: Some(sidecar.clone()),
        ..LocalFile::default()
    };
    let plays = |event: &PortEvent| matches!(event, PortEvent::Position(at) if *at > 0.0);
    for expected in [vec![sidecar], vec![]] {
        let media = Media::of_file("Show Episode 1".into(), &file);
        let mut events = setup.mpv.load(media).await.unwrap();
        Followed::default().until(&mut events, plays).await;
        assert_eq!(subtitle_files(&setup).await, expected);
        // Kept as the only file, although others lie beside it.
        file.sidecar = None;
    }
    setup.mpv.quit().await;
    setup.processes.shutdown().await;
}

/// Run by hand, like the one above. Both ways in which the user's own mpv plays a whole folder.
#[tokio::test]
#[ignore = "needs mpv with its script autoload.lua, and ffmpeg"]
async fn a_real_mpv_plays_no_other_file_of_the_folder() {
    const AUTOLOAD: &str = "/usr/share/mpv/scripts/autoload.lua";
    for by_script in [true, false] {
        let search_path = std::env::var_os("PATH").unwrap();
        let setup = Setup::finding(HashMap::new(), search_path, "");
        let config = setup.folder.path().join("config");
        fs::create_dir_all(config.join("scripts")).unwrap();
        if by_script {
            fs::copy(AUTOLOAD, config.join("scripts/autoload.lua")).unwrap();
        } else {
            fs::write(config.join("mpv.conf"), "autocreate-playlist=same\n").unwrap();
        }
        let config = format!("--config-dir={}", config.display());
        let extra_args = [&config, "--vo=null", "--ao=null"];
        setup.settings.lock().unwrap().extra_args = extra_args.map(String::from).to_vec();
        let shows = setup.folder.path().join("Show");
        fs::create_dir(&shows).unwrap();
        let place = |number: u32| shows.join(format!("Show Episode {number}.mp4"));
        make_clip(&place(2));
        for number in [1, 3] {
            fs::copy(place(2), place(number)).unwrap();
        }
        let path = place(2).to_str().unwrap().to_owned();
        let file = LocalFile {
            path: path.clone(),
            ..LocalFile::default()
        };
        let media = Media {
            start: 38.0,
            ..Media::of_file("Show Episode 2".into(), &file)
        };

        let mut events = setup.mpv.load(media).await.unwrap();
        let is_over = |event: &PortEvent| *event == PortEvent::EndOfFile;
        Followed::default().until(&mut events, is_over).await;

        let playlist = property(&setup, "playlist").await;
        let files = playlist.as_array().unwrap().iter();
        let files: Vec<_> = files.map(|entry| entry["filename"].as_str()).collect();
        assert_eq!(files, [Some(path.as_str())], "by a script: {by_script}");
        setup.mpv.quit().await;
        setup.processes.shutdown().await;
    }
}

/// The subtitle files that mpv has loaded, by its own word.
async fn subtitle_files(setup: &Setup) -> Vec<String> {
    let tracks = property(setup, "track-list").await;
    let tracks = tracks.as_array().unwrap().iter();
    let names = tracks.filter_map(|track| track["external-filename"].as_str());
    names.map(String::from).collect()
}

async fn property(setup: &Setup, name: &str) -> Value {
    let mut sockets = fs::read_dir(setup.folder.path().join("sockets")).unwrap();
    let socket = sockets.next().unwrap().unwrap().path();
    let stream = tokio::net::UnixStream::connect(socket).await.unwrap();
    let (answers, mut asks) = stream.into_split();
    let ask = format!("{{\"command\":[\"get_property\",\"{name}\"],\"request_id\":77}}\n");
    asks.write_all(ask.as_bytes()).await.unwrap();
    let mut lines = BufReader::new(answers).lines();
    loop {
        let line = lines.next_line().await.unwrap().unwrap();
        let answer: Value = serde_json::from_str(&line).unwrap();
        if answer["request_id"] == 77 {
            return answer["data"].clone();
        }
    }
}

/// A `flatpak` that runs the fake in the place of the mpv of a Flatpak, and writes down what it
/// was told to share.
fn flatpak(folder: &TempDir) -> OsString {
    let program = folder.path().join("flatpak");
    let script = format!(
        "#!/bin/sh\n\
         [ \"$*\" = \"run io.mpv.Mpv --version\" ] && {{ echo mpv v0.42.0; exit 0; }}\n\
         [ \"$1\" = run ] || exit 1\n\
         shift\n\
         case $1 in --filesystem=*) echo \"$1\" >> '{}'; shift ;; esac\n\
         [ \"$1\" = io.mpv.Mpv ] || exit 1\n\
         shift\n\
         exec '{}' \"$@\"\n",
        folder.path().join("shared").display(),
        env!("CARGO_BIN_EXE_fake-mpv"),
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    folder.path().into()
}

#[tokio::test]
async fn a_flatpak_mpv_is_driven_over_a_socket_it_may_see() {
    let bin = TempDir::new().unwrap();
    // Without another mpv, and then over one that works when the settings ask for it.
    for asked_for in [false, true] {
        let own = asked_for.then(|| (Tool::Mpv, env!("CARGO_BIN_EXE_fake-mpv").into()));
        let setup = Setup::finding(own.into_iter().collect(), flatpak(&bin), "");
        setup.settings.lock().unwrap().flatpak = asked_for;

        let mut events = setup.load("plays").await;

        assert_eq!(some(&mut events, 3).await, beginning());
        let told = setup.told();
        // The last of two wins: no window before the socket is known to work.
        assert!(told.contains(r#""--force-window=immediate""#), "{told}");
        assert!(
            told.contains(r#""--no-terminal","--force-window=no"]"#),
            "{told}"
        );
        let shared = fs::read_to_string(bin.path().join("shared")).unwrap();
        let sockets = setup.folder.path().join("sockets");
        assert_eq!(
            shared.lines().last().unwrap(),
            format!("--filesystem={}", sockets.display())
        );
        setup.mpv.quit().await;
        setup.processes.shutdown().await;
    }
}

#[tokio::test]
async fn a_flatpak_mpv_without_a_socket_gets_its_file_on_the_command_line() {
    let bin = TempDir::new().unwrap();
    let setup = Setup::finding(HashMap::new(), flatpak(&bin), "no socket");
    let go = setup.folder.path().join("go");
    let made = std::process::Command::new("mkfifo").arg(&go).status();
    assert!(made.unwrap().success());

    let load = setup.load("plays");
    tokio::pin!(load);
    // The wait for the socket runs on a paused clock. It is paused only once the first fake has
    // said that it runs, which it could not do in the time that is left after that.
    tokio::select! {
        _ = &mut load => panic!("loaded without a word from mpv"),
        _ = setup.lines(1) => {}
    }
    tokio::time::pause();
    let mut events = load.await;
    tokio::time::resume();

    let first = [PortEvent::LaunchOnly, PortEvent::Loaded];
    assert_eq!(some(&mut events, 2).await, first);
    let told = setup.lines(2).await;
    let second = told.lines().last().unwrap();
    assert!(
        second.ends_with(r#""--","https://example.invalid/plays"]"#),
        "{second}"
    );
    assert!(!second.contains("input-ipc-server"), "{second}");
    assert!(
        second.contains(r#""--fs","--force-window=immediate""#),
        "{second}"
    );

    // It stays when Moonreel ends, and is ended by a stop.
    setup.mpv.quit().await;
    // A close would be carried out by a task of its own, which gets its turn here.
    tokio::task::yield_now().await;
    // Open for reading as well, so that this does not wait for an mpv that is gone.
    let mut ask = fs::File::options().read(true).write(true).open(go).unwrap();
    writeln!(ask, "go").unwrap();
    assert_eq!(setup.lines(3).await.lines().last(), Some("still"));
    setup.mpv.stop().await;
    setup.mpv_is_gone().await;
}
