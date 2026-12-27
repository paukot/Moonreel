// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs ani-cli: search, episode lists and stream links (docs/04-engine-ani-cli.md). The
//! only crate that starts a shell.

pub mod bridge;
pub mod bridge_parser;
pub mod bundled;
mod cache;
pub mod env;
mod error;
pub mod exact_match;
pub mod fallback;
pub mod fallback_parser;
mod health;
pub mod launcher;
pub mod limits;
pub mod link_choice;
pub mod messages;
pub mod pack;
pub mod runner;
mod select;
pub mod service;
pub mod shims;
mod source_ref;
mod started_by;
mod types;

pub use error::EngineError;
pub use moonreel_common::pack::{ModeScope, PackList, Verdict};
pub use started_by::StartedBy;
pub use types::{
    Engine, EngineHealth, EngineMode, EngineStatus, HealthStep, LastUse, LimitedBy, Operation,
    Resolved, SearchOpts, Shows, StepOutcome, WantedShow,
};
