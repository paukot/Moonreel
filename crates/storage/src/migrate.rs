// SPDX-License-Identifier: GPL-3.0-or-later

//! The migration runner (docs/07-data-and-storage.md, Migrations; G50).

use std::path::{Path, PathBuf};

use sqlx::{AssertSqlSafe, Connection, SqliteConnection};

use crate::StorageError;

const BACKUPS_KEPT: usize = 2;

pub(crate) struct Migration {
    /// The number in the file name, and the `user_version` after it has run.
    pub version: u32,
    pub sql: &'static str,
    /// For a migration that rebuilds a table: foreign keys are off while it runs and are
    /// checked before the commit.
    pub foreign_keys_off: bool,
}

/// Every file of `migrations/`, in order. A released one is never edited.
pub(crate) const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        sql: include_str!("../migrations/0001_first_slice.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 2,
        sql: include_str!("../migrations/0002_unmatched_shows.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 3,
        sql: include_str!("../migrations/0003_images.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 4,
        sql: include_str!("../migrations/0004_library.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 5,
        sql: include_str!("../migrations/0005_history_mode.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 6,
        sql: include_str!("../migrations/0006_address_imported.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 7,
        sql: include_str!("../migrations/0007_downloads.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 8,
        sql: include_str!("../migrations/0008_download_files.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 9,
        sql: include_str!("../migrations/0009_signed_packs.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 10,
        sql: include_str!("../migrations/0010_local_library.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 11,
        sql: include_str!("../migrations/0011_trackers.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 12,
        sql: include_str!("../migrations/0012_rich_anilist.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 13,
        sql: include_str!("../migrations/0013_notified_episodes.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 14,
        sql: include_str!("../migrations/0014_drop_legacy.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 15,
        sql: include_str!("../migrations/0015_list_indexes.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 16,
        sql: include_str!("../migrations/0016_catalog_answers.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 17,
        sql: include_str!("../migrations/0017_show_playback.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 18,
        sql: include_str!("../migrations/0018_notifications.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 19,
        sql: include_str!("../migrations/0019_sync_outbox.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 20,
        sql: include_str!("../migrations/0020_sign_in_ends.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 21,
        sql: include_str!("../migrations/0021_full_entries.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 22,
        sql: include_str!("../migrations/0022_favourites.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 23,
        sql: include_str!("../migrations/0023_file_episode.sql"),
        foreign_keys_off: false,
    },
    Migration {
        version: 24,
        sql: include_str!("../migrations/0024_group_asked.sql"),
        foreign_keys_off: false,
    },
];

pub(crate) fn latest(migrations: &[Migration]) -> u32 {
    migrations.last().map_or(0, |migration| migration.version)
}

pub(crate) async fn version(connection: &mut SqliteConnection) -> Result<u32, StorageError> {
    Ok(sqlx::query_scalar("PRAGMA user_version")
        .fetch_one(connection)
        .await?)
}

/// Brings the database in `file`, open as `connection`, up to the last of `migrations`.
pub(crate) async fn run(
    connection: &mut SqliteConnection,
    file: &Path,
    migrations: &[Migration],
) -> Result<(), StorageError> {
    let current = version(connection).await?;
    let mut backup = None;
    for migration in migrations.iter().filter(|m| m.version > current) {
        let failed = |backup: &Option<PathBuf>, error: StorageError| match error {
            corrupt @ StorageError::Corrupt(_) => corrupt,
            source => StorageError::MigrationFailed {
                version: migration.version,
                backup: backup.clone(),
                source: Box::new(source),
            },
        };
        // Version 0 is a new database: there is nothing to copy.
        if current > 0 && backup.is_none() {
            let copy = back_up(connection, file, current)
                .await
                .map_err(|error| failed(&None, error))?;
            backup = Some(copy);
        }
        apply(connection, migration)
            .await
            .map_err(|error| failed(&backup, error))?;
        tracing::info!(version = migration.version, "database migrated");
    }
    Ok(())
}

async fn apply(
    connection: &mut SqliteConnection,
    migration: &Migration,
) -> Result<(), StorageError> {
    if !migration.foreign_keys_off {
        return apply_in_transaction(connection, migration).await;
    }
    // SQLite ignores this switch inside a transaction.
    sqlx::query("PRAGMA foreign_keys = OFF")
        .execute(&mut *connection)
        .await?;
    let result = apply_in_transaction(connection, migration).await;
    sqlx::query("PRAGMA foreign_keys = ON")
        .execute(&mut *connection)
        .await?;
    result
}

async fn apply_in_transaction(
    connection: &mut SqliteConnection,
    migration: &Migration,
) -> Result<(), StorageError> {
    let mut transaction = connection.begin().await?;
    sqlx::raw_sql(migration.sql)
        .execute(&mut *transaction)
        .await?;
    if migration.foreign_keys_off {
        let broken = sqlx::query("PRAGMA foreign_key_check")
            .fetch_optional(&mut *transaction)
            .await?;
        if broken.is_some() {
            return Err(sqlx::Error::Protocol("a row lost the row it refers to".into()).into());
        }
    }
    // A pragma takes no bound value. The number is one of ours, never input.
    let set_version = format!("PRAGMA user_version = {}", migration.version);
    sqlx::query(AssertSqlSafe(set_version))
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(())
}

/// Copies the database to `<file>.bak-<version>` and removes all but the newest copies.
async fn back_up(
    connection: &mut SqliteConnection,
    file: &Path,
    version: u32,
) -> Result<PathBuf, StorageError> {
    let target = with_suffix(file, &format!(".bak-{version}"));
    let unfinished = with_suffix(file, &format!(".bak-{version}.tmp"));
    // `VACUUM INTO` refuses to write over a file, such as one left by a crash.
    match std::fs::remove_file(&unfinished) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    let Some(unfinished_text) = unfinished.to_str() else {
        return Err(std::io::Error::other("the data folder's name is not valid text").into());
    };
    sqlx::query("VACUUM INTO ?")
        .bind(unfinished_text)
        .execute(connection)
        .await?;
    std::fs::rename(&unfinished, &target)?;
    remove_old_backups(file)?;
    Ok(target)
}

fn remove_old_backups(file: &Path) -> std::io::Result<()> {
    let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else {
        return Ok(());
    };
    let prefix = format!("{}.bak-", name.to_string_lossy());
    let mut backups = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let version = entry
            .file_name()
            .to_str()
            .and_then(|name| name.strip_prefix(&prefix))
            .and_then(|version| version.parse::<u32>().ok());
        if let Some(version) = version {
            backups.push((version, entry.path()));
        }
    }
    backups.sort_unstable_by_key(|(version, _)| std::cmp::Reverse(*version));
    for (_, path) in backups.into_iter().skip(BACKUPS_KEPT) {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

fn with_suffix(file: &Path, suffix: &str) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}
