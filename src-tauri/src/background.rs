// SPDX-License-Identifier: GPL-3.0-or-later

//! What closing the window does, and when the app ends without one
//! (docs/02-screens-and-flows.md, Window and OS behaviour). It knows nothing of the window:
//! [`crate::lifecycle`] tells it what happens and does what it answers.

use serde::Deserialize;
use ts_rs::TS;

/// Kept for IPC compatibility with the close-request handler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum CloseChoice {
    Keep,
    Pause,
    Cancel,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    Close,
    /// The window is there again.
    Shown,
    /// The page's process died, and with it what was on the page.
    PageGone,
    /// Whether a player goes on without the window.
    Player(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Hide,
    Exit,
}

#[derive(Default)]
pub struct Background {
    player: bool,
    /// The window was closed, and the app goes on while a player runs.
    hidden: bool,
}

impl Background {
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    pub fn step(&mut self, input: Input) -> Vec<Step> {
        let mut steps = match input {
            Input::Close => {
                if self.player {
                    self.hidden = true;
                    vec![Step::Hide]
                } else {
                    vec![Step::Exit]
                }
            }
            Input::Shown => {
                self.hidden = false;
                Vec::new()
            }
            Input::PageGone => Vec::new(),
            Input::Player(with_player) => {
                self.player = with_player;
                Vec::new()
            }
        };
        if self.hidden && !self.player && !steps.contains(&Step::Exit) {
            steps.push(Step::Exit);
        }
        steps
    }
}
