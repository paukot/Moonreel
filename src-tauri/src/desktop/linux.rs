// SPDX-License-Identifier: GPL-3.0-or-later

//! Both calls wait, so they belong on a thread that may.

use std::path::Path;

use gio::prelude::*;
use moonreel_downloads::TrashError;

/// Into the trash of the volume the file is on.
pub fn trash(path: &Path) -> Result<(), TrashError> {
    let trashed = gio::File::for_path(path).trash(gio::Cancellable::NONE);
    trashed.map_err(|error| {
        // Its message holds the path.
        let kind = error.kind::<gio::IOErrorEnum>();
        tracing::warn!(?kind, "a file does not go into the trash");
        match kind {
            Some(gio::IOErrorEnum::NotSupported) => TrashError::Unavailable,
            Some(gio::IOErrorEnum::NotFound) => TrashError::Missing,
            Some(gio::IOErrorEnum::PermissionDenied) => TrashError::Denied,
            _ => TrashError::Failed,
        }
    })
}
