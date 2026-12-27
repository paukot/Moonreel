// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The one error shape that crosses IPC (docs/03-architecture.md, IPC contract).
///
/// Each crate turns its own error enum into this with a `From` implementation beside the
/// enum, so the codes of a module live with the module.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CommandError {
    /// A code from the catalogue in docs/10-errors-and-recovery.md. Never renamed.
    pub code: String,
    /// Values for the translated message.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, ErrorParam>,
    pub retryable: bool,
    /// English, for logs and the diagnostics view only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(untagged)]
pub enum ErrorParam {
    Text(String),
    Number(f64),
}

impl CommandError {
    pub fn new(code: &str) -> Self {
        Self {
            code: code.into(),
            params: BTreeMap::new(),
            retryable: false,
            detail: None,
        }
    }

    pub fn internal(detail: impl Into<String>) -> Self {
        Self::new("app.internal").with_detail(detail)
    }

    #[must_use]
    pub fn with_param(mut self, name: &str, value: impl Into<String>) -> Self {
        self.params
            .insert(name.into(), ErrorParam::Text(value.into()));
        self
    }

    #[must_use]
    pub fn with_number(mut self, name: &str, value: f64) -> Self {
        self.params.insert(name.into(), ErrorParam::Number(value));
        self
    }

    #[must_use]
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    #[must_use]
    pub fn retryable(mut self) -> Self {
        self.retryable = true;
        self
    }
}
