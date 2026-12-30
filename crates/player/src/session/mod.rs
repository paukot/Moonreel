// SPDX-License-Identifier: GPL-3.0-or-later

//! The playback session: one task that owns everything about what plays
//! (docs/05-player.md, A playback session, step by step).
//!
//! The task only waits in [`Stage::next_input`]. Whatever takes long (the engine, a player that
//! starts) runs beside it, so a command is heard in every state. Dropping such a [`Work`] ends
//! it, and with it the engine's processes.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use moonreel_common::error::{CommandError, ErrorParam};
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref, WantedShow};
use moonreel_common::redact::mark_show;
use moonreel_common::time::unix_now;
use moonreel_common::toast::{Toast, ToastLevel};
use moonreel_storage::settings::{Backend, ResumePolicy, Settings};
use moonreel_storage::{Position, SegmentKind, ShowPlayback, StoredSegment, TrackChoice};
use moonreel_tools::distro;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::{Instant, sleep_until, timeout};
use tokio_util::sync::CancellationToken;
use tokio_util::task::AbortOnDropHandle;

use crate::error::PlayerError;
use crate::extras::ShowExtras;
use crate::media_controls::{MediaKey, MediaPort, now_playing};
use crate::port::{Media, PlayerPort, PortCommand, PortEvent, PortEvents};
use crate::progress::{LocalFile, SessionStore, Sitting};
use crate::rules;
use crate::segments::{self, SkipSegment};
use crate::types::{
    BackendInfo, Capabilities, ChapterInfo, Ending, EpisodeRange, MediaStats, NextOffer,
    PlaybackRequest, PlayerCommand, PlayerEvent, PlayerSnapshot, PlayerState, QueueEntry,
    QueueItem, SleepTimer, StartAt, TrackInfo, Unavailable, VideoRect, backend_name,
};

const SAVE_EVERY: Duration = Duration::from_secs(5);
/// How often a moving position is told to the page.
const TELL_EVERY: Duration = Duration::from_secs(1);
/// A player that hangs must not take the session with it.
const PORT_ANSWERS: Duration = Duration::from_secs(2);
const LOUDEST: u8 = 100;
/// So close to its target a jump has arrived where it was asked to go.
const NEAR: f64 = 2.0;
/// For how long the user is asked whether they watched an episode.
const ASKS_FOR: Duration = Duration::from_secs(30);
/// The page is told of the whole queue every second.
const MOST_QUEUED: usize = 100;
/// In minutes.
const LONGEST_SLEEP_TIMER: u16 = 600;

pub struct PlayerParts {
    /// The back ends of this build.
    pub ports: Vec<Arc<dyn PlayerPort>>,
    pub store: Arc<dyn SessionStore>,
    pub extras: Arc<dyn ShowExtras>,
    /// The system's media keys.
    pub media: Arc<dyn MediaPort>,
}

/// Plays one episode at a time. When it is dropped, the session ends as if it was stopped.
pub struct Player {
    messages: mpsc::UnboundedSender<Message>,
    /// Not a message, which would wait behind the others.
    closing: CancellationToken,
    snapshots: watch::Receiver<Option<PlayerSnapshot>>,
    ports: Vec<Arc<dyn PlayerPort>>,
    store: Arc<dyn SessionStore>,
    last_id: AtomicU64,
}

enum Message {
    Play(u64, PlaybackRequest),
    Command(PlayerCommand),
    Key(MediaKey),
    MarksCleared(Option<AnilistId>),
    PlaybackForgotten(AnilistId),
    Moved {
        from: WantedShow,
        to: AnilistId,
        title: Option<String>,
        done: oneshot::Sender<()>,
    },
}

impl Player {
    /// Needs a Tokio runtime around it.
    pub fn start(parts: PlayerParts) -> (Self, mpsc::UnboundedReceiver<PlayerEvent>) {
        let (messages, inbox) = mpsc::unbounded_channel();
        let (events, told) = mpsc::unbounded_channel();
        let (sender, snapshots) = watch::channel(None);
        let ports = parts.ports.clone();
        let store = parts.store.clone();
        // Weak: the player ends when its handle is dropped, whoever else could send.
        let keys = messages.downgrade();
        parts.media.listen(Arc::new(move |key| {
            if let Some(messages) = keys.upgrade() {
                // Refused when the session's task has ended, and then nothing plays.
                drop(messages.send(Message::Key(key)));
            }
        }));
        let closing = CancellationToken::new();
        let stage = Stage {
            parts,
            inbox,
            closing: closing.clone(),
            player_hangs: false,
            snapshots: sender,
            events,
            session: None,
        };
        tokio::spawn(stage.run());
        let player = Self {
            messages,
            closing,
            snapshots,
            ports,
            store,
            last_id: AtomicU64::new(0),
        };
        (player, told)
    }

    /// Ends the running session and starts another, whose ID this gives. How it goes, errors
    /// included, is told by the snapshots.
    pub fn play(&self, request: PlaybackRequest) -> u64 {
        let id = self.last_id.fetch_add(1, Ordering::Relaxed) + 1;
        self.send(Message::Play(id, request));
        id
    }

    /// A command that means nothing in the present state does nothing.
    pub fn command(&self, command: PlayerCommand) {
        self.send(Message::Command(command));
    }

    /// What was watched of `show`, or of every show, is forgotten: a mark that the session had
    /// stored is stored again.
    pub fn marks_cleared(&self, show: Option<AnilistId>) {
        self.send(Message::MarksCleared(show));
    }

    /// How `show` was played is forgotten. What the session does now goes on.
    pub fn playback_forgotten(&self, show: AnilistId) {
        self.send(Message::PlaybackForgotten(show));
    }

    /// The show `from` is `to` from here on. When this returns, a session that plays it saves
    /// nothing more under the old ID, so that what is stored can be moved.
    pub async fn moved(&self, from: WantedShow, to: AnilistId, title: Option<String>) {
        let (done, is_done) = oneshot::channel();
        self.send(Message::Moved {
            from,
            to,
            title,
            done,
        });
        // An error says that the task has ended, and then it saves nothing at all.
        drop(is_done.await);
    }

    /// The session as it is now: a countdown has the seconds that are left of it.
    pub fn snapshot(&self) -> Option<PlayerSnapshot> {
        let mut snapshot = self.snapshots.borrow().clone()?;
        if let (Some(offer), Some(due)) = (&mut snapshot.next_offer, snapshot.offer_due) {
            offer.seconds = seconds_left(due);
        }
        Some(snapshot)
    }

    /// The session now, and every change of it. None before the first one.
    pub fn snapshots(&self) -> watch::Receiver<Option<PlayerSnapshot>> {
        self.snapshots.clone()
    }

    /// The back ends of this build that can be picked.
    pub async fn backends(&self) -> Vec<BackendInfo> {
        let mut backends = Vec::new();
        for port in self.ports.iter().filter(|port| port.is_listed()) {
            let info = port.info().await;
            let control = port.capabilities().control;
            backends.push(BackendInfo { control, ..info });
        }
        let wanted = self.store.settings().default_backend;
        let used = rules::backends_to_try(wanted).find_map(|backend| {
            let is_it = |info: &BackendInfo| info.backend == backend && info.available;
            backends.iter().position(is_it)
        });
        if let Some(used) = used {
            backends[used].used = true;
        }
        backends
    }

    /// Ends the session as `Stop` does, then every player that Moonreel controls. Returns when
    /// both are done. What was asked for and not begun is left out. Nothing can be played
    /// afterwards.
    pub async fn close(&self) {
        self.closing.cancel();
        // By the end of the task.
        self.messages.closed().await;
    }

    fn send(&self, message: Message) {
        if self.messages.send(message).is_err() {
            tracing::warn!("nothing is played any more");
        }
    }
}

type Work<T> = AbortOnDropHandle<T>;

fn work<T: Send + 'static>(run: impl Future<Output = T> + Send + 'static) -> Work<T> {
    AbortOnDropHandle::new(tokio::spawn(run))
}

/// Ends `work` and waits until nothing of it runs any more.
async fn end<T>(work: Work<T>) {
    work.abort();
    // Cancelled, or done in the meantime. Neither matters.
    drop(work.await);
}

/// A panic in a piece of work fails the session, not the task.
async fn result_of<T>(work: &mut Work<Result<T, CommandError>>) -> Result<T, CommandError> {
    let panicked = |_| Err(CommandError::internal("a step of the session panicked"));
    work.await.unwrap_or_else(panicked)
}

mod stage;
mod state;

use stage::{Stage, minutes_left, seconds_left};
use state::*;
