// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs other programs: nothing to read on standard input, an explicit environment, and a process group of
//! their own (a job object on Windows). Nothing of them outlives Moonreel, except the players
//! that are started for the user to go on with (docs/03-architecture.md, Process and threading
//! model).

use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use moonreel_common::redact::{mark_query, mark_title};
#[cfg(unix)]
use process_wrap::tokio::ProcessGroup;
use process_wrap::tokio::{ChildWrapper, CommandWrap, KillOnDrop};
#[cfg(windows)]
use process_wrap::tokio::{CreationFlags, JobObject};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::{ChildStderr, ChildStdout};
use tokio::sync::oneshot;
use tokio_util::sync::{CancellationToken, DropGuard};
use tokio_util::task::TaskTracker;

/// What a program from [`Processes::detach`] gets to end by itself once it is asked to.
#[cfg(unix)]
const CLOSE_GRACE: Duration = Duration::from_secs(2);

/// How a program from [`Processes::follow`] is asked to end, and for how long each time. An
/// interrupt first: a Python program then finishes the write it is in, where the next signal
/// would cut it off. ffmpeg takes both as the same request, and one that hangs in a read hears
/// the second.
#[cfg(unix)]
const ASKED: [(i32, Duration); 2] = [
    (SIGINT, Duration::from_secs(1)),
    (SIGTERM, Duration::from_secs(4)),
];

/// The same numbers on every Unix that Moonreel runs on.
#[cfg(unix)]
const SIGINT: i32 = 2;
#[cfg(unix)]
const SIGKILL: i32 = 9;
#[cfg(unix)]
const SIGTERM: i32 = 15;

/// How often a group that still has members is sent the kill, and the wait in between.
#[cfg(unix)]
const TRIES: u32 = 100;
#[cfg(unix)]
const BETWEEN_TRIES: Duration = Duration::from_millis(10);

/// A longer line of a followed program is cut off here.
const LONGEST_LINE: usize = 4096;

/// One argument. What the user typed and what a show is called stay out of the log below
/// the debug level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arg {
    Plain(OsString),
    Query(String),
    Title(String),
    /// From a setting. It may hold a password, such as that of a proxy.
    User(String),
    /// The address of a stream or a header that it is fetched with. In no log at all.
    Stream(String),
}

impl Arg {
    pub fn plain(value: impl Into<OsString>) -> Self {
        Self::Plain(value.into())
    }

    fn into_value(self) -> OsString {
        match self {
            Self::Plain(value) => value,
            Self::Query(value) | Self::Title(value) | Self::User(value) | Self::Stream(value) => {
                value.into()
            }
        }
    }

    fn for_log(&self, show_all: bool) -> String {
        match self {
            Self::Query(_) if !show_all => "<query>".into(),
            Self::Title(_) if !show_all => "<title>".into(),
            Self::User(_) => "<setting>".into(),
            Self::Stream(_) => "<stream>".into(),
            Self::Query(value) => mark_query(value),
            Self::Title(value) => mark_title(value),
            Self::Plain(value) => value.to_string_lossy().into_owned(),
        }
    }
}

/// Runs to its end, within limits.
#[derive(Debug, Clone)]
pub struct Process {
    pub program: PathBuf,
    pub args: Vec<Arg>,
    /// The whole environment. Nothing is inherited.
    pub env: Vec<(OsString, OsString)>,
    pub folder: PathBuf,
    pub timeout: Duration,
    /// For standard output and standard error together, in bytes.
    pub output_limit: usize,
}

/// Runs for as long as it wants to. What it prints is dropped.
#[derive(Debug, Clone)]
pub struct Program {
    pub program: PathBuf,
    pub args: Vec<Arg>,
    /// The whole environment. Nothing is inherited.
    pub env: Vec<(OsString, OsString)>,
    pub folder: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// None when a signal ended the program.
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// How a program from [`Processes::follow`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ended {
    /// None when a signal ended the program.
    pub code: Option<i32>,
    /// It was asked to end. It may have been through all the same, which the code tells.
    pub stopped: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ProcessError {
    #[error("could not start {}: {source}", .program.display())]
    Start { program: PathBuf, source: io::Error },
    #[error("could not use the folder {}: {source}", .folder.display())]
    Folder { folder: PathBuf, source: io::Error },
    #[error("still running after {} s", .0.as_secs())]
    Timeout(Duration),
    #[error("cancelled")]
    Cancelled,
    #[error("more than {0} bytes of output")]
    OutputTooLarge(usize),
    #[error("could not follow the program: {0}")]
    Io(#[source] io::Error),
}

/// Every program that Moonreel runs. A clone is the same list, so the part of the app that
/// ends it can stop what all the others have started.
#[derive(Debug, Clone, Default)]
pub struct Processes {
    owners: TaskTracker,
    stop: CancellationToken,
}

impl Processes {
    /// Runs `process` until it ends, `cancel` fires or a limit is reached. In the last two
    /// cases everything it started is dead when this returns.
    ///
    /// Dropping the future cancels as well: the program is owned by a task of its own, because
    /// dropping the child would reach only the leader of the group on Unix.
    pub async fn run(
        &self,
        process: Process,
        cancel: &CancellationToken,
    ) -> Result<Output, ProcessError> {
        let cancel = cancel.child_token();
        let _cancel_when_dropped = cancel.clone().drop_guard();
        let owner = own(process, cancel, self.stop.clone());
        match self.owners.spawn(owner).await {
            Ok(result) => result,
            Err(error) => Err(ProcessError::Io(io::Error::other(error))),
        }
    }

    /// Runs `program` for as long as it wants to and gives every line of its output to `on_line`,
    /// without its line break. When `stop` fires it is asked to end, and killed when it does not.
    /// Nothing it started is left when this returns, which a program that ends by itself with
    /// code 0 is trusted with.
    ///
    /// `input` becomes its standard input. A lock on that file lasts for as long as any process
    /// has it, so whoever takes the lock next knows that the program is gone.
    ///
    /// Dropping the future kills the program, as in [`Processes::run`].
    pub async fn follow(
        &self,
        program: Program,
        input: Option<File>,
        on_line: impl FnMut(&str) + Send + 'static,
        stop: &CancellationToken,
    ) -> Result<Ended, ProcessError> {
        let dropped = CancellationToken::new();
        let _kill_when_dropped = dropped.clone().drop_guard();
        let ends = Ends {
            ask: stop.clone(),
            kill: [dropped, self.stop.clone()],
        };
        let owner = own_followed(program, input, on_line, ends);
        match self.owners.spawn(owner).await {
            Ok(result) => result,
            Err(error) => Err(ProcessError::Io(io::Error::other(error))),
        }
    }

    /// Starts a program that has no end of its own.
    pub async fn start(&self, program: Program) -> Result<Running, ProcessError> {
        let (told, started) = oneshot::channel();
        let ended = CancellationToken::new();
        let kill = CancellationToken::new();
        let owner = own_running(program, told, kill.clone(), self.stop.clone());
        let end = ended.clone().drop_guard();
        // Before the first await: dropping this future kills the program too.
        let running = Running {
            ended,
            _kill: kill.drop_guard(),
        };
        self.owners.spawn(async move {
            let _end = end;
            owner.await;
        });
        let gone = |_| Err(ProcessError::Io(io::Error::other("its owner is gone")));
        started.await.unwrap_or_else(gone).map(|()| running)
    }

    /// Starts a program for the user to go on with, such as a player that Moonreel cannot
    /// control. It is not ended with Moonreel, only by [`Detached::close`]. Its arguments are
    /// not logged: they hold the address of a stream.
    pub async fn detach(&self, program: Program) -> Result<Detached, ProcessError> {
        if self.stop.is_cancelled() {
            return Err(ProcessError::Cancelled);
        }
        let child = spawn(program, Stdio::null(), Stdio::null, Tie::Detached).await?;
        let close = CancellationToken::new();
        let ended = CancellationToken::new();
        let code = Arc::new(OnceLock::new());
        // Not one of `owners`: a shutdown neither ends it nor waits for it.
        tokio::spawn(watch(child, close.clone(), ended.clone(), code.clone()));
        Ok(Detached { close, ended, code })
    }

    /// Kills whatever still runs, with everything it started, and waits until it is dead.
    /// Nothing can be started afterwards. What was detached stays.
    pub async fn shutdown(&self) {
        self.stop.cancel();
        self.owners.close();
        self.owners.wait().await;
    }
}

/// A program from [`Processes::start`]. Dropping this kills it, with everything it started.
#[derive(Debug)]
pub struct Running {
    ended: CancellationToken,
    _kill: DropGuard,
}

impl Running {
    /// Fires when the program has ended, for whatever reason.
    pub fn ended(&self) -> &CancellationToken {
        &self.ended
    }
}

/// A program from [`Processes::detach`]. Dropping this leaves it running.
#[derive(Debug, Clone)]
pub struct Detached {
    close: CancellationToken,
    ended: CancellationToken,
    code: Arc<OnceLock<Option<i32>>>,
}

impl Detached {
    /// Fires when the program has ended, for whatever reason.
    pub fn ended(&self) -> &CancellationToken {
        &self.ended
    }

    /// The exit code. None while the program runs, and when a signal ended it.
    pub fn code(&self) -> Option<i32> {
        self.code.get().copied().flatten()
    }

    /// Asks the program and what it started to end, and after a grace period kills what is
    /// still there. Returns at once: [`Detached::ended`] tells when it is done, on Unix only
    /// after the grace period.
    pub fn close(&self) {
        self.close.cancel();
    }
}

/// Reaps a detached program when it ends, so that no zombie is left, and ends it on request.
/// It is signalled only while it is not reaped, or its group still has members, so that no other
/// process can have taken its number.
async fn watch(
    mut child: Box<dyn ChildWrapper>,
    close: CancellationToken,
    ended: CancellationToken,
    code: Arc<OnceLock<Option<i32>>>,
) {
    let _end = ended.drop_guard();
    let status = tokio::select! {
        status = child.wait() => status,
        () = close.cancelled() => ask_to_end(child.as_mut()).await,
    };
    match status {
        Ok(status) => drop(code.set(status.code())),
        Err(error) => tracing::debug!(%error, "following a program failed"),
    }
}

/// Politely first, so that a player can save what it keeps.
async fn ask_to_end(child: &mut dyn ChildWrapper) -> io::Result<ExitStatus> {
    #[cfg(unix)]
    {
        // To the whole group: a launcher does not always pass a signal on.
        if child.signal(SIGTERM).is_ok() {
            // Not waited for here. A launcher may end and leave its player behind, and the
            // group can be killed only while its leader is not reaped.
            tokio::time::sleep(CLOSE_GRACE).await;
        }
    }
    kill_group(child).await
}

async fn own(
    process: Process,
    cancel: CancellationToken,
    stop: CancellationToken,
) -> Result<Output, ProcessError> {
    if cancel.is_cancelled() || stop.is_cancelled() {
        return Err(ProcessError::Cancelled);
    }
    let Process {
        program,
        args,
        env,
        folder,
        timeout,
        output_limit,
    } = process;
    let program = Program {
        program,
        args,
        env,
        folder,
    };
    let mut child = spawn(program, Stdio::null(), Stdio::piped, Tie::Owned).await?;

    let stopped = tokio::select! {
        result = follow(child.as_mut(), output_limit) => match result {
            Ok(output) => return Ok(output),
            Err(error) => error,
        },
        () = tokio::time::sleep(timeout) => ProcessError::Timeout(timeout),
        () = cancel.cancelled() => ProcessError::Cancelled,
        () = stop.cancelled() => ProcessError::Cancelled,
    };
    kill(child).await;
    Err(stopped)
}

/// What ends a followed program from outside.
struct Ends {
    ask: CancellationToken,
    kill: [CancellationToken; 2],
}

impl Ends {
    fn is_over(&self) -> bool {
        self.ask.is_cancelled() || self.kill.iter().any(CancellationToken::is_cancelled)
    }

    async fn killed(&self) {
        tokio::select! {
            () = self.kill[0].cancelled() => {}
            () = self.kill[1].cancelled() => {}
        }
    }
}

async fn own_followed(
    program: Program,
    input: Option<File>,
    on_line: impl FnMut(&str),
    ends: Ends,
) -> Result<Ended, ProcessError> {
    if ends.is_over() {
        return Err(ProcessError::Cancelled);
    }
    let input = input.map_or_else(Stdio::null, Stdio::from);
    let mut child = spawn(program, input, Stdio::piped, Tie::Owned).await?;
    let mut output = LinesOfBoth::of(child.as_mut(), on_line);

    let read = tokio::select! {
        read = output.drain() => Some(read),
        () = ends.ask.cancelled() => None,
        () = ends.killed() => None,
    };
    if let Some(Ok(())) = read {
        // It has closed its output, so it is over or about to be.
        let status = tokio::select! {
            status = child.wait() => Some(status.map_err(ProcessError::Io)?),
            () = ends.ask.cancelled() => None,
            () = ends.killed() => None,
        };
        if let Some(status) = status {
            if !status.success() {
                // A program that broke down leaves its helpers behind.
                kill(child).await;
            }
            return Ok(Ended {
                code: status.code(),
                stopped: false,
            });
        }
    }
    if let Some(Err(error)) = read {
        kill(child).await;
        return Err(error);
    }
    #[cfg(unix)]
    for (signal, patience) in ASKED {
        if child.signal(signal).is_err() {
            break;
        }
        // The end of its output is the end of the program, which is not reaped yet: only until
        // then is the number of its group surely its own.
        let gone = tokio::select! {
            read = output.drain() => read.is_ok(),
            () = tokio::time::sleep(patience) => false,
            () = ends.killed() => true,
        };
        if gone {
            break;
        }
    }
    let status = kill_group(child.as_mut()).await.map_err(ProcessError::Io)?;
    Ok(Ended {
        code: status.code(),
        stopped: true,
    })
}

/// Kills a program with all of its group, and reaps it.
async fn kill_group(child: &mut dyn ChildWrapper) -> io::Result<ExitStatus> {
    if let Err(error) = child.start_kill() {
        // Usually nothing of it is left.
        tracing::debug!(%error, "stopping a program failed");
    }
    // Reaped before the next sends: until then it is itself a member of the group.
    let status = child.wait().await;
    // A group that still has members keeps its number, so none of these can meet another one.
    // An empty group frees its number, and the send that finds it so is the last.
    #[cfg(unix)]
    until_none_is_left(move || child.signal(SIGKILL).is_ok()).await;
    status
}

/// Sends for as long as a member is there to take it, up to [`TRIES`] times. macOS signals the
/// members that a group had when it looked, and passes over a child that is still being made.
#[cfg(unix)]
async fn until_none_is_left(mut send: impl FnMut() -> bool) {
    for _ in 0..TRIES {
        if !send() {
            return;
        }
        tokio::time::sleep(BETWEEN_TRIES).await;
    }
    tracing::debug!("a group still has members");
}

/// Cuts a program's output into lines, those of its two streams apart.
struct LinesOfBoth<F> {
    stdout: Option<ChildStdout>,
    stderr: Option<ChildStderr>,
    pieces: [Vec<u8>; 2],
    lines: [Lines; 2],
    on_line: F,
}

impl<F: FnMut(&str)> LinesOfBoth<F> {
    fn of(child: &mut dyn ChildWrapper, on_line: F) -> Self {
        Self {
            stdout: child.stdout().take(),
            stderr: child.stderr().take(),
            pieces: Default::default(),
            lines: Default::default(),
            on_line,
        }
    }

    /// Can be dropped and called again: nothing that was read is lost.
    async fn drain(&mut self) -> Result<(), ProcessError> {
        let [out, err] = &mut self.pieces;
        while self.stdout.is_some() || self.stderr.is_some() {
            tokio::select! {
                read = read_some(&mut self.stdout, out), if self.stdout.is_some() => {
                    read?;
                    self.lines[0].take(out, self.stdout.is_none(), &mut self.on_line);
                }
                read = read_some(&mut self.stderr, err), if self.stderr.is_some() => {
                    read?;
                    self.lines[1].take(err, self.stderr.is_none(), &mut self.on_line);
                }
            }
        }
        Ok(())
    }
}

/// The line that is being read. What a program prints is not trusted: a line may have no end,
/// and any bytes in it.
#[derive(Default)]
struct Lines(Vec<u8>);

impl Lines {
    /// Empties `piece`. A carriage return ends a line too, as programs draw progress with it.
    fn take(&mut self, piece: &mut Vec<u8>, is_last: bool, on_line: &mut impl FnMut(&str)) {
        for byte in piece.drain(..) {
            if matches!(byte, b'\n' | b'\r') {
                self.give(on_line);
            } else if self.0.len() < LONGEST_LINE {
                self.0.push(byte);
            }
        }
        if is_last {
            self.give(on_line);
        }
    }

    fn give(&mut self, on_line: &mut impl FnMut(&str)) {
        if !self.0.is_empty() {
            on_line(&String::from_utf8_lossy(&self.0));
            self.0.clear();
        }
    }
}

async fn own_running(
    program: Program,
    told: oneshot::Sender<Result<(), ProcessError>>,
    cancel: CancellationToken,
    stop: CancellationToken,
) {
    let started = if stop.is_cancelled() {
        Err(ProcessError::Cancelled)
    } else {
        spawn(program, Stdio::null(), Stdio::null, Tie::Owned).await
    };
    let mut child = match started {
        Ok(child) => child,
        Err(error) => return drop(told.send(Err(error))),
    };
    // Refused when nobody waits any more. Then `cancel` has fired.
    drop(told.send(Ok(())));
    tokio::select! {
        result = child.wait() => {
            tracing::debug!(?result, "a program has ended");
            return;
        }
        () = cancel.cancelled() => {}
        () = stop.cancelled() => {}
    }
    kill(child).await;
}

/// Whether a program ends with Moonreel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tie {
    Owned,
    Detached,
}

async fn spawn(
    program: Program,
    input: Stdio,
    output: fn() -> Stdio,
    tie: Tie,
) -> Result<Box<dyn ChildWrapper>, ProcessError> {
    let Program {
        program,
        args,
        env,
        folder,
    } = program;
    match tie {
        Tie::Owned => log_start(&program, &args),
        Tie::Detached => tracing::info!(program = %program.display(), "starting a program"),
    }

    let mut command = CommandWrap::with_new(&program, |command| {
        command
            .args(args.into_iter().map(Arg::into_value))
            .env_clear()
            .envs(env)
            .current_dir(&folder)
            .stdin(input)
            .stdout(output())
            .stderr(output());
    });
    if tie == Tie::Owned {
        command.wrap(KillOnDrop);
    }
    #[cfg(unix)]
    command.wrap(ProcessGroup::leader());
    #[cfg(windows)]
    {
        /// From the Windows API: no console window.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.wrap(CreationFlags(CREATE_NO_WINDOW));
        command.wrap(JobObject);
    }
    match command.spawn() {
        Ok(child) => Ok(child),
        Err(error) => Err(not_started(program, folder, error).await),
    }
}

async fn kill(mut child: Box<dyn ChildWrapper>) {
    if let Err(error) = kill_group(child.as_mut()).await {
        tracing::debug!(%error, "following a program failed");
    }
}

/// The system reports a missing working folder in the same way as a missing program.
async fn not_started(program: PathBuf, folder: PathBuf, error: io::Error) -> ProcessError {
    match tokio::fs::metadata(&folder).await {
        Ok(found) if found.is_dir() => ProcessError::Start {
            program,
            source: error,
        },
        Ok(_) => ProcessError::Folder {
            folder,
            source: io::ErrorKind::NotADirectory.into(),
        },
        Err(source) => ProcessError::Folder { folder, source },
    }
}

fn log_start(program: &Path, args: &[Arg]) {
    let show_all = tracing::enabled!(tracing::Level::DEBUG);
    let args: Vec<_> = args.iter().map(|arg| arg.for_log(show_all)).collect();
    let program = program.display();
    if show_all {
        tracing::debug!(%program, ?args, "starting a program");
    } else {
        tracing::info!(%program, ?args, "starting a program");
    }
}

/// Reads both streams to their end, then waits for the exit. The streams end when the last
/// process that holds them is gone, so nothing is left running unnoticed.
async fn follow(child: &mut dyn ChildWrapper, limit: usize) -> Result<Output, ProcessError> {
    let mut stdout_pipe = child.stdout().take();
    let mut stderr_pipe = child.stderr().take();
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());

    while stdout_pipe.is_some() || stderr_pipe.is_some() {
        tokio::select! {
            result = read_some(&mut stdout_pipe, &mut stdout), if stdout_pipe.is_some() => result?,
            result = read_some(&mut stderr_pipe, &mut stderr), if stderr_pipe.is_some() => result?,
        }
        if stdout.len() + stderr.len() > limit {
            return Err(ProcessError::OutputTooLarge(limit));
        }
    }
    let status: ExitStatus = child.wait().await.map_err(ProcessError::Io)?;
    Ok(Output {
        code: status.code(),
        stdout,
        stderr,
    })
}

/// Reads one piece, and drops the pipe at its end.
async fn read_some<R: AsyncRead + Unpin>(
    pipe: &mut Option<R>,
    into: &mut Vec<u8>,
) -> Result<(), ProcessError> {
    if let Some(reader) = pipe
        && reader.read_buf(into).await.map_err(ProcessError::Io)? == 0
    {
        *pipe = None;
    }
    Ok(())
}

#[cfg(all(test, unix))]
#[path = "process_test.rs"]
mod process_test;
