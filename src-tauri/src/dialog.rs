// SPDX-License-Identifier: GPL-3.0-or-later

//! The file dialogs, which are opened here so that no path comes from the page (G41).

use std::path::{Path, PathBuf};

use moonreel_common::error::CommandError;
use moonreel_tools::discovery::Tool;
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

/// Where to write the diagnostics bundle. None when the user closes the dialog.
pub async fn save_diagnostics(
    window: &WebviewWindow,
    name: &Path,
) -> Result<Option<PathBuf>, CommandError> {
    let mut dialog = window
        .dialog()
        .file()
        .set_parent(window)
        .add_filter(
            zip_name(host_string(window, "host.dialog.zip_file")),
            &["zip"],
        )
        .set_file_name(name.to_string_lossy());
    // Without a database no string is known, and an empty title would be worse than the
    // system's own.
    let title = host_string(window, "host.dialog.diagnostics");
    if !title.is_empty() {
        dialog = dialog.set_title(title);
    }
    let (chosen, choice) = oneshot::channel();
    dialog.save_file(move |path| {
        let _ = chosen.send(path);
    });
    path(choice.await)
}

/// A file type with an empty name shows as a blank entry, and a portal may refuse the whole
/// dialog for it.
fn zip_name(known: String) -> String {
    if known.is_empty() {
        "ZIP".into()
    } else {
        known
    }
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

/// Picks an external subtitle file (`.ass`, `.ssa`, `.srt`, `.vtt`, `.sub`, `.idx`).
pub async fn open_subtitle(window: &WebviewWindow) -> Result<Option<PathBuf>, CommandError> {
    let subs_label = host_string(window, "host.dialog.subtitles_file");
    let all_label = host_string(window, "host.dialog.all_files");
    let dialog = window
        .dialog()
        .file()
        .set_parent(window)
        .add_filter(
            if subs_label.is_empty() {
                "Subtitles".into()
            } else {
                subs_label
            },
            &["ass", "ssa", "srt", "vtt", "sub", "idx"],
        )
        .add_filter(
            if all_label.is_empty() {
                "All files".into()
            } else {
                all_label
            },
            &["*"],
        );
    let (chosen, choice) = oneshot::channel();
    dialog.pick_file(move |path| {
        let _ = chosen.send(path);
    });
    path(choice.await)
}

/// The program of `tool`. None when the user closes the dialog.
pub async fn open_program(
    window: &WebviewWindow,
    tool: Tool,
) -> Result<Option<PathBuf>, CommandError> {
    let title = match tool {
        Tool::YtDlp => "host.dialog.yt_dlp",
        Tool::Ffmpeg => "host.dialog.ffmpeg",
        Tool::CurlImpersonate => "host.dialog.curl_impersonate",
        _ => "host.dialog.program",
    };
    let dialog = window
        .dialog()
        .file()
        .set_parent(window)
        .set_title(host_string(window, title));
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

#[cfg(test)]
#[path = "dialog_test.rs"]
mod dialog_test;
