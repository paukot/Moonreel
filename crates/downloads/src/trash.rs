// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use async_trait::async_trait;

/// Why a file is not in the trash. It is where it was then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrashError {
    /// There is none for this folder.
    Unavailable,
    Missing,
    Denied,
    Failed,
}

/// The trash of the desktop.
#[async_trait]
pub trait Trash: Send + Sync {
    async fn trash(&self, path: &Path) -> Result<(), TrashError>;
}
