// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use moonreel_storage::StorageError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("library root folder does not exist: {0}")]
    RootNotFound(String),

    #[error("library root folder is already added: {0}")]
    RootDuplicate(String),

    #[error("library root folder shares files with one that is added: {0}")]
    RootNested(String),

    #[error("failed to scan folder: {0}")]
    ScanIo(#[from] std::io::Error),

    #[error("database error: {0}")]
    Storage(#[from] StorageError),

    #[error("metadata lookup failed: {0}")]
    Lookup(String),
}

impl From<LibraryError> for CommandError {
    fn from(error: LibraryError) -> Self {
        match error {
            LibraryError::RootNotFound(path) => {
                CommandError::new("library.root_not_found").with_detail(path)
            }
            LibraryError::RootDuplicate(path) => {
                CommandError::new("library.root_duplicate").with_detail(path)
            }
            LibraryError::RootNested(path) => {
                CommandError::new("library.root_nested").with_detail(path)
            }
            LibraryError::ScanIo(err) => {
                CommandError::new("library.scan_failed").with_detail(err.to_string())
            }
            LibraryError::Storage(err) => err.into(),
            LibraryError::Lookup(msg) => CommandError::new("library.match_failed").with_detail(msg),
        }
    }
}
