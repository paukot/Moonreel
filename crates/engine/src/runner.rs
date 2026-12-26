// SPDX-License-Identifier: GPL-3.0-or-later

use async_trait::async_trait;
use moonreel_tools::process::{self, Output, Process, ProcessError};
use tokio_util::sync::CancellationToken;

/// Starts the engine's processes. A test puts its own in place of the real one.
#[async_trait]
pub trait Runner: Send + Sync {
    async fn run(
        &self,
        process: Process,
        cancel: &CancellationToken,
    ) -> Result<Output, ProcessError>;
}

pub struct ProcessRunner;

#[async_trait]
impl Runner for ProcessRunner {
    async fn run(
        &self,
        process: Process,
        cancel: &CancellationToken,
    ) -> Result<Output, ProcessError> {
        process::run(process, cancel).await
    }
}
