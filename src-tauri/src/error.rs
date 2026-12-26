// SPDX-License-Identifier: GPL-3.0-or-later

use std::future::{Future, poll_fn};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::pin;
use std::task::Poll;

use moonreel_common::error::CommandError;

/// Runs the body of a command. A panic becomes `app.internal`: without this the page would
/// wait for an answer that never comes. The panic hook has logged it by then.
pub async fn guarded<T>(
    body: impl Future<Output = Result<T, CommandError>>,
) -> Result<T, CommandError> {
    let mut body = pin!(body);
    // The body is never polled again after a panic, so nothing sees it half done.
    let result = poll_fn(|context| {
        catch_unwind(AssertUnwindSafe(|| body.as_mut().poll(context)))
            .unwrap_or_else(|_| Poll::Ready(Err(CommandError::internal("a command panicked"))))
    })
    .await;
    if let Err(error) = &result {
        tracing::warn!(code = error.code, detail = error.detail, "command failed");
    }
    result
}

#[cfg(test)]
#[path = "error_test.rs"]
mod error_test;
