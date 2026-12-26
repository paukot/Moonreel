// SPDX-License-Identifier: GPL-3.0-or-later

//! The searches the search field offers again (docs/07-data-and-storage.md).

use crate::{Database, StorageError};

const KEPT: u32 = 20;

impl Database {
    /// The caller asks `search.remember` first.
    pub async fn remember_search(&self, query: &str, now: i64) -> Result<(), StorageError> {
        let query = query.trim();
        if query.is_empty() {
            return Ok(());
        }
        let mut transaction = self.writer()?.begin().await?;
        sqlx::query(
            "INSERT INTO recent_searches (query, used_at) VALUES (?, ?)
             ON CONFLICT (query) DO UPDATE SET used_at = excluded.used_at",
        )
        .bind(query)
        .bind(now)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "DELETE FROM recent_searches WHERE query NOT IN
               (SELECT query FROM recent_searches ORDER BY used_at DESC, rowid DESC LIMIT ?)",
        )
        .bind(KEPT)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(())
    }

    /// The newest first.
    pub async fn recent_searches(&self) -> Result<Vec<String>, StorageError> {
        Ok(sqlx::query_scalar(
            "SELECT query FROM recent_searches ORDER BY used_at DESC, rowid DESC",
        )
        .fetch_all(self.reader())
        .await?)
    }

    pub async fn forget_search(&self, query: &str) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM recent_searches WHERE query = ?")
            .bind(query)
            .execute(self.writer()?)
            .await?;
        Ok(())
    }
}
