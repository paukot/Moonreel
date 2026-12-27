// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::paths::AppPaths;
use tauri::async_runtime::block_on;
use tempfile::TempDir;

use super::{LONGEST_MESSAGE, log_line, write_bundle};
use crate::folders::Folders;

#[test]
fn diagnostics_are_not_saved_where_a_deletion_would_take_them() {
    let root = TempDir::new().unwrap();
    let under = |name: &str| root.path().join(name);
    let folders = Folders {
        paths: AppPaths::new(
            under("data"),
            under("cache"),
            under("logs"),
            under("videos"),
        ),
        home: None,
        identifier: "dev.moonreel.client".into(),
    };
    for folder in ["data", "cache", "logs"] {
        std::fs::create_dir_all(under(folder)).unwrap();
        let file = under(folder).join("report.zip");
        let refused = block_on(write_bundle(&folders, file.clone(), Vec::new())).unwrap_err();
        assert_eq!(refused.code, "app.export_in_own_folder");
        assert!(!file.exists());
    }
    block_on(write_bundle(&folders, under("report.zip"), b"zip".to_vec())).unwrap();
    assert!(under("report.zip").exists());
}

#[test]
fn a_message_stays_on_one_line() {
    assert_eq!(log_line("a\r\nb\nc"), "a\\nb\\nc");
}

#[test]
fn a_long_message_is_cut_between_characters() {
    let cut = log_line(&"é".repeat(LONGEST_MESSAGE));
    assert_eq!(cut.len(), LONGEST_MESSAGE);
}
