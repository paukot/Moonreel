// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::panic)]

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use moonreel_tools::process::{Arg, Ended, Output, Process, ProcessError, Processes, Program};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

const TIMEOUT: Duration = Duration::from_secs(20);

async fn run(process: Process, cancel: &CancellationToken) -> Result<Output, ProcessError> {
    Processes::default().run(process, cancel).await
}

fn shell(folder: &TempDir, script: &str) -> Process {
    Process {
        program: PathBuf::from("/bin/sh"),
        args: vec![Arg::plain("-c"), Arg::plain(script)],
        env: vec![("PATH".into(), std::env::var_os("PATH").unwrap())],
        folder: folder.path().to_owned(),
        timeout: TIMEOUT,
        output_limit: 1000,
    }
}

/// A script that never ends and starts a process that never ends. Both hold the named pipe
/// `alive`: its reader sees one line at the start, and the end of the pipe when the last of
/// them is dead.
fn endless(folder: &TempDir) -> Process {
    let made = std::process::Command::new("mkfifo")
        .arg(folder.path().join("alive"))
        .status()
        .unwrap();
    assert!(made.success());
    shell(folder, "exec 3>alive; sleep 1000 & echo started >&3; wait")
}

/// Waits for the start of an [`endless`] script.
async fn started(folder: &TempDir) -> BufReader<File> {
    let path = folder.path().join("alive");
    tokio::task::spawn_blocking(move || {
        let mut pipe = BufReader::new(File::open(path).unwrap());
        let mut line = String::new();
        pipe.read_line(&mut line).unwrap();
        assert_eq!(line, "started\n");
        pipe
    })
    .await
    .unwrap()
}

/// Returns when every process of the script is dead. A survivor fails the test.
async fn all_dead(mut pipe: BufReader<File>) {
    let (done, ended) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let mut rest = Vec::new();
        let _ = done.send(pipe.read_to_end(&mut rest).is_ok());
    });
    let ended = tokio::time::timeout(Duration::from_secs(10), ended).await;
    assert_eq!(ended, Ok(Ok(true)), "a process survived");
}

#[tokio::test]
async fn gives_both_streams_and_the_exit_code() {
    let folder = TempDir::new().unwrap();
    let process = shell(&folder, "echo out; echo err >&2; exit 3");

    let output = run(process, &CancellationToken::new()).await.unwrap();

    assert_eq!(output.code, Some(3));
    assert_eq!(output.stdout, b"out\n");
    assert_eq!(output.stderr, b"err\n");
}

#[tokio::test]
async fn the_environment_is_only_what_was_given_and_input_is_empty() {
    let folder = TempDir::new().unwrap();
    // `env` itself is found through the PATH that was given.
    let process = shell(&folder, "cat; env | grep -Ev '^(PWD|SHLVL|_|OLDPWD)='");

    let output = run(process, &CancellationToken::new()).await.unwrap();

    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(text.starts_with("PATH="));
}

#[tokio::test]
async fn too_much_output_stops_the_program() {
    let folder = TempDir::new().unwrap();
    let process = shell(&folder, "while :; do echo 0123456789; done");

    let result = run(process, &CancellationToken::new()).await;

    assert!(matches!(result, Err(ProcessError::OutputTooLarge(1000))));
}

#[tokio::test]
async fn a_timeout_kills_everything_the_program_started() {
    let folder = TempDir::new().unwrap();
    let process = endless(&folder);
    let running = tokio::spawn(async move { run(process, &CancellationToken::new()).await });
    let pipe = started(&folder).await;

    tokio::time::pause();
    tokio::time::advance(TIMEOUT).await;
    let result = running.await.unwrap();
    tokio::time::resume();

    assert!(matches!(result, Err(ProcessError::Timeout(TIMEOUT))));
    all_dead(pipe).await;
}

#[tokio::test]
async fn cancelling_kills_everything_the_program_started() {
    let folder = TempDir::new().unwrap();
    let process = endless(&folder);
    let cancel = CancellationToken::new();
    let token = cancel.clone();
    let running = tokio::spawn(async move { run(process, &token).await });
    let pipe = started(&folder).await;

    cancel.cancel();

    assert!(matches!(
        running.await.unwrap(),
        Err(ProcessError::Cancelled)
    ));
    all_dead(pipe).await;
}

#[tokio::test]
async fn a_dropped_run_kills_everything_the_program_started() {
    let folder = TempDir::new().unwrap();
    let process = endless(&folder);
    let running = tokio::spawn(async move { run(process, &CancellationToken::new()).await });
    let pipe = started(&folder).await;

    running.abort();

    all_dead(pipe).await;
}

#[tokio::test]
async fn a_missing_program_is_a_start_error() {
    let folder = TempDir::new().unwrap();
    let mut process = shell(&folder, "");
    process.program = folder.path().join("nothing");

    let result = run(process, &CancellationToken::new()).await;

    assert!(matches!(result, Err(ProcessError::Start { .. })));
}

#[tokio::test]
async fn a_missing_folder_is_not_taken_for_a_missing_program() {
    let folder = TempDir::new().unwrap();
    let mut process = shell(&folder, "true");
    process.folder = folder.path().join("gone");

    let result = run(process, &CancellationToken::new()).await;

    assert!(
        matches!(&result, Err(ProcessError::Folder { folder, .. }) if folder.ends_with("gone")),
        "{result:?}"
    );
}

fn endless_program(folder: &TempDir) -> Program {
    let Process {
        program,
        args,
        env,
        folder,
        ..
    } = endless(folder);
    Program {
        program,
        args,
        env,
        folder,
    }
}

#[tokio::test]
async fn a_started_program_dies_with_its_handle() {
    let folder = TempDir::new().unwrap();
    let running = Processes::default()
        .start(endless_program(&folder))
        .await
        .unwrap();
    let pipe = started(&folder).await;
    assert!(!running.ended().is_cancelled());

    let ended = running.ended().clone();
    drop(running);

    all_dead(pipe).await;
    ended.cancelled().await;
}

#[tokio::test]
async fn the_end_of_a_started_program_is_told() {
    let folder = TempDir::new().unwrap();
    let Program { env, .. } = endless_program(&folder);
    let program = Program {
        program: "/bin/sh".into(),
        args: vec![Arg::plain("-c"), Arg::plain("exit 3")],
        env,
        folder: folder.path().to_owned(),
    };

    let running = Processes::default().start(program.clone()).await.unwrap();
    running.ended().cancelled().await;

    let missing = Program {
        program: "/nowhere/player".into(),
        ..program
    };
    let error = Processes::default().start(missing).await.unwrap_err();
    assert!(matches!(error, ProcessError::Start { .. }), "{error}");
}

#[tokio::test]
async fn a_shutdown_leaves_nothing_running_and_starts_nothing_more() {
    let (first, second) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let processes = Processes::default();
    let clone = processes.clone();
    let process = endless(&first);
    let run = tokio::spawn(async move { clone.run(process, &CancellationToken::new()).await });
    let running = processes.start(endless_program(&second)).await.unwrap();
    let pipes = [started(&first).await, started(&second).await];

    processes.shutdown().await;

    assert!(running.ended().is_cancelled());
    for pipe in pipes {
        all_dead(pipe).await;
    }
    assert!(matches!(run.await.unwrap(), Err(ProcessError::Cancelled)));
    let late = processes
        .run(shell(&first, "true"), &CancellationToken::new())
        .await;
    assert!(matches!(late, Err(ProcessError::Cancelled)));
    let late = processes.start(endless_program(&TempDir::new().unwrap()));
    assert!(matches!(late.await, Err(ProcessError::Cancelled)));
}

/// A script that holds the named pipe `alive`, with its standard handle 3.
fn player(folder: &TempDir, script: &str) -> Program {
    let program = endless_program(folder);
    Program {
        args: vec![
            Arg::plain("-c"),
            Arg::plain(format!("exec 3>alive; {script}")),
        ],
        ..program
    }
}

/// The next line that a [`player`] wrote. Empty once every process of it is dead.
async fn line(mut pipe: BufReader<File>) -> (String, BufReader<File>) {
    tokio::task::spawn_blocking(move || {
        let mut line = String::new();
        pipe.read_line(&mut line).unwrap();
        (line, pipe)
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn a_detached_program_outlives_its_handle_and_a_shutdown() {
    let folder = TempDir::new().unwrap();
    let processes = Processes::default();
    let script = "echo started >&3; read go < go; echo still >&3";
    let program = player(&folder, script);
    let made = std::process::Command::new("mkfifo")
        .arg(folder.path().join("go"))
        .status();
    assert!(made.unwrap().success());
    let detached = processes.detach(program).await.unwrap();
    let pipe = started(&folder).await;

    drop(detached);
    processes.shutdown().await;

    // Open for reading as well, so that this does not wait for a program that is gone.
    let path = folder.path().join("go");
    let mut go = File::options().read(true).write(true).open(path).unwrap();
    writeln!(go, "go").unwrap();
    assert_eq!(line(pipe).await.0, "still\n");
}

#[tokio::test]
async fn closing_a_detached_program_asks_it_to_end_with_all_it_started() {
    let folder = TempDir::new().unwrap();
    let script = "trap 'echo asked >&3; exit 7' TERM; sleep 1000 & echo started >&3; wait";
    let program = player(&folder, script);
    let detached = Processes::default().detach(program).await.unwrap();
    let pipe = started(&folder).await;

    detached.close();
    detached.ended().cancelled().await;

    assert_eq!(detached.code(), Some(7));
    let (asked, pipe) = line(pipe).await;
    assert_eq!(asked, "asked\n");
    all_dead(pipe).await;
}

#[tokio::test]
async fn a_detached_program_that_will_not_end_is_killed() {
    let folder = TempDir::new().unwrap();
    let script = "trap '' TERM; sleep 1000 & echo started >&3; wait";
    let program = player(&folder, script);
    let detached = Processes::default().detach(program).await.unwrap();
    let pipe = started(&folder).await;

    detached.close();
    detached.ended().cancelled().await;

    assert_eq!(detached.code(), None);
    all_dead(pipe).await;
}

#[tokio::test]
async fn closing_a_launcher_also_ends_what_it_leaves_behind() {
    let folder = TempDir::new().unwrap();
    // The child inherits the ignored signal; the launcher itself ends on it.
    let script = "trap '' TERM; sleep 1000 & trap - TERM; echo started >&3; wait";
    let program = player(&folder, script);
    let detached = Processes::default().detach(program).await.unwrap();
    let pipe = started(&folder).await;

    detached.close();
    detached.ended().cancelled().await;

    all_dead(pipe).await;
}

#[tokio::test]
async fn the_end_of_a_detached_program_is_told() {
    let folder = TempDir::new().unwrap();
    let processes = Processes::default();
    let program = Program {
        args: vec![Arg::plain("-c"), Arg::plain("exit 3")],
        ..endless_program(&folder)
    };

    let detached = processes.detach(program.clone()).await.unwrap();
    detached.ended().cancelled().await;
    assert_eq!(detached.code(), Some(3));
    // Too late to matter.
    detached.close();

    processes.shutdown().await;
    let late = processes.detach(program).await;
    assert!(matches!(late, Err(ProcessError::Cancelled)), "{late:?}");
}

// Followed programs.

type Seen = Arc<Mutex<Vec<String>>>;

fn program_of(process: Process) -> Program {
    Program {
        program: process.program,
        args: process.args,
        env: process.env,
        folder: process.folder,
    }
}

async fn follow(
    processes: &Processes,
    process: Process,
    stop: &CancellationToken,
) -> (Result<Ended, ProcessError>, Vec<String>) {
    let seen = Seen::default();
    let into = seen.clone();
    let on_line = move |line: &str| into.lock().unwrap().push(line.to_owned());
    let ended = processes
        .follow(program_of(process), None, on_line, stop)
        .await;
    let seen = seen.lock().unwrap().clone();
    (ended, seen)
}

#[tokio::test]
async fn a_followed_program_gives_its_lines_and_its_code() {
    let folder = TempDir::new().unwrap();
    let script = r"printf 'one\rtwo\n\n\377three\n'; echo four >&2; printf last; exit 3";

    let (ended, mut seen) = follow(
        &Processes::default(),
        shell(&folder, script),
        &CancellationToken::new(),
    )
    .await;

    let code = Some(3);
    assert_eq!(
        ended.unwrap(),
        Ended {
            code,
            stopped: false
        }
    );
    // The two streams have no order between them.
    seen.sort();
    assert_eq!(seen, ["four", "last", "one", "two", "\u{fffd}three"]);
}

#[tokio::test]
async fn a_line_without_an_end_is_cut_off() {
    let folder = TempDir::new().unwrap();
    let script = "head -c 3000000 /dev/zero | tr '\\0' x; echo; echo after";

    let (_, seen) = follow(
        &Processes::default(),
        shell(&folder, script),
        &CancellationToken::new(),
    )
    .await;

    assert_eq!(seen.len(), 2);
    assert_eq!((seen[0].len(), seen[1].as_str()), (4096, "after"));
}

/// Stops the program once it has printed a line, and tells what it was then.
async fn stopped(folder: &TempDir, script: &str) -> Ended {
    let stop = CancellationToken::new();
    let on_line = {
        let stop = stop.clone();
        move |_: &str| stop.cancel()
    };
    let program = program_of(shell(folder, script));
    let ended = Processes::default()
        .follow(program, None, on_line, &stop)
        .await;
    ended.unwrap()
}

#[tokio::test]
async fn a_followed_program_is_asked_to_end_first() {
    let folder = TempDir::new().unwrap();

    let ended = stopped(&folder, "trap 'exit 7' INT; echo up; sleep 1000 & wait").await;

    let code = Some(7);
    assert_eq!(
        ended,
        Ended {
            code,
            stopped: true
        }
    );
}

#[tokio::test]
async fn a_program_that_does_not_hear_an_interrupt_is_asked_once_more() {
    let folder = TempDir::new().unwrap();
    let script = "trap '' INT; trap 'exit 8' TERM; echo up; sleep 1000 & wait";
    assert_eq!(stopped(&folder, script).await.code, Some(8));
}

#[tokio::test(start_paused = true)]
async fn a_program_that_will_not_end_is_killed_with_its_helpers() {
    let folder = TempDir::new().unwrap();
    drop(endless(&folder));
    let script = "trap '' INT TERM; exec 3>alive; sh -c 'while :; do sleep 1000; done' &
                  echo started >&3; echo up; wait; wait";
    let (alive, ended) = tokio::join!(started(&folder), stopped(&folder, script));

    assert_eq!((ended.code, ended.stopped), (None, true));
    // The check below waits for something real.
    tokio::time::resume();
    all_dead(alive).await;
}

#[tokio::test]
async fn helpers_die_with_a_followed_program_that_was_there_first() {
    let folder = TempDir::new().unwrap();
    drop(endless(&folder));
    // The helper has no part of the output, so nothing shows that it is there.
    let script = "exec 3>alive; (trap '' INT TERM; while :; do sleep 1000; done) >/dev/null 2>&1 &
                  echo started >&3; exit 4";
    let stop = CancellationToken::new();
    let processes = Processes::default();
    let (alive, (ended, _)) = tokio::join!(
        started(&folder),
        follow(&processes, shell(&folder, script), &stop)
    );

    assert_eq!(ended.unwrap().code, Some(4));
    all_dead(alive).await;
}

#[tokio::test]
async fn a_shutdown_kills_a_followed_program_and_no_other_is_started() {
    let folder = TempDir::new().unwrap();
    let process = endless(&folder);
    let processes = Processes::default();
    let stop = CancellationToken::new();

    let (alive, (ended, _)) = tokio::join!(
        async {
            let alive = started(&folder).await;
            processes.shutdown().await;
            alive
        },
        follow(&processes, process.clone(), &stop)
    );

    assert!(ended.unwrap().stopped);
    all_dead(alive).await;
    let (again, _) = follow(&processes, process, &stop).await;
    assert!(matches!(again, Err(ProcessError::Cancelled)), "{again:?}");
}

#[tokio::test]
async fn a_lock_on_the_input_lasts_as_long_as_the_program() {
    let folder = TempDir::new().unwrap();
    let process = endless(&folder);
    let path = folder.path().join("lock");
    let lock = File::create(&path).unwrap();
    lock.try_lock().unwrap();
    let processes = Processes::default();
    let other = File::open(&path).unwrap();

    let stop = CancellationToken::new();
    let following = processes.follow(program_of(process), Some(lock), |_| {}, &stop);
    let (alive, ended) = tokio::join!(
        async {
            let alive = started(&folder).await;
            assert!(other.try_lock().is_err(), "the program is still there");
            stop.cancel();
            alive
        },
        following
    );

    assert!(ended.unwrap().stopped);
    all_dead(alive).await;
    other.try_lock().unwrap();
}
