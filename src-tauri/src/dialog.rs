// SPDX-License-Identifier: GPL-3.0-or-later

//! The file dialogs, which are opened here so that no path comes from the page (G41).

use std::path::PathBuf;

use moonreel_common::error::CommandError;
use tauri::{Manager, WebviewWindow, Wry};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};
use tokio::sync::oneshot;

use crate::state::AppState;

/// Where to write a library export. None when the user closes the dialog.
pub async fn save_library(
    window: &WebviewWindow,
    name: String,
) -> Result<Option<PathBuf>, CommandError> {
    let dialog = json_dialog(window, "host.dialog.export").set_file_name(name);
    let (chosen, choice) = oneshot::channel();
    // Not the blocking kind, which would hold a thread of the runtime for as long as the
    // dialog is open.
    dialog.save_file(move |path| {
        let _ = chosen.send(path);
    });
    path(choice.await)
}

/// Which library export to read. None when the user closes the dialog.
pub async fn open_library(window: &WebviewWindow) -> Result<Option<PathBuf>, CommandError> {
    let dialog = json_dialog(window, "host.dialog.import");
    let (chosen, choice) = oneshot::channel();
    dialog.pick_file(move |path| {
        let _ = chosen.send(path);
    });
    path(choice.await)
}

fn json_dialog(window: &WebviewWindow, title: &str) -> FileDialogBuilder<Wry> {
    // The page has named these in the user's language.
    let strings = window
        .state::<AppState>()
        .settings_store()
        .map(|store| store.internal().host_strings.clone())
        .unwrap_or_default();
    let text = |key: &str| strings.get(key).cloned().unwrap_or_default();
    window
        .dialog()
        .file()
        .set_parent(window)
        .set_title(text(title))
        .add_filter(text("host.dialog.library_file"), &["json"])
}

fn path(
    choice: Result<Option<FilePath>, oneshot::error::RecvError>,
) -> Result<Option<PathBuf>, CommandError> {
    let chosen = choice.map_err(|_| CommandError::internal("the file dialog gave no answer"))?;
    chosen
        .map(|path| {
            path.into_path()
                .map_err(|error| CommandError::internal(error.to_string()))
        })
        .transpose()
}
