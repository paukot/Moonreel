// SPDX-License-Identifier: GPL-3.0-or-later

//! Every setting of docs/09-settings.md: its type, default, limits and who may change it,
//! and the typed copy the host reads.

mod diagnostics;
mod mpv_keys;
mod registry;
mod store;
pub mod template;

pub use registry::{
    AutoOnOff, Backend, CloseAction, GamepadGlyphs, HardwareDecoding, ImpersonateMode,
    InternalSettings, LogLevel, Page, ResumePolicy, Settings, SettingsDefaults, StartScreen,
    SubtitleHandling, SystemOnOff, Theme, TitleLanguage, UpdateChannel,
};
pub use store::SettingsStore;
