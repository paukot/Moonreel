// SPDX-License-Identifier: GPL-3.0-or-later

//! What the engine knows about shows at their source: `source_refs`, `source_episodes`,
//! `unmatched_shows` and the stubs in `shows` (docs/07-data-and-storage.md).

use moonreel_common::ids::{
    AnilistId, EpisodeNumber, LocalId, Mode, SourceRef, SourceRefKind, SourceShow,
};
use sqlx::{FromRow, SqliteConnection};

use crate::{Database, StorageError};

/// A row of `source_refs`. It can hold an address for each engine mode.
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
    /// Chosen by the user, so no search replaces it.
    pub manual: bool,
    /// How well the titles agree, 0 to 1, when the ID is a guess. Without it an address that is
    /// not verified was looked up for a known ID, so the address may be wrong, not the ID.
    pub confidence: Option<f64>,
    /// The guess is tentative, so the page asks the user to look at it.
    pub needs_check: bool,
    /// Since when a guess or a choice stands, else when the address was written.
    pub updated_at: i64,
}

/// An AniList ID that comes from comparing titles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guess {
    pub confidence: f64,
    /// Not the same as a low `confidence`: two titles can both be close.
    pub needs_check: bool,
}

impl StoredSource {
    /// A search result the user chose for a show.
    pub fn chosen(id: AnilistId, show: &SourceShow, now: i64) -> Self {
        let (token, address, title) = match &show.source_ref.kind {
            SourceRefKind::Bridge { token } => (Some(token.clone()), None, &show.title),
            SourceRefKind::Fallback {
                query,
                index,
                title,
            } => (None, Some((query.clone(), *index)), title),
        };
        let (query, result_index) = address.unzip();
        Self {
            anilist_id: id,
            provider: show.source_ref.provider.clone(),
            token,
            query,
            result_index,
            source_title: Some(title.clone()),
            verified: show.anilist_id == Some(id),
            manual: true,
            confidence: None,
            needs_check: false,
            updated_at: now,
        }
    }

    /// Whether the ID comes from comparing titles, so that a resolve may correct it.
    pub fn is_guess(&self) -> bool {
        self.confidence.is_some() && !self.verified && !self.manual
    }

    pub fn bridge(&self) -> Option<SourceRef> {
        let token = self.token.clone()?;
        Some(self.address(SourceRefKind::Bridge { token }))
    }

    pub fn fallback(&self) -> Option<SourceRef> {
        Some(self.address(SourceRefKind::Fallback {
            query: self.query.clone()?,
            index: self.result_index?,
            title: self.source_title.clone().unwrap_or_default(),
        }))
    }

    fn address(&self, kind: SourceRefKind) -> SourceRef {
        SourceRef {
            provider: self.provider.clone(),
            kind,
        }
    }
}

const COLUMNS: &str = "anilist_id, provider, token, query, result_index, source_title, \
                       verified, manual, confidence, needs_check, updated_at";

impl Database {
    /// Keeps the shows of a search that have an AniList ID: a stub in `shows`, which never
    /// replaces a row that AniList has filled, and the address, unless the user chose another.
    pub async fn remember_shows(&self, shows: &[SourceShow], now: i64) -> Result<(), StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        for show in shows {
            let Some(id) = show.anilist_id else { continue };
            sqlx::query(
                "INSERT INTO shows (anilist_id, mal_id, title_romaji) VALUES (?, ?, ?)
                 ON CONFLICT (anilist_id) DO UPDATE SET
                   title_romaji = excluded.title_romaji,
                   mal_id = coalesce(excluded.mal_id, shows.mal_id)
                 WHERE shows.fetched_at = 0",
            )
            .bind(id.0)
            .bind(show.mal_id.map(|id| id.0))
            .bind(&show.title)
            .execute(&mut *transaction)
            .await?;
            // The source itself gave the ID.
            put_source(&mut transaction, id, show, true, false, now).await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    /// Keeps the address of a show whose ID was guessed from its title. It replaces no address
    /// that the source confirmed or the user chose. Whether it was stored.
    pub async fn remember_guess(
        &self,
        id: AnilistId,
        show: &SourceShow,
        guess: Guess,
        now: i64,
    ) -> Result<bool, StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        let settled: Option<bool> = sqlx::query_scalar(
            "SELECT manual OR verified FROM source_refs WHERE anilist_id = ? AND provider = ?",
        )
        .bind(id.0)
        .bind(&show.source_ref.provider)
        .fetch_optional(&mut *transaction)
        .await?;
        if settled == Some(true) {
            return Ok(false);
        }
        put_source(&mut transaction, id, show, false, false, now).await?;
        sqlx::query(
            "UPDATE source_refs SET confidence = ?, needs_check = ?
             WHERE anilist_id = ? AND provider = ?",
        )
        .bind(guess.confidence)
        .bind(guess.needs_check)
        .bind(id.0)
        .bind(&show.source_ref.provider)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(true)
    }

    /// Gives a show a new address, also where the user chose the old one: it is the same show,
    /// found again.
    pub async fn replace_source(
        &self,
        id: AnilistId,
        show: &SourceShow,
        now: i64,
    ) -> Result<(), StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        let verified = show.anilist_id == Some(id);
        put_source(&mut transaction, id, show, verified, true, now).await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Gives a show the addresses of `source` as the user's choice, in place of what was known of
    /// the provider. The episode lists may be those of the old address, so they go.
    pub async fn choose_source(
        &self,
        id: AnilistId,
        source: &StoredSource,
    ) -> Result<(), StorageError> {
        let kind = if source.token.is_some() {
            "bridge"
        } else {
            "fallback"
        };
        let mut transaction = self.writer()?.begin().await?;
        sqlx::query(
            "INSERT OR REPLACE INTO source_refs (anilist_id, provider, kind, token, query,
               result_index, source_title, verified, manual, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1, ?)",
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
        .bind(source.updated_at)
        .execute(&mut *transaction)
        .await?;
        delete_lists(&mut transaction, id, &source.provider).await?;
        transaction.commit().await?;
        Ok(())
    }

    /// The address turned out to be another show's.
    pub async fn forget_source(&self, id: AnilistId, provider: &str) -> Result<(), StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        sqlx::query("DELETE FROM source_refs WHERE anilist_id = ? AND provider = ?")
            .bind(id.0)
            .bind(provider)
            .execute(&mut *transaction)
            .await?;
        delete_lists(&mut transaction, id, provider).await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Whether everything recorded under `id` came with this provider's address, whose show was
    /// guessed or chosen. Not so when the source has confirmed the ID, or when something was
    /// recorded before the address was there: that was meant for this very show.
    pub async fn came_with_source(
        &self,
        id: AnilistId,
        provider: &str,
    ) -> Result<bool, StorageError> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM source_refs
                            WHERE anilist_id = ?1 AND provider = ?2 AND NOT verified
                              AND (manual OR confidence IS NOT NULL))
               AND NOT EXISTS (SELECT 1 FROM source_refs
                               WHERE anilist_id = ?1 AND provider <> ?2 AND (verified OR manual))
               AND NOT EXISTS (
                 SELECT 1 FROM (
                   SELECT created_at AS at FROM library_entries WHERE anilist_id = ?1
                   UNION ALL SELECT updated_at FROM watch_progress WHERE anilist_id = ?1
                   UNION ALL SELECT started_at FROM history_events WHERE anilist_id = ?1)
                 WHERE at < (SELECT updated_at FROM source_refs
                             WHERE anilist_id = ?1 AND provider = ?2))",
        )
        .bind(id.0)
        .bind(provider)
        .fetch_one(self.reader())
        .await?)
    }

    /// A resolve has shown that the address belongs to this show.
    pub async fn confirm_source(
        &self,
        id: AnilistId,
        provider: &str,
        title: Option<&str>,
        now: i64,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "UPDATE source_refs
             SET verified = 1, confidence = NULL, needs_check = 0,
                 source_title = coalesce(?, source_title), updated_at = ?
             WHERE anilist_id = ? AND provider = ?",
        )
        .bind(title)
        .bind(now)
        .bind(id.0)
        .bind(provider)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    /// The fallback address leads to something else by now. The title stays: it is what the
    /// show is searched by.
    pub async fn forget_fallback_source(
        &self,
        id: AnilistId,
        provider: &str,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "UPDATE source_refs SET query = NULL, result_index = NULL
             WHERE anilist_id = ? AND provider = ?",
        )
        .bind(id.0)
        .bind(provider)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    pub async fn source_of(
        &self,
        id: AnilistId,
        provider: &str,
    ) -> Result<Option<StoredSource>, StorageError> {
        let sql =
            format!("SELECT {COLUMNS} FROM source_refs WHERE anilist_id = ? AND provider = ?");
        Ok(sqlx::query_as(sqlx::AssertSqlSafe(sql))
            .bind(id.0)
            .bind(provider)
            .fetch_optional(self.reader())
            .await?)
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

    /// The show an address belongs to.
    pub async fn source_by_address(
        &self,
        address: &SourceRef,
    ) -> Result<Option<StoredSource>, StorageError> {
        let select = |condition: &str| {
            // Later results can have taken the same place, so the newest row counts.
            sqlx::AssertSqlSafe(format!(
                "SELECT {COLUMNS} FROM source_refs WHERE provider = ? AND {condition}
                 ORDER BY updated_at DESC LIMIT 1"
            ))
        };
        let query = match &address.kind {
            SourceRefKind::Bridge { token } => sqlx::query_as(select("token = ?"))
                .bind(&address.provider)
                .bind(token),
            SourceRefKind::Fallback {
                query,
                index,
                title,
            } => sqlx::query_as(select(
                "query = ? AND result_index = ? AND ? IN ('', source_title)",
            ))
            .bind(&address.provider)
            .bind(query)
            .bind(index)
            .bind(title),
        };
        Ok(query.fetch_optional(self.reader()).await?)
    }

    /// The title a show is searched by when its source has given none.
    pub async fn show_title(&self, id: AnilistId) -> Result<Option<String>, StorageError> {
        let title: Option<Option<String>> =
            sqlx::query_scalar("SELECT title_romaji FROM shows WHERE anilist_id = ?")
                .bind(id.0)
                .fetch_optional(self.reader())
                .await?;
        Ok(title.flatten())
    }

    /// Gives every fallback result without an AniList ID its local ID, in the same order. The
    /// same result of the same search keeps the one it had.
    pub async fn remember_unmatched(
        &self,
        addresses: &[SourceRef],
        now: i64,
    ) -> Result<Vec<LocalId>, StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        let mut ids = Vec::with_capacity(addresses.len());
        for address in addresses {
            let SourceRefKind::Fallback {
                query,
                index,
                title,
            } = &address.kind
            else {
                continue;
            };
            let known: Option<i64> = sqlx::query_scalar(
                "UPDATE unmatched_shows SET created_at = ?
                 WHERE provider = ? AND query = ? AND result_index = ? AND source_title = ?
                 RETURNING local_id",
            )
            .bind(now)
            .bind(&address.provider)
            .bind(query)
            .bind(index)
            .bind(title)
            .fetch_optional(&mut *transaction)
            .await?;
            let id = match known {
                Some(id) => id,
                None => {
                    sqlx::query_scalar(
                        "INSERT INTO unmatched_shows
                           (provider, query, result_index, source_title, created_at)
                         VALUES (?, ?, ?, ?, ?) RETURNING local_id",
                    )
                    .bind(&address.provider)
                    .bind(query)
                    .bind(index)
                    .bind(title)
                    .bind(now)
                    .fetch_one(&mut *transaction)
                    .await?
                }
            };
            ids.push(LocalId(id));
        }
        transaction.commit().await?;
        Ok(ids)
    }

    pub async fn unmatched_show(&self, id: LocalId) -> Result<Option<SourceRef>, StorageError> {
        let row: Option<(String, String, u32, String)> = sqlx::query_as(
            "SELECT provider, query, result_index, source_title FROM unmatched_shows
             WHERE local_id = ?",
        )
        .bind(id.0)
        .fetch_optional(self.reader())
        .await?;
        Ok(row.map(|(provider, query, index, title)| SourceRef {
            provider,
            kind: SourceRefKind::Fallback {
                query,
                index,
                title,
            },
        }))
    }

    /// The show of an unmatched result was found at another place.
    pub async fn move_unmatched(
        &self,
        old: &SourceRef,
        new: &SourceRef,
        now: i64,
    ) -> Result<(), StorageError> {
        let (
            SourceRefKind::Fallback {
                query: old_query,
                index: old_index,
                title: old_title,
            },
            SourceRefKind::Fallback {
                query,
                index,
                title,
            },
        ) = (&old.kind, &new.kind)
        else {
            return Ok(());
        };
        sqlx::query(
            "UPDATE unmatched_shows
             SET provider = ?, query = ?, result_index = ?, source_title = ?, created_at = ?
             WHERE provider = ? AND query = ? AND result_index = ? AND source_title = ?",
        )
        .bind(&new.provider)
        .bind(query)
        .bind(index)
        .bind(title)
        .bind(now)
        .bind(&old.provider)
        .bind(old_query)
        .bind(old_index)
        .bind(old_title)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    /// The show at this address has an AniList ID now. Several local IDs can lead to one.
    pub async fn delete_unmatched(&self, address: &SourceRef) -> Result<(), StorageError> {
        let SourceRefKind::Fallback {
            query,
            index,
            title,
        } = &address.kind
        else {
            return Ok(());
        };
        sqlx::query(
            "DELETE FROM unmatched_shows
             WHERE provider = ? AND query = ? AND result_index = ? AND source_title = ?",
        )
        .bind(&address.provider)
        .bind(query)
        .bind(index)
        .bind(title)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    /// Removes the rows that no search has given since `time`.
    pub async fn delete_unmatched_before(&self, time: i64) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM unmatched_shows WHERE created_at < ?")
            .bind(time)
            .execute(self.writer()?)
            .await?;
        Ok(())
    }

    /// The stored list and when it was fetched: 0 when it is of another pack. `mode` is None where sub and dub have the same.
    pub async fn source_episodes(
        &self,
        id: AnilistId,
        provider: &str,
        mode: Option<Mode>,
    ) -> Result<Option<(Vec<EpisodeNumber>, i64)>, StorageError> {
        let row: Option<(String, i64)> = sqlx::query_as(
            "SELECT episodes, fetched_at FROM source_episodes
             WHERE anilist_id = ? AND provider = ? AND mode = ?",
        )
        .bind(id.0)
        .bind(provider)
        .bind(mode_name(mode))
        .fetch_optional(self.reader())
        .await?;
        // A list that cannot be read is fetched again.
        Ok(row.and_then(|(text, at)| Some((serde_json::from_str(&text).ok()?, at))))
    }

    pub async fn put_source_episodes(
        &self,
        id: AnilistId,
        provider: &str,
        mode: Option<Mode>,
        episodes: &[EpisodeNumber],
        now: i64,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO source_episodes (anilist_id, provider, mode, episodes, fetched_at)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT (anilist_id, provider, mode) DO UPDATE SET
               episodes = excluded.episodes, fetched_at = excluded.fetched_at",
        )
        .bind(id.0)
        .bind(provider)
        .bind(mode_name(mode))
        .bind(serde_json::json!(episodes).to_string())
        .bind(now)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    /// For lists that turned out to be wrong.
    pub async fn delete_source_episodes(
        &self,
        id: AnilistId,
        provider: &str,
    ) -> Result<(), StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        delete_lists(&mut transaction, id, provider).await?;
        transaction.commit().await?;
        Ok(())
    }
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

/// Writes one address and keeps the one of the other engine mode.
async fn put_source(
    connection: &mut SqliteConnection,
    id: AnilistId,
    show: &SourceShow,
    verified: bool,
    replace_manual: bool,
    now: i64,
) -> Result<(), StorageError> {
    let (kind, token, query, index, title) = match &show.source_ref.kind {
        SourceRefKind::Bridge { token } => ("bridge", Some(token), None, None, &show.title),
        SourceRefKind::Fallback {
            query,
            index,
            title,
        } => ("fallback", None, Some(query), Some(*index), title),
    };
    sqlx::query(
        "INSERT INTO source_refs (anilist_id, provider, kind, token, query, result_index,
           source_title, verified, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT (anilist_id, provider) DO UPDATE SET
           kind = excluded.kind,
           token = coalesce(excluded.token, source_refs.token),
           query = coalesce(excluded.query, source_refs.query),
           result_index = coalesce(excluded.result_index, source_refs.result_index),
           source_title = excluded.source_title,
           verified = excluded.verified,
           confidence = CASE WHEN excluded.verified THEN NULL ELSE source_refs.confidence END,
           needs_check = CASE WHEN excluded.verified THEN 0 ELSE source_refs.needs_check END,
           updated_at = CASE WHEN NOT excluded.verified
                               AND (source_refs.manual OR source_refs.confidence IS NOT NULL)
                             THEN source_refs.updated_at ELSE excluded.updated_at END
         WHERE source_refs.manual = 0 OR ?",
    )
    .bind(id.0)
    .bind(&show.source_ref.provider)
    .bind(kind)
    .bind(token)
    .bind(query)
    .bind(index)
    .bind(title)
    .bind(verified)
    .bind(now)
    .bind(replace_manual)
    .execute(connection)
    .await?;
    Ok(())
}
