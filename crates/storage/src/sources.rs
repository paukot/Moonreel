// SPDX-License-Identifier: GPL-3.0-or-later

//! What the engine knows about shows at their source: `source_refs`, `source_episodes`,
//! `unmatched_shows` and the stubs in `shows` (docs/07-data-and-storage.md).

use moonreel_common::ids::{
    AnilistId, EpisodeNumber, LocalId, Mode, SourceRef, SourceRefKind, SourceShow,
};
use sqlx::{FromRow, SqliteConnection, SqliteExecutor};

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
    /// Since when a guess or a choice of this ID stands for this address, else when the address
    /// was written.
    pub updated_at: i64,
}

/// What became of a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuessOutcome {
    /// The show has an address that is settled.
    Refused,
    Kept,
    /// As `Kept`, but the show had another address, so what was known of its episodes is gone.
    Replaced,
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

    /// Whether the source or the user has said which show the address belongs to. Such an answer
    /// comes before every guess.
    pub fn is_settled(&self) -> bool {
        self.verified || self.manual
    }

    /// Whether the row holds this address. A title that is not known yet does not count.
    pub fn leads_to(&self, address: &SourceRef) -> bool {
        self.provider == address.provider
            && match &address.kind {
                SourceRefKind::Bridge { token } => self.token.as_ref() == Some(token),
                SourceRefKind::Fallback {
                    query,
                    index,
                    title,
                } => {
                    let known = self.source_title.as_deref().unwrap_or_default();
                    self.query.as_ref() == Some(query)
                        && self.result_index == Some(*index)
                        && (title.is_empty() || known.is_empty() || title == known)
                }
            }
    }

    /// The address for the engine mode that `address` is for.
    fn in_mode_of(&self, address: &SourceRef) -> Option<SourceRef> {
        match address.kind {
            SourceRefKind::Bridge { .. } => self.bridge(),
            SourceRefKind::Fallback { .. } => self.fallback(),
        }
    }

    /// What the source calls the show, or else what was searched for when it was found.
    pub fn title(&self) -> &str {
        let title = self.source_title.as_deref();
        let title = title.filter(|title| !title.is_empty());
        title.or(self.query.as_deref()).unwrap_or_default()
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

/// An address that does not hold the only title of its show.
const TITLE_NOT_NEEDED: &str = "(coalesce(source_title, '') = ''
    OR EXISTS (SELECT 1 FROM shows WHERE shows.anilist_id = source_refs.anilist_id
      AND '' <> coalesce(title_romaji, '') || coalesce(title_english, '')
        || coalesce(title_native, '')))";

const COLUMNS: &str = "anilist_id, provider, token, query, result_index, source_title, \
                       verified, manual, confidence, needs_check, updated_at";

impl Database {
    /// Keeps the shows of a search that have an AniList ID: a stub in `shows`, which never
    /// replaces a row that AniList has filled, and the address, unless the user chose another.
    pub async fn remember_shows(&self, shows: &[SourceShow], now: i64) -> Result<(), StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        for show in shows {
            if let Some(id) = show.anilist_id {
                remember_show(&mut transaction, id, show, now).await?;
            }
        }
        transaction.commit().await?;
        Ok(())
    }

    /// Keeps the address of a show whose ID was guessed from its title. It replaces no address
    /// that is settled.
    pub async fn remember_guess(
        &self,
        id: AnilistId,
        show: &SourceShow,
        guess: Guess,
        now: i64,
    ) -> Result<GuessOutcome, StorageError> {
        let provider = &show.source_ref.provider;
        let mut transaction = self.writer()?.begin().await?;
        let old = source_of(&mut *transaction, id, provider).await?;
        if old.as_ref().is_some_and(StoredSource::is_settled) {
            return Ok(GuessOutcome::Refused);
        }
        // Opening the result again is no new guess, so it keeps its date.
        let same = |old: &&StoredSource| old.leads_to(&show.source_ref);
        let since = old.as_ref().filter(same).filter(|old| old.is_guess());
        put_source(&mut transaction, id, show, false, false, now).await?;
        sqlx::query(
            "UPDATE source_refs SET confidence = ?, needs_check = ?, updated_at = ?
             WHERE anilist_id = ? AND provider = ?",
        )
        .bind(guess.confidence)
        .bind(guess.needs_check)
        .bind(since.map_or(now, |old| old.updated_at))
        .bind(id.0)
        .bind(provider)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(if old.as_ref().is_none_or(|old| same(&old)) {
            GuessOutcome::Kept
        } else {
            GuessOutcome::Replaced
        })
    }

    /// Gives a show a new address in place of `old`, also where the user chose that one: it is the
    /// same show, found again. False when nothing was done, because the show has got another
    /// address since the search for it began.
    pub async fn replace_source(
        &self,
        id: AnilistId,
        show: &SourceShow,
        old: Option<&SourceRef>,
        now: i64,
    ) -> Result<bool, StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        let row = source_of(&mut *transaction, id, &show.source_ref.provider).await?;
        let current = row.and_then(|row| row.in_mode_of(&show.source_ref));
        if current.is_some_and(|current| Some(&current) != old) {
            return Ok(false);
        }
        let verified = show.anilist_id == Some(id);
        put_source(&mut transaction, id, show, verified, true, now).await?;
        transaction.commit().await?;
        Ok(true)
    }

    /// Gives a show the addresses of `source` as the user's choice, in place of what was known of
    /// the provider. The episode lists may be those of the old address, so they go.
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

    /// A resolve has shown that this fallback address belongs to the show. It says nothing about
    /// an address the show has got since.
    pub async fn confirm_source(
        &self,
        id: AnilistId,
        address: &SourceRef,
        title: Option<&str>,
        now: i64,
    ) -> Result<(), StorageError> {
        let SourceRefKind::Fallback { query, index, .. } = &address.kind else {
            return Ok(());
        };
        sqlx::query(
            "UPDATE source_refs
             SET verified = 1, confidence = NULL, needs_check = 0,
                 source_title = coalesce(?, source_title), updated_at = ?
             WHERE anilist_id = ? AND provider = ? AND query = ? AND result_index = ?",
        )
        .bind(title)
        .bind(now)
        .bind(id.0)
        .bind(&address.provider)
        .bind(query)
        .bind(index)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    /// This fallback address leads to something else. The title stays, because the show is
    /// searched by it, unless it is `wrong_title`: that of the other show. An address the show has
    /// got since stays too.
    pub async fn forget_fallback_source(
        &self,
        id: AnilistId,
        address: &SourceRef,
        wrong_title: bool,
    ) -> Result<(), StorageError> {
        let SourceRefKind::Fallback { query, index, .. } = &address.kind else {
            return Ok(());
        };
        sqlx::query(
            "UPDATE source_refs SET query = NULL, result_index = NULL,
               source_title = CASE WHEN ? THEN NULL ELSE source_title END
             WHERE anilist_id = ? AND provider = ? AND query = ? AND result_index = ?",
        )
        .bind(wrong_title)
        .bind(id.0)
        .bind(&address.provider)
        .bind(query)
        .bind(index)
        .execute(self.writer()?)
        .await?;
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

    /// The show an address belongs to.
    pub async fn source_by_address(
        &self,
        address: &SourceRef,
    ) -> Result<Option<StoredSource>, StorageError> {
        let select = |condition: &str| {
            // The user's word comes before the source's, and both before a guess. Later results
            // can have taken the same place, so of equal rows the newest counts.
            sqlx::AssertSqlSafe(format!(
                "SELECT {COLUMNS} FROM source_refs WHERE provider = ? AND {condition}
                 ORDER BY manual DESC, verified DESC, updated_at DESC LIMIT 1"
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

    /// Forgets the addresses of shows at other providers. One stays while it holds the only
    /// title of its show.
    pub async fn delete_sources_of_others(&self, provider: &str) -> Result<(), StorageError> {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DELETE FROM source_refs WHERE provider <> ? AND {TITLE_NOT_NEEDED}"
        )))
        .bind(provider)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    /// The same for the addresses at one provider that is gone for good.
    pub async fn delete_sources_at(&self, provider: &str) -> Result<(), StorageError> {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DELETE FROM source_refs WHERE provider = ? AND {TITLE_NOT_NEEDED}"
        )))
        .bind(provider)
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

    /// The newest list of the show in this version, however old and of whatever provider.
    pub async fn last_known_episodes(
        &self,
        id: AnilistId,
        mode: Mode,
    ) -> Result<Vec<EpisodeNumber>, StorageError> {
        let list: Option<String> = sqlx::query_scalar(
            "SELECT episodes FROM source_episodes WHERE anilist_id = ? AND mode IN ('any', ?)
             ORDER BY fetched_at DESC LIMIT 1",
        )
        .bind(id.0)
        .bind(mode_name(Some(mode)))
        .fetch_optional(self.reader())
        .await?;
        Ok(list
            .and_then(|list| serde_json::from_str(&list).ok())
            .unwrap_or_default())
    }

    /// Keeps the list that was fetched at `address`. False when that is not, or no longer, where
    /// the show is.
    pub async fn put_source_episodes(
        &self,
        id: AnilistId,
        address: &SourceRef,
        mode: Option<Mode>,
        episodes: &[EpisodeNumber],
        now: i64,
    ) -> Result<bool, StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        let row = source_of(&mut *transaction, id, &address.provider).await?;
        if !row.is_some_and(|row| row.leads_to(address)) {
            return Ok(false);
        }
        sqlx::query(
            "INSERT INTO source_episodes (anilist_id, provider, mode, episodes, fetched_at)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT (anilist_id, provider, mode) DO UPDATE SET
               episodes = excluded.episodes, fetched_at = excluded.fetched_at",
        )
        .bind(id.0)
        .bind(&address.provider)
        .bind(mode_name(mode))
        .bind(serde_json::json!(episodes).to_string())
        .bind(now)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(true)
    }

    /// Every episode list, to be asked for again. The addresses of the shows stay.
    pub async fn delete_all_source_episodes(&self) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM source_episodes")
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

/// Keeps a show of which the source itself gave the ID.
pub(crate) async fn remember_show(
    connection: &mut SqliteConnection,
    id: AnilistId,
    show: &SourceShow,
    now: i64,
) -> Result<(), sqlx::Error> {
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
    .execute(&mut *connection)
    .await?;
    put_source(connection, id, show, true, false, now).await
}

/// Stores the addresses of `source` for `id` as the user's choice, which stands since `since`.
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

/// Writes one address and keeps the one of the other engine mode. The episode lists are those of
/// an address, so they go with one that may have been another show's.
async fn put_source(
    connection: &mut SqliteConnection,
    id: AnilistId,
    show: &SourceShow,
    verified: bool,
    replace_manual: bool,
    now: i64,
) -> Result<(), sqlx::Error> {
    let address = &show.source_ref;
    let old = source_of(&mut *connection, id, &address.provider).await?;
    if let Some(old) = old.filter(|old| replace_manual || !old.manual) {
        let had_one = old.in_mode_of(address).is_some();
        let unproven = !(old.verified && verified);
        if unproven && (had_one || old.is_guess()) && !old.leads_to(address) {
            delete_lists(&mut *connection, id, &address.provider).await?;
        }
    }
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
