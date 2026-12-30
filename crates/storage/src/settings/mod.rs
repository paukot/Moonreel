// SPDX-License-Identifier: GPL-3.0-or-later

//! Every setting of docs/09-settings.md: its type, default, limits and who may change it,
//! and the typed copy the host reads.

mod diagnostics;
mod mpv_keys;
mod registry;
mod store;

pub use registry::{
    AutoOnOff, Backend, GamepadGlyphs, HardwareDecoding, HomeRow, HomeRowPlace, InternalSettings,
    LogLevel, Page, ResumePolicy, Settings, SettingsDefaults, StartScreen, SystemOnOff, Theme,
    TitleLanguage, UpdateChannel,
};
pub use store::SettingsStore;
