// SPDX-License-Identifier: GPL-3.0-or-later

//! The addresses that version 0.1 gave to shows: `source_refs`, and `source_episodes`, which go
//! with them. "Wrong show?" moves and marks them, and nothing adds one
//! (docs/07-data-and-storage.md, Leftovers of version 0.1).

use moonreel_common::ids::{AnilistId, Mode};
use sqlx::{FromRow, SqliteConnection, SqliteExecutor};

use crate::{Database, StorageError};

/// A row of `source_refs`.
#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct StoredSource {
    #[sqlx(try_from = "u32")]
    pub anilist_id: AnilistId,
    pub provider: String,
    token: Option<String>,
    query: Option<String>,
    result_index: Option<u32>,
    /// The source's own title. Empty while it is not known.
    pub source_title: Option<String>,
    pub verified: bool,
    /// Chosen by the user.
    pub manual: bool,
    /// How well the titles agree, 0 to 1, when the ID is a guess. Without it an address that is
    /// not verified was looked up for a known ID, so the address may be wrong, not the ID.
    pub confidence: Option<f64>,
    /// The guess is tentative, so the page asks the user to look at it.
    pub needs_check: bool,
    /// Since when a guess or a choice of this ID stands for this address, else when the address
    /// was written.
    pub updated_at: i64,
}

impl StoredSource {
    /// Whether the ID comes from comparing titles, and nobody has confirmed it.
    pub fn is_guess(&self) -> bool {
        self.confidence.is_some() && !self.verified && !self.manual
    }

    /// What the source calls the show, or else what was searched for when it was found.
    pub fn title(&self) -> &str {
        let title = self.source_title.as_deref();
        let title = title.filter(|title| !title.is_empty());
        title.or(self.query.as_deref()).unwrap_or_default()
    }
}

const COLUMNS: &str = "anilist_id, provider, token, query, result_index, source_title, \
                       verified, manual, confidence, needs_check, updated_at";

impl Database {
    /// Gives a show the address of `source` as the user's choice, in place of what was known of the
    /// provider. The episode lists may be those of the old address, so they go.
    pub async fn choose_source(
        &self,
        id: AnilistId,
        source: &StoredSource,
    ) -> Result<(), StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        choose(&mut transaction, id, source, source.updated_at).await?;
        transaction.commit().await?;
        Ok(())
    }

    pub async fn source_of(
        &self,
        id: AnilistId,
        provider: &str,
    ) -> Result<Option<StoredSource>, StorageError> {
        Ok(source_of(self.reader(), id, provider).await?)
    }

    /// The address a show was given last, whatever its provider.
    pub async fn latest_source(&self, id: AnilistId) -> Result<Option<StoredSource>, StorageError> {
        let sql = format!(
            "SELECT {COLUMNS} FROM source_refs WHERE anilist_id = ? ORDER BY updated_at DESC LIMIT 1"
        );
        Ok(sqlx::query_as(sqlx::AssertSqlSafe(sql))
            .bind(id.0)
            .fetch_optional(self.reader())
            .await?)
    }
}

pub(crate) async fn source_of(
    executor: impl SqliteExecutor<'_>,
    id: AnilistId,
    provider: &str,
) -> Result<Option<StoredSource>, sqlx::Error> {
    let sql = format!("SELECT {COLUMNS} FROM source_refs WHERE anilist_id = ? AND provider = ?");
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(id.0)
        .bind(provider)
        .fetch_optional(executor)
        .await
}

/// Stores the address of `source` for `id` as the user's choice, which stands since `since`.
pub(crate) async fn choose(
    connection: &mut SqliteConnection,
    id: AnilistId,
    source: &StoredSource,
    since: i64,
) -> Result<(), sqlx::Error> {
    let kind = if source.token.is_some() {
        "bridge"
    } else {
        "fallback"
    };
    sqlx::query(
        // What an import has brought under the ID stays said, whatever the address is now.
        "INSERT OR REPLACE INTO source_refs (anilist_id, provider, kind, token, query,
           result_index, source_title, verified, manual, updated_at, imported)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1, ?,
           coalesce((SELECT imported FROM source_refs WHERE anilist_id = ? AND provider = ?), 0))",
    )
    .bind(id.0)
    .bind(&source.provider)
    .bind(kind)
    .bind(&source.token)
    .bind(&source.query)
    .bind(source.result_index)
    .bind(&source.source_title)
    // What the source said of another ID is no word for this one.
    .bind(source.verified && source.anilist_id == id)
    .bind(since)
    .bind(id.0)
    .bind(&source.provider)
    .execute(&mut *connection)
    .await?;
    delete_lists(connection, id, &source.provider).await
}

/// The address turned out to be another show's.
pub(crate) async fn forget(
    connection: &mut SqliteConnection,
    id: AnilistId,
    provider: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM source_refs WHERE anilist_id = ? AND provider = ?")
        .bind(id.0)
        .bind(provider)
        .execute(&mut *connection)
        .await?;
    delete_lists(connection, id, provider).await
}

async fn delete_lists(
    connection: &mut SqliteConnection,
    id: AnilistId,
    provider: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM source_episodes WHERE anilist_id = ? AND provider = ?")
        .bind(id.0)
        .bind(provider)
        .execute(connection)
        .await?;
    Ok(())
}

pub(crate) fn mode_name(mode: Option<Mode>) -> &'static str {
    match mode {
        None => "any",
        Some(Mode::Sub) => "sub",
        Some(Mode::Dub) => "dub",
    }
}

/// None for `any` and for no word at all.
pub(crate) fn mode_named(name: &str) -> Option<Mode> {
    match name {
        "sub" => Some(Mode::Sub),
        "dub" => Some(Mode::Dub),
        _ => None,
    }
}
