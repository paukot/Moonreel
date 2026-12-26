// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs ani-cli: search, episode lists and stream links (docs/04-engine-ani-cli.md). The
//! only crate that starts a shell.

pub mod bridge;
pub mod bridge_parser;
pub mod env;
mod error;
pub mod exact_match;
pub mod limits;
pub mod link_choice;
pub mod messages;
pub mod pack;
pub mod runner;
mod types;

pub use error::EngineError;
pub use types::{
    Engine, EngineHealth, EngineMode, EngineStatus, HealthStep, ModeScope, Operation, Resolved,
    SearchOpts, StepOutcome,
};
