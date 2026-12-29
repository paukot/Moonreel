// SPDX-License-Identifier: GPL-3.0-or-later

//! What every Moonreel crate shares. Nothing here depends on `tauri`.

pub mod error;
pub mod host_text;
pub mod http;
pub mod ids;
pub mod install_kind;
pub mod names;
pub mod pack;
pub mod paths;
pub mod picture;
pub mod random;
pub mod redact;
pub mod scrub;
pub mod time;
pub mod toast;
pub mod tool;

/// The application identifier (D1). It names the per-user data folders.
pub const APP_ID: &str = "dev.moonreel.client";
