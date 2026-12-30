// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;
use std::time::Duration;

use sqlx::ConnectOptions;
use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions, SqliteSynchronous,
};

use crate::StorageError;
use crate::migrate::{self, MIGRATIONS};

const READERS: u32 = 4;
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// The open database: one connection for writes, a small read-only pool for reads.
#[derive(Debug, Clone)]
pub struct Database {
    read: SqlitePool,
    write: Writer,
}

#[derive(Debug, Clone)]
enum Writer {
    Open(SqlitePool),
    /// The file was written by a newer Moonreel. It can be read, never changed.
    NewerSchema {
        found: u32,
    },
}

impl Database {
    /// Opens the database, creating and migrating it as needed. A database with a newer
    /// schema is opened for reading only; see [`Database::write_error`].
    pub async fn open(file: &Path) -> Result<Self, StorageError> {
        let known = migrate::latest(MIGRATIONS);
        if file.exists() {
            // Looked up without write access, so that a newer file is not touched at all.
            let mut probe = read_options(file).connect().await?;
            let found = migrate::version(&mut probe).await?;
            sqlx::Connection::close(probe).await?;
            if found > known {
                return Ok(Self {
                    read: read_pool(file).await?,
                    write: Writer::NewerSchema { found },
                });
            }
        }

        let options = SqliteConnectOptions::new()
            .filename(file)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .foreign_keys(true)
            .busy_timeout(BUSY_TIMEOUT);
        let write = SqlitePoolOptions::new()
            .max_connections(1)
            .idle_timeout(None)
            .max_lifetime(None)
            .test_before_acquire(false)
            .connect_with(options)
            .await?;
        if let Err(error) = migrate_to_latest(&write, file).await {
            // Closed before the error goes on: the file may be replaced next.
            write.close().await;
            return Err(error);
        }

        Ok(Self {
            read: read_pool(file).await?,
            write: Writer::Open(write),
        })
    }

    /// Why this database cannot be changed, if it cannot.
    pub fn write_error(&self) -> Option<StorageError> {
        self.writer().err()
    }

    /// The number of the last migration the file has had.
    pub async fn schema_version(&self) -> Result<u32, StorageError> {
        let mut reader = self.reader().acquire().await?;
        migrate::version(&mut reader).await
    }

    /// Folds the write-ahead log into the file and closes it.
    pub async fn close(&self) {
        // The last connection to close does the folding, and a read-only one cannot.
        self.read.close().await;
        if let Writer::Open(pool) = &self.write {
            pool.close().await;
        }
    }

    pub(crate) fn reader(&self) -> &SqlitePool {
        &self.read
    }

    pub(crate) fn writer(&self) -> Result<&SqlitePool, StorageError> {
        match &self.write {
            Writer::Open(pool) => Ok(pool),
            Writer::NewerSchema { found } => Err(StorageError::NewerSchema {
                found: *found,
                known: migrate::latest(MIGRATIONS),
            }),
        }
    }
}

async fn migrate_to_latest(pool: &SqlitePool, file: &Path) -> Result<(), StorageError> {
    let mut connection = pool.acquire().await?;
    migrate::run(&mut connection, file, MIGRATIONS).await
}

fn read_options(file: &Path) -> SqliteConnectOptions {
    SqliteConnectOptions::new()
        .filename(file)
        .read_only(true)
        .foreign_keys(true)
        .busy_timeout(BUSY_TIMEOUT)
}

/// As with the one that writes, a connection to a file on this disk does not go stale. Asking it
/// first would only make every query wait once more.
async fn read_pool(file: &Path) -> Result<SqlitePool, StorageError> {
    Ok(SqlitePoolOptions::new()
        .max_connections(READERS)
        .idle_timeout(None)
        .max_lifetime(None)
        .test_before_acquire(false)
        .connect_with(read_options(file))
        .await?)
}
