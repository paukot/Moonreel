// SPDX-License-Identifier: GPL-3.0-or-later

//! The user's own lists beside the statuses. Which shows are in one is a part of their entries
//! ([`LibraryEntry::collections`](crate::LibraryEntry)); here are the lists themselves.

use moonreel_common::ids::AnilistId;
use serde::Serialize;
use sqlx::{FromRow, SqliteConnection};
use ts_rs::TS;

use crate::library::LONGEST_NAME;
use crate::shows::not_flagged;
use crate::{Database, StorageError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, FromRow)]
#[ts(export)]
pub struct Collection {
    pub name: String,
    pub shows: u32,
    /// Whether the connected AniList account has it as a custom list.
    pub on_anilist: bool,
}

impl Database {
    pub async fn collections(&self) -> Result<Vec<Collection>, StorageError> {
        Ok(sqlx::query_as(concat!(
            "SELECT c.name, c.on_anilist,
                    (SELECT count(*) FROM collection_entries AS e
                     WHERE e.collection_id = c.id AND ",
            not_flagged!("e.anilist_id"),
            ") AS shows
             FROM collections AS c ORDER BY c.name COLLATE NOCASE, c.name"
        ))
        .fetch_all(self.reader())
        .await?)
    }

    /// Whether it is a new one.
    pub async fn add_collection(&self, name: &str, now: i64) -> Result<bool, StorageError> {
        let name = name.trim();
        if name.is_empty() || name.len() > LONGEST_NAME {
            return Err(StorageError::InvalidEntry {
                field: "collections",
            });
        }
        let mut writer = self.writer()?.acquire().await?;
        Ok(put(&mut writer, name, now).await?)
    }

    /// The shows that were in it stay on their lists.
    pub async fn delete_collection(&self, name: &str) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM collections WHERE name = ?")
            .bind(name)
            .execute(self.writer()?)
            .await?;
        Ok(())
    }

    /// Takes over which custom lists the AniList account has. One that it had and has no more
    /// goes here too.
    pub async fn collections_on_anilist(
        &self,
        names: &[String],
        now: i64,
    ) -> Result<(), StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        let there = serde_json::json!(names).to_string();
        sqlx::query(
            "DELETE FROM collections
             WHERE on_anilist AND name NOT IN (SELECT value FROM json_each(?))",
        )
        .bind(&there)
        .execute(&mut *transaction)
        .await?;
        for name in names {
            put(&mut transaction, name, now).await?;
        }
        sqlx::query(
            "UPDATE collections SET on_anilist = 1
             WHERE name IN (SELECT value FROM json_each(?))",
        )
        .bind(&there)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(())
    }
}

/// Makes the collection if it is not there. Whether it is a new one.
pub(crate) async fn put(
    connection: &mut SqliteConnection,
    name: &str,
    now: i64,
) -> Result<bool, sqlx::Error> {
    let made = sqlx::query("INSERT OR IGNORE INTO collections (name, created_at) VALUES (?, ?)")
        .bind(name)
        .bind(now)
        .execute(connection)
        .await?;
    Ok(made.rows_affected() > 0)
}

/// Puts a show into these collections and out of all others.
pub(crate) async fn put_show(
    connection: &mut SqliteConnection,
    id: AnilistId,
    names: &[String],
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM collection_entries WHERE anilist_id = ?")
        .bind(id.0)
        .execute(&mut *connection)
        .await?;
    for name in names {
        put(connection, name, now).await?;
        sqlx::query(
            "INSERT INTO collection_entries (collection_id, anilist_id)
             SELECT id, ? FROM collections WHERE name = ?",
        )
        .bind(id.0)
        .bind(name)
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}
