// SPDX-License-Identifier: GPL-3.0-or-later

//! The bookkeeping of the image cache: the `images` table (docs/07-data-and-storage.md).
//! The files themselves belong to the catalog.

use std::collections::HashSet;

use sqlx::FromRow;

use crate::{Database, StorageError};

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct CachedImage {
    pub key: String,
    pub url: String,
    /// Relative to the image cache, with `/` between its parts on every system.
    pub file: String,
    pub bytes: i64,
    pub last_used_at: i64,
}

impl Database {
    pub async fn image(&self, key: &str) -> Result<Option<CachedImage>, StorageError> {
        Ok(
            sqlx::query_as("SELECT key, url, file, bytes, last_used_at FROM images WHERE key = ?")
                .bind(key)
                .fetch_optional(self.reader())
                .await?,
        )
    }

    pub async fn put_image(&self, image: &CachedImage) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO images (key, url, file, bytes, fetched_at, last_used_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)
             ON CONFLICT (key) DO UPDATE SET
               url = excluded.url, file = excluded.file, bytes = excluded.bytes,
               fetched_at = excluded.fetched_at, last_used_at = excluded.last_used_at",
        )
        .bind(&image.key)
        .bind(&image.url)
        .bind(&image.file)
        .bind(image.bytes)
        .bind(image.last_used_at)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    pub async fn use_image(&self, key: &str, now: i64) -> Result<(), StorageError> {
        sqlx::query("UPDATE images SET last_used_at = ? WHERE key = ?")
            .bind(now)
            .bind(key)
            .execute(self.writer()?)
            .await?;
        Ok(())
    }

    /// The size of all cached pictures together.
    pub async fn images_size(&self) -> Result<i64, StorageError> {
        Ok(
            sqlx::query_scalar("SELECT coalesce(sum(bytes), 0) FROM images")
                .fetch_one(self.reader())
                .await?,
        )
    }

    /// Every cached picture, the one used longest ago first.
    pub async fn images_by_use(&self) -> Result<Vec<CachedImage>, StorageError> {
        Ok(sqlx::query_as(
            "SELECT key, url, file, bytes, last_used_at FROM images
             ORDER BY last_used_at, rowid",
        )
        .fetch_all(self.reader())
        .await?)
    }

    pub async fn remove_image(&self, key: &str) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM images WHERE key = ?")
            .bind(key)
            .execute(self.writer()?)
            .await?;
        Ok(())
    }

    /// The files that a row names.
    /// Forgets every kept picture. The files are the cache's to delete.
    pub async fn remove_all_images(&self) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM images")
            .execute(self.writer()?)
            .await?;
        Ok(())
    }

    pub async fn image_files(&self) -> Result<HashSet<String>, StorageError> {
        let files: Vec<String> = sqlx::query_scalar("SELECT file FROM images")
            .fetch_all(self.reader())
            .await?;
        Ok(files.into_iter().collect())
    }
}
