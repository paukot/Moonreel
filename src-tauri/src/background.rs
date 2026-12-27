// SPDX-License-Identifier: GPL-3.0-or-later

//! What closing the window does, and when the app ends without one
//! (docs/02-screens-and-flows.md, Window and OS behaviour). It knows nothing of the window:
//! [`crate::lifecycle`] tells it what happens and does what it answers.

use moonreel_downloads::QueueSummary;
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
    Ask { with_player: bool },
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
    Queue(QueueSummary),
    /// Whether a player goes on without the window.
    Player(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Page(CloseRequest),
    Hide,
    /// Stops the downloads without pausing them, until [`Step::Release`].
    Hold,
    Release,
    Exit,
}

#[derive(Default)]
pub struct Background {
    queue: QueueSummary,
    player: bool,
    /// The window was closed, and the app goes on.
    hidden: bool,
    /// The user chose to pause downloads while a player keeps the app.
    held: bool,
    /// The question is on the screen.
    asking: bool,
}

impl Background {
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    pub fn step(&mut self, input: Input) -> Vec<Step> {
        let mut steps = match input {
            Input::Close { on_close, has_tray } => {
                // A page that does not answer must not keep the window for ever.
                let on_close = if std::mem::take(&mut self.asking) {
                    CloseAction::Pause
                } else {
                    on_close
                };
                self.close(on_close, has_tray)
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
                if std::mem::take(&mut self.held) {
                    vec![Step::Release]
                } else {
                    Vec::new()
                }
            }
            Input::Queue(queue) => {
                self.queue = queue;
                // The page takes the question back by itself.
                self.asking &= self.queue.continues();
                Vec::new()
            }
            Input::Player(player) => {
                self.player = player;
                Vec::new()
            }
        };
        if self.is_over() && !steps.contains(&Step::Exit) {
            steps.push(Step::Exit);
        }
        steps
    }

    fn close(&mut self, on_close: CloseAction, has_tray: bool) -> Vec<Step> {
        if !self.queue.continues() {
            return self.without_downloads();
        }
        match on_close {
            CloseAction::Ask => {
                self.asking = true;
                let with_player = self.player;
                vec![Step::Page(CloseRequest::Ask { with_player })]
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

    /// Without a window, only a player or downloads that go on keep the app.
    fn is_over(&self) -> bool {
        let downloads = self.queue.continues() && !self.held;
        self.hidden && !self.player && !downloads
    }
}

#[cfg(test)]
#[path = "background_test.rs"]
mod background_test;
