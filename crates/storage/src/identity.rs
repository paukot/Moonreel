// SPDX-License-Identifier: GPL-3.0-or-later

//! Moving what is known about a show to another AniList ID, after a wrong match
//! (docs/08-metadata-and-trackers.md, Matching a source result to AniList).

use moonreel_common::ids::{AnilistId, SourceShow};
use sqlx::{SqliteConnection, SqliteTransaction};

use crate::library::{self, LibraryRules, LibraryStatus, merged};
use crate::progress::merged_on_conflict;
use crate::sources::{self, StoredSource};
use crate::{Database, StorageError};

/// By whose word an address belongs to another AniList ID than it was stored for.
#[derive(Debug, Clone, Copy)]
pub enum Word<'a> {
    /// A resolve named the ID of this result, whose stored ID was a guess.
    Source(&'a SourceShow),
    User,
}

impl Database {
    /// Whether what was recorded under `id` would go along, were its show given to another
    /// entry now: asked before the user does that.
    pub async fn moves_along(&self, id: AnilistId) -> Result<bool, StorageError> {
        let Some(source) = self.latest_source(id).await? else {
            return Ok(false);
        };
        let mut connection = self.reader().acquire().await?;
        Ok(came_with_source(&mut connection, &source).await?)
    }

    /// Gives the address that `from` has at a provider to `to`, together with everything that
    /// was recorded because of it: all of that or nothing. False when nothing was done, because
    /// `from` has no such address any more. For the word of the source that means a guess that
    /// still leads to the result it speaks of.
    ///
    /// Whether the show is completed is judged by the episodes of `to`, so AniList's answer
    /// about it should be stored before.
    pub async fn move_show(
        &self,
        from: AnilistId,
        to: AnilistId,
        provider: &str,
        word: Word<'_>,
        rules: LibraryRules,
        now: i64,
    ) -> Result<bool, StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        let source = sources::source_of(&mut *transaction, from, provider).await?;
        let Some(source) = source.filter(|source| match word {
            Word::Source(show) => source.is_guess() && source.leads_to(&show.source_ref),
            Word::User => true,
        }) else {
            return Ok(false);
        };
        let goes_along = came_with_source(&mut transaction, &source).await?;
        // A date tells what came with an address. The old one would also claim what the new
        // show already had.
        let since = if goes_along && !has_anything(&mut transaction, to).await? {
            source.updated_at
        } else {
            now
        };
        if goes_along {
            rekey_show(&mut transaction, from, to, rules, now).await?;
        }
        // After the move, which does not settle an address.
        match word {
            Word::Source(show) => sources::remember_show(&mut transaction, to, show, now).await?,
            Word::User => sources::choose(&mut transaction, to, &source, since).await?,
        }
        if from != to {
            sources::forget(&mut transaction, from, provider).await?;
        }
        transaction.commit().await?;
        Ok(true)
    }
}

/// Says that an import has brought rows under `id`. It names the show by its AniList ID, so
/// they did not come with a guess, whatever their dates say.
pub(crate) async fn brought_by_import(
    connection: &mut SqliteConnection,
    id: AnilistId,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE source_refs SET imported = 1 WHERE anilist_id = ?")
        .bind(id.0)
        .execute(connection)
        .await?;
    Ok(())
}

/// Whether everything recorded under the ID of `source` came with this address, whose show was
/// guessed or chosen. Not so when the source has confirmed the ID, when another provider has an
/// address for it that is settled, when an import has brought rows under it, or when something
/// was recorded before the address was there: that was meant for this very show.
pub(crate) async fn came_with_source(
    connection: &mut SqliteConnection,
    source: &StoredSource,
) -> Result<bool, sqlx::Error> {
    if source.verified || !(source.manual || source.confidence.is_some()) {
        return Ok(false);
    }
    // A sitting counts from its end: one that went on when the address was chosen is of it.
    sqlx::query_scalar(
        "SELECT NOT EXISTS (SELECT 1 FROM source_refs
                            WHERE anilist_id = ?1
                              AND (imported OR (provider <> ?2 AND (verified OR manual))))
           AND NOT EXISTS (
             SELECT 1 FROM (
               SELECT created_at AS at FROM library_entries WHERE anilist_id = ?1
               UNION ALL SELECT updated_at FROM watch_progress WHERE anilist_id = ?1
               UNION ALL SELECT coalesce(ended_at, started_at) FROM history_events
                         WHERE anilist_id = ?1
               UNION ALL SELECT created_at FROM downloads WHERE anilist_id = ?1
               UNION ALL SELECT added_at FROM download_files WHERE anilist_id = ?1)
             WHERE at < ?3)",
    )
    .bind(source.anilist_id.0)
    .bind(&source.provider)
    .bind(source.updated_at)
    .fetch_one(connection)
    .await
}

/// Whether the show has an address or anything recorded of its own.
async fn has_anything(
    connection: &mut SqliteConnection,
    id: AnilistId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM source_refs WHERE anilist_id = ?1)
             OR EXISTS (SELECT 1 FROM library_entries WHERE anilist_id = ?1)
             OR EXISTS (SELECT 1 FROM watch_progress WHERE anilist_id = ?1)
             OR EXISTS (SELECT 1 FROM history_events WHERE anilist_id = ?1)
             OR EXISTS (SELECT 1 FROM downloads WHERE anilist_id = ?1)
             OR EXISTS (SELECT 1 FROM download_files WHERE anilist_id = ?1)",
    )
    .bind(id.0)
    .fetch_one(connection)
    .await
}

/// Moves everything recorded under `from` to `to`. Where both have a row the newest one wins,
/// and no watched mark, history row or note is lost.
///
/// Every table that belongs to a show by its AniList ID has its step here. `shows` and `images`
/// have none: they say what AniList says about an ID, which stays true.
pub(crate) async fn rekey_show(
    transaction: &mut SqliteTransaction<'_>,
    from: AnilistId,
    to: AnilistId,
    rules: LibraryRules,
    now: i64,
) -> Result<(), sqlx::Error> {
    if from == to {
        return Ok(());
    }
    move_progress(transaction, from, to).await?;
    move_by(
        transaction,
        &[
            "UPDATE history_events SET anilist_id = ?2 WHERE anilist_id = ?1",
            // Two jobs for one episode are the queue's to settle: one of them may be running.
            "UPDATE downloads SET anilist_id = ?2 WHERE anilist_id = ?1",
        ],
        from,
        to,
    )
    .await?;
    move_files(transaction, from, to).await?;
    move_sources(transaction, from, to).await?;
    // After the progress, which the count of episodes is taken from.
    move_entry(transaction, from, to, rules, now).await?;
    move_by(
        transaction,
        &[
            "INSERT INTO continue_hidden (anilist_id, hidden_at)
             SELECT ?2, hidden_at FROM continue_hidden WHERE anilist_id = ?1
             ON CONFLICT (anilist_id) DO UPDATE SET
               hidden_at = max(hidden_at, excluded.hidden_at)",
            "DELETE FROM continue_hidden WHERE anilist_id = ?1",
            "UPDATE local_groups SET anilist_id = ?2 WHERE anilist_id = ?1",
            "UPDATE local_files SET anilist_id = ?2 WHERE anilist_id = ?1",
            "UPDATE OR IGNORE tracker_links SET anilist_id = ?2 WHERE anilist_id = ?1",
            "DELETE FROM tracker_links WHERE anilist_id = ?1",
            "UPDATE OR IGNORE sync_conflicts SET anilist_id = ?2 WHERE anilist_id = ?1",
            "DELETE FROM sync_conflicts WHERE anilist_id = ?1",
        ],
        from,
        to,
    )
    .await
}

/// Runs statements that name the old ID `?1` and the new one `?2`.
async fn move_by(
    transaction: &mut SqliteTransaction<'_>,
    statements: &[&'static str],
    from: AnilistId,
    to: AnilistId,
) -> Result<(), sqlx::Error> {
    for sql in statements {
        sqlx::query(*sql)
            .bind(from.0)
            .bind(to.0)
            .execute(&mut **transaction)
            .await?;
    }
    Ok(())
}

/// The newest position wins. An episode watched under either ID is watched, since the first time.
async fn move_progress(
    transaction: &mut SqliteTransaction<'_>,
    from: AnilistId,
    to: AnilistId,
) -> Result<(), sqlx::Error> {
    move_by(
        transaction,
        &[
            concat!(
                "INSERT INTO watch_progress
                   (anilist_id, episode, episode_sort, position_s, duration_s, watched,
                    watched_at, mode, updated_at)
                 SELECT ?2, episode, episode_sort, position_s, duration_s, watched, watched_at,
                        mode, updated_at
                 FROM watch_progress WHERE anilist_id = ?1",
                merged_on_conflict!()
            ),
            "DELETE FROM watch_progress WHERE anilist_id = ?1",
        ],
        from,
        to,
    )
    .await
}

/// One file per episode and version stays: the one that is there, then the one that is whole, then
/// the newest. The other is only forgotten, no file is touched.
async fn move_files(
    transaction: &mut SqliteTransaction<'_>,
    from: AnilistId,
    to: AnilistId,
) -> Result<(), sqlx::Error> {
    move_by(
        transaction,
        &[
            "DELETE FROM download_files AS old WHERE anilist_id = ?1 AND EXISTS (
               SELECT 1 FROM download_files AS new
               WHERE new.anilist_id = ?2 AND new.episode = old.episode AND new.mode = old.mode
                 AND (NOT new.missing, new.found_seconds IS NULL, new.added_at)
                     >= (NOT old.missing, old.found_seconds IS NULL, old.added_at))",
            // Every file the old ID still has wins.
            "UPDATE OR REPLACE download_files SET anilist_id = ?2 WHERE anilist_id = ?1",
        ],
        from,
        to,
    )
    .await
}

/// One address per provider stays: the one the user chose, or else the newest. The episode
/// lists of a provider go with its address.
async fn move_sources(
    transaction: &mut SqliteTransaction<'_>,
    from: AnilistId,
    to: AnilistId,
) -> Result<(), sqlx::Error> {
    move_by(
        transaction,
        &[
            // The addresses of the old ID that lose, with their lists.
            "DELETE FROM source_refs AS old WHERE anilist_id = ?1 AND EXISTS (
               SELECT 1 FROM source_refs AS new
               WHERE new.anilist_id = ?2 AND new.provider = old.provider
                 AND (new.manual, new.updated_at) >= (old.manual, old.updated_at))",
            "DELETE FROM source_episodes AS list WHERE anilist_id = ?1
               AND EXISTS (SELECT 1 FROM source_refs
                           WHERE anilist_id = ?2 AND provider = list.provider)
               AND NOT EXISTS (SELECT 1 FROM source_refs
                               WHERE anilist_id = ?1 AND provider = list.provider)",
            // Every address the old ID still has wins.
            "DELETE FROM source_episodes WHERE anilist_id = ?2
               AND provider IN (SELECT provider FROM source_refs WHERE anilist_id = ?1)",
            "UPDATE OR REPLACE source_refs SET anilist_id = ?2 WHERE anilist_id = ?1",
            // Left are the lists that won and those of a provider without an address.
            "UPDATE OR IGNORE source_episodes SET anilist_id = ?2 WHERE anilist_id = ?1",
            "DELETE FROM source_episodes WHERE anilist_id = ?1",
        ],
        from,
        to,
    )
    .await
}

async fn move_entry(
    connection: &mut SqliteConnection,
    from: AnilistId,
    to: AnilistId,
    rules: LibraryRules,
    now: i64,
) -> Result<(), sqlx::Error> {
    let mut old = library::entry(connection, from).await?;
    let new = library::entry(connection, to).await?;
    let before = new.clone();
    let old_was_complete = match &old {
        Some(old) => library::is_complete(connection, from, old.progress).await? == Some(true),
        None => false,
    };
    let new_was_complete = match &new {
        Some(new) => library::is_complete(connection, to, new.progress).await? == Some(true),
        None => false,
    };
    // Completed by the episode count of the wrong show. One the user completed earlier than
    // that count is the user's word and stays.
    let mut completed_by_count = None;
    if let Some(old) = &mut old
        && old.status == LibraryStatus::Completed
        && old_was_complete
    {
        old.status = LibraryStatus::Watching;
        completed_by_count = Some(old.finished_on.take());
    }

    let mut entry = match (old, new) {
        (None, None) => return Ok(()),
        (Some(one), None) | (None, Some(one)) => one,
        (Some(old), Some(new)) => {
            // Watching an episode would not have changed these either.
            let is_settled = old.status == LibraryStatus::Watching
                && matches!(
                    new.status,
                    LibraryStatus::Completed | LibraryStatus::Dropped
                );
            let settled = is_settled.then_some(new.status);
            let mut one = if old.updated_at > new.updated_at {
                merged(old, new)
            } else {
                merged(new, old)
            };
            one.status = settled.unwrap_or(one.status);
            one
        }
    };
    entry.progress = library::counted_on(connection, to, entry.progress).await?;

    let is_complete = library::is_complete(connection, to, entry.progress).await?;
    let completes = match is_complete {
        // A show at its end that is `watching` all the same was put there by the user.
        Some(true) => {
            !new_was_complete
                && (completed_by_count.is_some() || (rules.auto_complete && !old_was_complete))
        }
        Some(false) => false,
        // Nothing to judge by, so what the old ID said stays.
        None => before.is_none() && completed_by_count.is_some(),
    };
    if completes && entry.status == LibraryStatus::Watching {
        entry.status = LibraryStatus::Completed;
        if entry.finished_on.is_none() {
            entry.finished_on = match completed_by_count.flatten() {
                Some(day) => Some(day),
                None => Some(last_day(connection, to, now).await?),
            };
        }
    }
    sqlx::query("DELETE FROM library_entries WHERE anilist_id = ?")
        .bind(from.0)
        .execute(&mut *connection)
        .await?;
    if before.as_ref() != Some(&entry) {
        library::put_entry(connection, to, &entry, now).await?;
    }
    Ok(())
}

/// The day the last episode was watched on. A count without marks has only today.
async fn last_day(
    connection: &mut SqliteConnection,
    id: AnilistId,
    now: i64,
) -> Result<String, sqlx::Error> {
    let last: Option<i64> = sqlx::query_scalar(
        "SELECT max(watched_at) FROM watch_progress WHERE anilist_id = ? AND watched = 1",
    )
    .bind(id.0)
    .fetch_one(&mut *connection)
    .await?;
    library::day_of(connection, last.unwrap_or(now)).await
}
