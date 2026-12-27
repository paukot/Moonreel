// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::panic)]

//! The players that are started and only waited for, with a shell script in the place of one.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use moonreel_common::ids::StreamLink;
use moonreel_player::launch_only::{LaunchOnly, LaunchOnlyParts};
use moonreel_player::port::{Media, PlayerPort, PortEvent, PortEvents};
use moonreel_storage::settings::Backend;
use moonreel_tools::discovery::{Discovery, Tool};
use moonreel_tools::process::Processes;
use tempfile::TempDir;

/// Longer than the script of a test takes to end.
const LONG: Duration = Duration::from_secs(60);

struct Setup {
    folder: TempDir,
    command: Arc<Mutex<Vec<String>>>,
    port: LaunchOnly,
    processes: Processes,
}

/// A player that runs `body` after writing its arguments to `args`. The first run of it has
/// the number 1, in `n`: each run has a named pipe of its own, `alive1` or `alive2`.
fn setup(backend: Backend, settles: Duration, body: &str) -> Setup {
    let folder = TempDir::new().unwrap();
    let path = folder.path();
    for name in ["alive1", "alive2", "go"] {
        let made = std::process::Command::new("mkfifo")
            .arg(path.join(name))
            .status();
        assert!(made.unwrap().success());
    }
    let program = path.join("player");
    let script = format!(
        "#!/bin/sh\n\
         [ \"$1\" = --version ] && {{ echo VLC version 3.0.24; exit 0; }}\n\
         cd '{}'\n\
         printf '%s\\n' \"$@\" > args\n\
         n=$(($(cat n 2>/dev/null || echo 0) + 1)); echo $n > n\n\
         {body}\n",
        path.display()
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();

    let processes = Processes::default();
    let user_paths = HashMap::from([(Tool::Vlc, program.clone())]);
    let env = vec![("PATH".into(), std::env::var_os("PATH").unwrap())];
    let discovery = Arc::new(Discovery::new(
        processes.clone(),
        std::ffi::OsString::new(),
        env.clone(),
        path.to_owned(),
        user_paths,
    ));
    let command = Arc::new(Mutex::new(vec![
        program.to_string_lossy().into_owned(),
        "{url}".into(),
        "{episode}".into(),
    ]));
    let chosen = command.clone();
    let parts = LaunchOnlyParts {
        discovery,
        processes: processes.clone(),
        env,
        home: path.to_owned(),
        custom_command: Box::new(move || chosen.lock().unwrap().clone()),
        settles,
    };
    Setup {
        port: LaunchOnly::new(backend, Arc::new(parts)),
        folder,
        command,
        processes,
    }
}

/// Runs until it is asked to end, and says both.
const STAYS: &str = "exec 3>alive$n; trap 'echo asked >&3; exit 0' TERM; \
                     sleep 1000 & echo ready >&3; wait";
/// Runs until a test writes to `go`, and says that it was still there.
const WAITS: &str = "exec 3>alive$n; echo ready >&3; read line < go; echo still >&3";

fn media() -> Media {
    let link = StreamLink {
        quality: "1080p".into(),
        server: "a".into(),
        url: "https://example.invalid/master.m3u8".into(),
        referer: None,
        origin: None,
        hls: true,
        audio_url: None,
        subtitle_url: None,
    };
    Media {
        episode: "2.5".into(),
        ..Media::of("Big Show Episode 2.5".into(), &link)
    }
}

impl Setup {
    /// The pipe of the run of that number, once it says that it is ready.
    async fn ready(&self, run: u32) -> BufReader<File> {
        let path: PathBuf = self.folder.path().join(format!("alive{run}"));
        tokio::task::spawn_blocking(move || {
            let mut pipe = BufReader::new(File::open(path).unwrap());
            let mut line = String::new();
            pipe.read_line(&mut line).unwrap();
            assert_eq!(line, "ready\n");
            pipe
        })
        .await
        .unwrap()
    }

    fn args(&self) -> Vec<String> {
        let args = fs::read_to_string(self.folder.path().join("args")).unwrap();
        args.lines().map(String::from).collect()
    }

    fn go(&self) -> File {
        // Open for reading as well, so that this does not wait for a player that is gone.
        let path = self.folder.path().join("go");
        let mut go = File::options().read(true).write(true).open(path).unwrap();
        writeln!(go, "go").unwrap();
        go
    }
}

/// The next line of the player. Empty once every process of it is dead.
async fn line(mut pipe: BufReader<File>) -> (String, BufReader<File>) {
    tokio::task::spawn_blocking(move || {
        let mut line = String::new();
        pipe.read_line(&mut line).unwrap();
        (line, pipe)
    })
    .await
    .unwrap()
}

fn so_far(events: &mut PortEvents) -> Vec<PortEvent> {
    std::iter::from_fn(|| events.try_recv().ok()).collect()
}

const STARTED: [PortEvent; 2] = [PortEvent::LaunchOnly, PortEvent::Loaded];

#[tokio::test]
async fn a_player_is_waited_for_until_it_ends() {
    let setup = setup(Backend::Vlc, Duration::ZERO, WAITS);

    let mut events = setup.port.load(media()).await.unwrap();
    let pipe = setup.ready(1).await;
    assert_eq!(so_far(&mut events), STARTED);
    assert_eq!(
        setup.args().last().unwrap(),
        "https://example.invalid/master.m3u8"
    );

    let _go = setup.go();

    assert_eq!(events.recv().await, Some(PortEvent::Closed));
    assert_eq!(line(pipe).await.0, "still\n");
}

#[tokio::test]
async fn one_that_ends_at_once_with_an_error_did_not_start() {
    let setup = setup(Backend::Vlc, LONG, "exit 1");

    let error = setup.port.load(media()).await.unwrap_err();

    assert_eq!(error.0, "the player ended at once with code 1");
}

#[tokio::test]
async fn one_that_ends_at_once_without_one_has_run() {
    // It may have handed the file to another, so the session asks.
    let setup = setup(Backend::Vlc, LONG, "exit 0");

    let mut events = setup.port.load(media()).await.unwrap();

    for expected in [PortEvent::LaunchOnly, PortEvent::Loaded, PortEvent::Closed] {
        assert_eq!(events.recv().await, Some(expected));
    }
}

#[tokio::test]
async fn stop_and_the_next_file_end_the_player_and_quit_does_not() {
    let setup = setup(Backend::Vlc, Duration::ZERO, STAYS);
    let mut events = setup.port.load(media()).await.unwrap();
    let first = setup.ready(1).await;

    // The next file ends the one before.
    let loading = setup.port.load(media());
    let (mut next, (asked, _)) = (loading.await.unwrap(), line(first).await);
    assert_eq!(asked, "asked\n");
    let second = setup.ready(2).await;
    // Nothing more is told of the one that was ended.
    assert_eq!(so_far(&mut events), STARTED);

    setup.port.stop().await;

    let (asked, second) = line(second).await;
    assert_eq!(asked, "asked\n");
    assert_eq!(line(second).await.0, "");
    assert_eq!(so_far(&mut next), STARTED);
}

#[tokio::test]
async fn a_player_stays_when_moonreel_ends() {
    let setup = setup(Backend::Vlc, Duration::ZERO, WAITS);
    setup.port.load(media()).await.unwrap();
    let pipe = setup.ready(1).await;

    setup.port.quit().await;
    drop(setup.port);
    setup.processes.shutdown().await;

    let path = setup.folder.path().join("go");
    let mut go = File::options().read(true).write(true).open(path).unwrap();
    writeln!(go, "go").unwrap();
    assert_eq!(line(pipe).await.0, "still\n");
}

#[tokio::test]
async fn the_users_own_command_is_listed_and_run_only_when_it_is_set() {
    let setup = setup(Backend::Custom, Duration::ZERO, WAITS);
    assert!(setup.port.is_listed());

    setup.port.load(media()).await.unwrap();
    let pipe = setup.ready(1).await;
    assert_eq!(setup.args(), ["https://example.invalid/master.m3u8", "2.5"]);
    let _go = setup.go();
    assert_eq!(line(pipe).await.0, "still\n");

    setup.command.lock().unwrap().clear();
    assert!(!setup.port.is_listed());
    assert!(!setup.port.info().await.available);
    let error = setup.port.load(media()).await.unwrap_err();
    assert_eq!(error.0, "no command is set");
}
