// SPDX-License-Identifier: GPL-3.0-or-later

//! The players that Moonreel starts and cannot control: VLC, Syncplay and the user's own
//! command (docs/05-player.md, Launch-only back ends). Nothing is heard of them but that they
//! run, and that they have ended.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use moonreel_storage::settings::Backend;
use moonreel_tools::discovery::{Discovery, Tool, ToolState};
use moonreel_tools::process::{Detached, Processes, Program};
use tokio::sync::{Mutex, mpsc};
use tokio::time::timeout;
use tokio_util::task::AbortOnDropHandle;

use crate::args::{custom_command_line, syncplay_command_line, vlc_command_line};
use crate::port::{Media, PlayerPort, PortCommand, PortError, PortEvent, PortEvents};
use crate::types::{BackendInfo, Capabilities, Unavailable};

/// For how long a player that ends with an error counts as one that did not start.
pub const SETTLES: Duration = Duration::from_secs(2);

pub struct LaunchOnlyParts {
    pub discovery: Arc<Discovery>,
    pub processes: Processes,
    /// The whole environment of a player.
    pub env: Vec<(OsString, OsString)>,
    pub home: PathBuf,
    /// The user's own command, the program first. Asked before every episode.
    pub custom_command: Box<dyn Fn() -> Vec<String> + Send + Sync>,
    /// [`SETTLES`], but in a test.
    pub settles: Duration,
}

pub struct LaunchOnly {
    backend: Backend,
    parts: Arc<LaunchOnlyParts>,
    launched: Mutex<Option<Launched>>,
}

/// A player that was started and is only waited for. Dropping this leaves it running.
pub(crate) struct Launched {
    program: Detached,
    _tells: AbortOnDropHandle<()>,
}

impl Launched {
    /// What a session hears of `program`: that it cannot be controlled, that it runs, and that
    /// it has ended.
    pub(crate) fn follow(program: Detached) -> (Self, PortEvents) {
        let (events, heard) = mpsc::unbounded_channel();
        for event in [PortEvent::LaunchOnly, PortEvent::Loaded] {
            // The receiver is in hand.
            drop(events.send(event));
        }
        let ended = program.ended().clone();
        let tells = tokio::spawn(async move {
            ended.cancelled().await;
            // Nobody listens once the session is over.
            drop(events.send(PortEvent::Closed));
        });
        let launched = Self {
            program,
            _tells: AbortOnDropHandle::new(tells),
        };
        (launched, heard)
    }

    /// Ends the player. Its end is not told.
    pub(crate) fn close(self) {
        self.program.close();
    }
}

/// Where `tool` is, looking once more where it was not: it may have been installed since.
pub(crate) async fn look(discovery: &Discovery, tool: Tool) -> ToolState {
    let state = discovery.find(tool).await;
    if state.path().is_some() {
        return state;
    }
    discovery.forget(tool).await;
    discovery.find(tool).await
}

impl LaunchOnly {
    /// `backend` is one of `vlc`, `syncplay` and `custom`.
    pub fn new(backend: Backend, parts: Arc<LaunchOnlyParts>) -> Self {
        Self {
            backend,
            parts,
            launched: Mutex::new(None),
        }
    }

    /// The program that is looked for. None for the user's own command.
    fn tool(&self) -> Option<Tool> {
        match self.backend {
            Backend::Vlc => Some(Tool::Vlc),
            Backend::Syncplay => Some(Tool::Syncplay),
            Backend::Custom | Backend::Mpv | Backend::Iina | Backend::Embedded => None,
        }
    }

    async fn program(&self, media: &Media) -> Result<Program, PortError> {
        let (program, args) = match self.tool() {
            Some(tool) => {
                let state = look(&self.parts.discovery, tool).await;
                let Some(path) = state.path() else {
                    return Err(PortError("the player is not installed".into()));
                };
                let args = if tool == Tool::Vlc {
                    vlc_command_line(media)
                } else {
                    syncplay_command_line(media)
                };
                (path.clone(), args)
            }
            None => custom_command_line(&(self.parts.custom_command)(), media)
                .ok_or_else(|| PortError("no command is set".into()))?,
        };
        Ok(Program {
            program,
            args,
            env: self.parts.env.clone(),
            folder: self.parts.home.clone(),
        })
    }
}

/// Ends the player in `slot`, if one is there.
pub(crate) async fn close(slot: &Mutex<Option<Launched>>) {
    if let Some(launched) = slot.lock().await.take() {
        launched.close();
    }
}

/// Starts `program`, which is only waited for, and keeps it in `slot` in the place of the one
/// before. An error when it does not start, or ends with one at once.
pub(crate) async fn launch(
    processes: &Processes,
    program: Program,
    settles: Duration,
    slot: &Mutex<Option<Launched>>,
) -> Result<PortEvents, PortError> {
    close(slot).await;
    let detached = processes.detach(program).await;
    let detached = detached.map_err(|error| PortError(error.to_string()))?;
    let (launched, events) = Launched::follow(detached.clone());
    // In its place before the wait: when nobody waits for this any more, `stop` ends it.
    *slot.lock().await = Some(launched);
    let ended = timeout(settles, detached.ended().cancelled()).await;
    // A player that ends without an error may have handed the file to one that runs.
    if ended.is_ok() && detached.code() != Some(0) {
        close(slot).await;
        return Err(PortError(match detached.code() {
            Some(code) => format!("the player ended at once with code {code}"),
            None => "the player ended at once".into(),
        }));
    }
    Ok(events)
}

#[async_trait]
impl PlayerPort for LaunchOnly {
    fn backend(&self) -> Backend {
        self.backend
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }

    fn is_listed(&self) -> bool {
        self.tool().is_some() || !(self.parts.custom_command)().is_empty()
    }

    async fn info(&self) -> BackendInfo {
        let (path, version) = match self.tool() {
            Some(tool) => match look(&self.parts.discovery, tool).await {
                ToolState::Found(found) => (Some(found.path), found.version),
                ToolState::TooOld { .. } | ToolState::Missing => (None, None),
            },
            None => {
                let command = (self.parts.custom_command)();
                (command.first().map(PathBuf::from), None)
            }
        };
        BackendInfo {
            backend: self.backend,
            available: path.is_some(),
            reason: path.is_none().then_some(Unavailable::NotInstalled),
            path: path.map(|path| path.to_string_lossy().into_owned()),
            version: version.map(|version| version.to_string()),
            // The player fills these in.
            control: false,
            used: false,
        }
    }

    async fn load(&self, media: Media) -> Result<PortEvents, PortError> {
        let program = self.program(&media).await?;
        let parts = &self.parts;
        let started = launch(&parts.processes, program, parts.settles, &self.launched).await;
        if started.is_err()
            && let Some(tool) = self.tool()
        {
            // Another copy may do better the next time.
            parts.discovery.forget(tool).await;
        }
        started
    }

    async fn command(&self, _command: PortCommand) -> Result<(), PortError> {
        Err(PortError("the player cannot be controlled".into()))
    }

    async fn stop(&self) {
        close(&self.launched).await;
    }

    /// It stays: the user goes on watching.
    async fn quit(&self) {}
}
