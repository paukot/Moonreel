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
    // On Linux no ending is added to a name the user types, so a saved export need not have
    // one. What is chosen is checked when it is read.
    let dialog = json_dialog(window, "host.dialog.import")
        .add_filter(host_string(window, "host.dialog.all_files"), &["*"]);
    let (chosen, choice) = oneshot::channel();
    dialog.pick_file(move |path| {
        let _ = chosen.send(path);
    });
    path(choice.await)
}

/// The program of a player. None when the user closes the dialog.
pub async fn open_program(window: &WebviewWindow) -> Result<Option<PathBuf>, CommandError> {
    let dialog = window
        .dialog()
        .file()
        .set_parent(window)
        .set_title(host_string(window, "host.dialog.program"));
    let (chosen, choice) = oneshot::channel();
    dialog.pick_file(move |path| {
        let _ = chosen.send(path);
    });
    path(choice.await)
}

/// A folder. None when the user closes the dialog.
pub async fn open_folder(window: &WebviewWindow) -> Result<Option<PathBuf>, CommandError> {
    let dialog = window
        .dialog()
        .file()
        .set_parent(window)
        .set_title(host_string(window, "host.dialog.folder"));
    let (chosen, choice) = oneshot::channel();
    dialog.pick_folder(move |path| {
        let _ = chosen.send(path);
    });
    path(choice.await)
}

fn json_dialog(window: &WebviewWindow, title: &str) -> FileDialogBuilder<Wry> {
    window
        .dialog()
        .file()
        .set_parent(window)
        .set_title(host_string(window, title))
        .add_filter(host_string(window, "host.dialog.library_file"), &["json"])
}

/// What the page has named, in the user's language.
fn host_string(window: &WebviewWindow, key: &str) -> String {
    let state = window.state::<AppState>();
    state
        .settings_store()
        .ok()
        .and_then(|store| store.internal().host_strings.get(key).cloned())
        .unwrap_or_default()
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
