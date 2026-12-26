// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::PathBuf;

use moonreel_common::error::CommandError;

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("the database has schema {found}, this version knows {known}")]
    NewerSchema { found: u32, known: u32 },
    #[error("migration {version} failed: {source}")]
    MigrationFailed {
        version: u32,
        /// The copy made before the migration. None when there was nothing to copy, or when
        /// making the copy is what failed.
        backup: Option<PathBuf>,
        source: Box<StorageError>,
    },
    #[error("the database is damaged: {0}")]
    Corrupt(#[source] sqlx::Error),
    #[error("database access failed: {0}")]
    Database(#[source] sqlx::Error),
    #[error("file access failed: {0}")]
    File(#[from] std::io::Error),
    #[error("setting {key}: {reason}")]
    InvalidSetting { key: String, reason: &'static str },
    #[error("{field} of a list entry is not allowed")]
    InvalidEntry { field: &'static str },
}

impl From<sqlx::Error> for StorageError {
    fn from(error: sqlx::Error) -> Self {
        /// SQLITE_CORRUPT and SQLITE_NOTADB. The low byte of an extended code is its kind.
        const DAMAGED: [u32; 2] = [11, 26];
        let kind = error
            .as_database_error()
            .and_then(|database| database.code())
            .and_then(|code| code.parse::<u32>().ok())
            .map(|code| code & 0xff);
        if kind.is_some_and(|kind| DAMAGED.contains(&kind)) {
            Self::Corrupt(error)
        } else {
            Self::Database(error)
        }
    }
}

impl From<StorageError> for CommandError {
    fn from(error: StorageError) -> Self {
        let detail = error.to_string();
        let command_error = match error {
            StorageError::NewerSchema { .. } => Self::new("storage.newer_schema"),
            StorageError::MigrationFailed { backup, .. } => {
                let error = Self::new("storage.migration_failed");
                match backup.as_deref().and_then(|path| path.file_name()) {
                    Some(name) => error.with_param("backup", name.to_string_lossy()),
                    None => error,
                }
            }
            StorageError::Corrupt(_) => Self::new("storage.corrupt"),
            StorageError::Database(_) | StorageError::File(_) => {
                Self::new("storage.io").retryable()
            }
            StorageError::InvalidSetting { key, .. } => {
                Self::new("app.setting_invalid").with_param("key", key)
            }
            // The page offers only what is allowed.
            StorageError::InvalidEntry { .. } => Self::new("app.internal"),
        };
        command_error.with_detail(detail)
    }
}
