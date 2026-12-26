// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs a program to its end: no standard input, an explicit environment, its own process
//! group (a job object on Windows), a time limit and an output limit
//! (docs/03-architecture.md, Process and threading model).

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

#[cfg(unix)]
use process_wrap::tokio::ProcessGroup;
use process_wrap::tokio::{ChildWrapper, CommandWrap, KillOnDrop};
#[cfg(windows)]
use process_wrap::tokio::{CreationFlags, JobObject};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio_util::sync::CancellationToken;

/// One argument. What the user typed and what a show is called stay out of the log below
/// the debug level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arg {
    Plain(OsString),
    Query(String),
    Title(String),
}

impl Arg {
    pub fn plain(value: impl Into<OsString>) -> Self {
        Self::Plain(value.into())
    }

    fn into_value(self) -> OsString {
        match self {
            Self::Plain(value) => value,
            Self::Query(value) | Self::Title(value) => value.into(),
        }
    }

    fn for_log(&self, show_all: bool) -> String {
        match self {
            Self::Query(_) if !show_all => "<query>".into(),
            Self::Title(_) if !show_all => "<title>".into(),
            Self::Query(value) | Self::Title(value) => value.clone(),
            Self::Plain(value) => value.to_string_lossy().into_owned(),
        }
    }
}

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// None when a signal ended the program.
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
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

/// Runs `process` until it ends, `cancel` fires or a limit is reached. In the last two cases
/// everything it started is dead when this returns.
///
/// Dropping the future cancels as well: the program is owned by a task of its own, because
/// dropping the child would reach only the leader of the group on Unix.
pub async fn run(process: Process, cancel: &CancellationToken) -> Result<Output, ProcessError> {
    let cancel = cancel.child_token();
    let _cancel_when_dropped = cancel.clone().drop_guard();
    match tokio::spawn(own(process, cancel)).await {
        Ok(result) => result,
        Err(error) => Err(ProcessError::Io(io::Error::other(error))),
    }
}

async fn own(process: Process, cancel: CancellationToken) -> Result<Output, ProcessError> {
    if cancel.is_cancelled() {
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
    log_start(&program, &args);

    let mut command = CommandWrap::with_new(&program, |command| {
        command
            .args(args.into_iter().map(Arg::into_value))
            .env_clear()
            .envs(env)
            .current_dir(&folder)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
    });
    command.wrap(KillOnDrop);
    #[cfg(unix)]
    command.wrap(ProcessGroup::leader());
    #[cfg(windows)]
    {
        /// From the Windows API: no console window.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.wrap(CreationFlags(CREATE_NO_WINDOW));
        command.wrap(JobObject);
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => return Err(not_started(program, folder, error).await),
    };

    let stopped = tokio::select! {
        result = follow(child.as_mut(), output_limit) => match result {
            Ok(output) => return Ok(output),
            Err(error) => error,
        },
        () = tokio::time::sleep(timeout) => ProcessError::Timeout(timeout),
        () = cancel.cancelled() => ProcessError::Cancelled,
    };
    if let Err(error) = Box::into_pin(child.kill()).await {
        // Usually it ended by itself in the meantime.
        tracing::debug!(%error, "stopping a program failed");
    }
    Err(stopped)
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
