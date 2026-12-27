// SPDX-License-Identifier: GPL-3.0-or-later

//! Both calls wait, so they belong on a thread that may.

use std::path::Path;

use gio::glib::variant::ToVariant;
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

/// Milliseconds. The file manager may have to be started first.
const LONGEST_ANSWER: i32 = 5000;

/// Asks the file manager to show a file. False when there is none that can be asked.
pub fn show(path: &Path) -> bool {
    let uris = vec![gio::File::for_path(path).uri().to_string()];
    let shown = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).and_then(|bus| {
        bus.call_sync(
            Some("org.freedesktop.FileManager1"),
            "/org/freedesktop/FileManager1",
            "org.freedesktop.FileManager1",
            "ShowItems",
            Some(&(uris, "").to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            LONGEST_ANSWER,
            gio::Cancellable::NONE,
        )
    });
    if let Err(error) = &shown {
        tracing::info!(kind = ?error.kind::<gio::IOErrorEnum>(), "no file manager shows a file");
    }
    shown.is_ok()
}
