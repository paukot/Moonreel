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
    #[error("the engine pack {id} has no row")]
    UnknownPack { id: String },
    #[error("not a library export: {reason}")]
    ImportInvalid { reason: String },
    #[error("the export is of version {found}, which is newer than this one")]
    ImportNewer { found: u64 },
    #[error("the file to import cannot be read: {0}")]
    ImportUnreadable(#[source] std::io::Error),
    // The paths are left out of these texts: they are written to the log.
    #[error("the export could not be written: {source}")]
    ExportFailed {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("the history file of ani-cli cannot be read: {source}")]
    HistoryUnreadable {
        path: PathBuf,
        source: std::io::Error,
    },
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
            // Every pack that is tested has been installed before.
            StorageError::UnknownPack { .. } => Self::new("app.internal"),
            StorageError::ImportInvalid { .. } => Self::new("library.import_invalid"),
            StorageError::ImportNewer { .. } => Self::new("library.import_newer"),
            StorageError::ImportUnreadable(_) => Self::new("library.import_unreadable"),
            StorageError::ExportFailed { path, .. } => {
                Self::new("library.export_failed").with_param("path", path.to_string_lossy())
            }
            StorageError::HistoryUnreadable { path, .. } => {
                Self::new("library.anicli_unreadable").with_param("path", path.to_string_lossy())
            }
        };
        command_error.with_detail(detail)
    }
}
