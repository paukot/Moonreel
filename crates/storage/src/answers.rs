// SPDX-License-Identifier: GPL-3.0-or-later

//! What AniList answered to questions that are not about one show
//! (docs/07-data-and-storage.md, Caches and their limits). How long an answer counts is the
//! caller's to say.

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{Database, StorageError};

impl Database {
    /// An answer and when it was fetched. One that cannot be read is none.
    pub async fn answer<T: DeserializeOwned>(
        &self,
        key: &str,
    ) -> Result<Option<(T, i64)>, StorageError> {
        let row: Option<(String, i64)> =
            sqlx::query_as("SELECT value, fetched_at FROM catalog_answers WHERE key = ?")
                .bind(key)
                .fetch_optional(self.reader())
                .await?;
        Ok(row.and_then(|(text, at)| Some((serde_json::from_str(&text).ok()?, at))))
    }

    pub async fn put_answer(
        &self,
        key: &str,
        value: &impl Serialize,
        now: i64,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO catalog_answers (key, value, fetched_at) VALUES (?, ?, ?)
             ON CONFLICT (key) DO UPDATE SET
               value = excluded.value, fetched_at = excluded.fetched_at",
        )
        .bind(key)
        .bind(serde_json::json!(value).to_string())
        .bind(now)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    /// Removes the answers that were fetched before `cutoff`.
    pub async fn prune_answers(&self, cutoff: i64) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM catalog_answers WHERE fetched_at < ?")
            .bind(cutoff)
            .execute(self.writer()?)
            .await?;
        Ok(())
    }
}
