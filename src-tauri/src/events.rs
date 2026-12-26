// SPDX-License-Identifier: GPL-3.0-or-later

//! What the host tells the page without being asked (docs/03-architecture.md, Events). A
//! module raises an event and the host forwards it.

use std::collections::BTreeMap;

use moonreel_common::error::ErrorParam;
use serde::Serialize;
use ts_rs::TS;

/// Carries a [`Toast`]. `npm run gen:commands` hands the name to the page.
pub const TOAST_EVENT: &str = "moonreel://notify/toast";

/// Carries an `EngineStatus`, whenever the pack or its mode changes.
pub const ENGINE_STATUS_EVENT: &str = "moonreel://engine/status";

/// Carries a [`HealthBanner`], and null when the banner is no longer due.
pub const HEALTH_BANNER_EVENT: &str = "moonreel://engine/health-banner";

/// A banner about the engine: a code the page translates, never text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct HealthBanner {
    pub level: BannerLevel,
    pub code: String,
}

/// The banner variants of DESIGN.md.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum BannerLevel {
    Info,
    Warning,
    Blocking,
}

/// A message for the user from the host: a code the page translates, never text.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Toast {
    pub code: String,
    /// Values for the translated message.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, ErrorParam>,
    pub level: ToastLevel,
}

/// The toast variants of DESIGN.md.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ToastLevel {
    Info,
    Success,
    Warning,
    Danger,
}
