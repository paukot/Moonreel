// SPDX-License-Identifier: GPL-3.0-or-later

//! What closing the window does, and when the app ends without one
//! (docs/02-screens-and-flows.md, Window and OS behaviour). It knows nothing of the window:
//! [`crate::lifecycle`] tells it what happens and does what it answers.

use moonreel_downloads::{Batch, BatchProgress, DownloadEvent, Notice, QueueSummary};
use moonreel_storage::settings::CloseAction;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What the user says to the question about running downloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum CloseChoice {
    Keep,
    Pause,
    Cancel,
}

/// What the page says about a window that was asked to close and is still there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CloseRequest {
    /// It asks what is to become of the downloads.
    Ask { with_player: bool, has_tray: bool },
    /// The open question is about something else now. It asks nothing anew.
    Reword { with_player: bool },
    /// It has decided without an answer: the question is over.
    Withdrawn,
    /// There is no tray to go to, so the window is only minimised.
    NoTray,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    /// The close button, or a session that asks its windows to close: the two look alike.
    Close {
        on_close: CloseAction,
        has_tray: bool,
    },
    Answer {
        choice: CloseChoice,
        has_tray: bool,
    },
    /// The window is there again.
    Shown,
    /// The page's process died, and with it what was on the page.
    PageGone,
    TrayPause,
    TrayResume,
    /// The notification of that number was closed, or has had its time.
    NoticeOver(u32),
    /// Boxed, as it is many times the size of the rest.
    Downloads(Box<DownloadEvent>),
    /// Whether a player goes on without the window.
    Player(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Page(CloseRequest),
    /// Brings the window up, out of the task bar too.
    Raise,
    Hide,
    /// Stops the downloads without pausing them, until [`Step::Release`].
    Hold,
    Release,
    PauseAll,
    ResumeAll,
    /// Shows the notification, after which [`Input::NoticeOver`] with its number follows.
    Notify(Notice, u32),
    Exit,
}

/// What the tray shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayView {
    /// Nothing goes on until the queue is resumed.
    pub paused: bool,
    /// Nothing is left, and the notification that says so may still be answered.
    pub over: bool,
    pub progress: BatchProgress,
}

#[derive(Default)]
pub struct Background {
    queue: QueueSummary,
    batch: Batch,
    player: bool,
    /// The window was closed, and the app goes on.
    hidden: bool,
    /// The user chose to pause downloads while a player keeps the app.
    held: bool,
    /// The question is on the screen.
    asking: bool,
    /// The queue was paused in the tray, which stays to resume it.
    tray_paused: bool,
    /// How many notifications there have been.
    notices: u32,
    /// The notification that the app, without a window, is still there for.
    awaited: Option<u32>,
}

impl Background {
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// Whether there are downloads that the computer should stay awake for.
    pub fn keeps_awake(&self) -> bool {
        self.queue.continues() && !self.held
    }

    /// None while there is to be no tray icon.
    pub fn tray(&self) -> Option<TrayView> {
        let goes_on = self.queue.continues();
        let waits = self.awaited.is_some();
        let wanted = self.hidden && ((goes_on && !self.held) || self.tray_paused || waits);
        wanted.then(|| TrayView {
            paused: !goes_on,
            over: waits && self.queue.active == 0 && self.queue.waiting == 0,
            progress: self.batch.progress(&self.queue),
        })
    }

    pub fn step(&mut self, input: Input) -> Vec<Step> {
        let mut steps = match input {
            Input::Close { on_close, has_tray } => {
                // A page that does not answer must not keep the window for ever.
                let was_asking = std::mem::take(&mut self.asking);
                let on_close = if was_asking {
                    CloseAction::Pause
                } else {
                    on_close
                };
                let mut steps = self.close(on_close, has_tray);
                // A page that lives on must not be found still asking.
                if was_asking && !steps.contains(&Step::Exit) {
                    steps.insert(0, Step::Page(CloseRequest::Withdrawn));
                }
                steps
            }
            Input::Answer { choice, has_tray } => {
                let was_asking = std::mem::take(&mut self.asking);
                let on_close = match choice {
                    CloseChoice::Keep => Some(CloseAction::Continue),
                    CloseChoice::Pause => Some(CloseAction::Pause),
                    CloseChoice::Cancel => None,
                };
                match on_close {
                    // By now there may be nothing left to decide about.
                    Some(on_close) if was_asking && self.queue.continues() => {
                        self.close(on_close, has_tray)
                    }
                    _ => Vec::new(),
                }
            }
            Input::Shown => {
                self.hidden = false;
                self.tray_paused = false;
                self.awaited = None;
                if std::mem::take(&mut self.held) {
                    vec![Step::Release]
                } else {
                    Vec::new()
                }
            }
            Input::PageGone => {
                self.asking = false;
                Vec::new()
            }
            Input::TrayPause => {
                self.tray_paused = true;
                vec![Step::PauseAll]
            }
            Input::TrayResume => vec![Step::ResumeAll],
            Input::NoticeOver(number) => {
                self.awaited.take_if(|awaited| *awaited == number);
                Vec::new()
            }
            Input::Downloads(event) => {
                let notice = self.batch.hear(&event);
                if let DownloadEvent::Queue(queue) = *event {
                    // Only a queue that goes on again, not one from before the pause.
                    self.tray_paused &= !(self.queue.paused && !queue.paused);
                    self.queue = queue;
                    // The page takes the question back by itself.
                    self.asking &= self.queue.continues();
                }
                notice
                    .map(|notice| self.notify(notice))
                    .into_iter()
                    .collect()
            }
            Input::Player(with_player) => {
                let is_news = std::mem::replace(&mut self.player, with_player) != with_player;
                let reword = Step::Page(CloseRequest::Reword { with_player });
                (self.asking && is_news)
                    .then_some(reword)
                    .into_iter()
                    .collect()
            }
        };
        if self.is_over() && !steps.contains(&Step::Exit) {
            steps.push(Step::Exit);
        }
        steps
    }

    fn notify(&mut self, notice: Notice) -> Step {
        self.notices = self.notices.wrapping_add(1);
        // Only a window that is gone already is held back from ending.
        self.awaited = self.hidden.then_some(self.notices);
        Step::Notify(notice, self.notices)
    }

    fn close(&mut self, on_close: CloseAction, has_tray: bool) -> Vec<Step> {
        if !self.queue.continues() {
            return self.without_downloads();
        }
        match on_close {
            CloseAction::Ask => {
                self.asking = true;
                let with_player = self.player;
                let question = CloseRequest::Ask {
                    with_player,
                    has_tray,
                };
                vec![Step::Raise, Step::Page(question)]
            }
            CloseAction::Continue if has_tray || self.player => {
                self.hidden = true;
                vec![Step::Hide]
            }
            CloseAction::Continue => vec![Step::Page(CloseRequest::NoTray)],
            CloseAction::Pause if self.player => {
                self.hidden = true;
                self.held = true;
                vec![Step::Hide, Step::Hold]
            }
            CloseAction::Pause => vec![Step::Exit],
        }
    }

    fn without_downloads(&mut self) -> Vec<Step> {
        if self.player {
            self.hidden = true;
            vec![Step::Hide]
        } else {
            vec![Step::Exit]
        }
    }

    /// Without a window, only a player, downloads that go on or wait in the tray, or a
    /// notification that may still be answered keep the app.
    fn is_over(&self) -> bool {
        let waits = self.tray_paused || self.awaited.is_some();
        self.hidden && !self.player && !self.keeps_awake() && !waits
    }
}

#[cfg(test)]
#[path = "background_test.rs"]
mod background_test;
