// SPDX-License-Identifier: GPL-3.0-or-later

//! Starts the scripts of a pack, the same way in both engine modes: the limits, the check of
//! the pack, the environment and the meaning of a run that did not end by itself.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use moonreel_tools::process::{Arg, Output, Process, ProcessError};
use tokio_util::sync::CancellationToken;

use crate::env::{Capture, EngineEnv};
use crate::error::EngineError;
use crate::limits::Limits;
use crate::pack::{Pack, Trust};
use crate::runner::Runner;
use crate::types::{EngineMode, Operation};

/// For either engine mode, docs/04-engine-ani-cli.md, Timeouts and limits.
pub const OUTPUT_LIMIT: usize = 2 * 1024 * 1024;

/// The program that runs the scripts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shell {
    pub program: PathBuf,
    /// Before the script's path, for a shell that is a mode of another program.
    pub args: Vec<OsString>,
}

#[derive(Clone)]
pub struct Launcher {
    pub runner: Arc<dyn Runner>,
    pub limits: Arc<Limits>,
    pub shell: Shell,
    pub env: EngineEnv,
    pub trust: Trust,
    /// False for a search the user did not type, see [`Limits::enter_behind`].
    pub typed: bool,
}

/// One run: a script of the pack and what follows its path.
pub(crate) struct Launch<'a> {
    pub operation: Operation,
    pub mode: EngineMode,
    pub script: PathBuf,
    pub args: Vec<Arg>,
    pub capture: Option<Capture<'a>>,
}

impl Launcher {
    pub(crate) async fn run(
        &self,
        pack: &Pack,
        launch: Launch<'_>,
        cancel: &CancellationToken,
    ) -> Result<Output, EngineError> {
        let mut args: Vec<_> = self.shell.args.iter().map(Arg::plain).collect();
        args.push(Arg::plain(launch.script));
        args.extend(launch.args);
        let env = self
            .env
            .build(launch.capture)
            .map_err(|error| EngineError::internal(&error))?;
        let process = Process {
            program: self.shell.program.clone(),
            args,
            env,
            folder: self.env.scratch.clone(),
            timeout: launch.operation.timeout(launch.mode),
            output_limit: OUTPUT_LIMIT,
        };

        let permit = if self.typed {
            self.limits.enter(launch.operation, cancel).await
        } else {
            self.limits.enter_behind(launch.operation, cancel).await
        }
        .map_err(|_| EngineError::Cancelled)?;
        pack.verify(&self.trust).await?;
        // Each time, because the user may empty the cache while Moonreel runs.
        tokio::fs::create_dir_all(&self.env.scratch)
            .await
            .map_err(|error| EngineError::internal(&format!("scratch folder: {error}")))?;
        self.runner
            .run(process, &permit.cancel)
            .await
            .map_err(not_finished)
    }
}

fn not_finished(error: ProcessError) -> EngineError {
    let detail = error.to_string();
    match error {
        ProcessError::Cancelled => EngineError::Cancelled,
        ProcessError::Timeout(after) => EngineError::Timeout { after },
        ProcessError::OutputTooLarge(_) => EngineError::ParseFailed { detail },
        ProcessError::Start { source, .. } if source.kind() == io::ErrorKind::NotFound => {
            EngineError::RuntimeMissing { detail }
        }
        ProcessError::Start { .. } | ProcessError::Folder { .. } | ProcessError::Io(_) => {
            EngineError::Internal { detail }
        }
    }
}
