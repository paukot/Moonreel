// SPDX-License-Identifier: GPL-3.0-or-later

//! What the page can ask of the host. A command is also named in `build.rs` and granted in
//! `capabilities/main.json`.

pub mod app;
pub mod catalog;
pub mod history;
pub mod library;
pub mod local_library;
pub mod notifications;
pub mod player;
pub mod settings;
pub mod setup;
pub mod stats;
pub mod trackers;
pub mod updates;
