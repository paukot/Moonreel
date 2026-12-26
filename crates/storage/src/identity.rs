// SPDX-License-Identifier: GPL-3.0-or-later

//! Moving what is known about a show to another AniList ID, after a wrong match
//! (docs/08-metadata-and-trackers.md, Matching a source result to AniList).

use moonreel_common::ids::AnilistId;
use sqlx::{SqliteConnection, SqliteTransaction};

use crate::library::{self, LibraryEntry};
use crate::{Database, StorageError};

impl Database {
    /// Moves everything recorded under `from` to `to`, all of it or nothing. Where both have a
    /// row the newest one wins, and no watched mark, history row or note is lost.
    ///
    /// Every table that belongs to a show by its AniList ID has its step here. `shows` and
    /// `images` have none: they say what AniList says about an ID, which stays true.
    pub async fn rekey_show(
        &self,
        from: AnilistId,
        to: AnilistId,
        now: i64,
    ) -> Result<(), StorageError> {
        if from == to {
            return Ok(());
        }
        let mut transaction = self.writer()?.begin().await?;
        move_progress(&mut transaction, from, to).await?;
        move_by(
            &mut transaction,
            &["UPDATE history_events SET anilist_id = ?2 WHERE anilist_id = ?1"],
            from,
            to,
        )
        .await?;
        move_sources(&mut transaction, from, to).await?;
        // After the progress, which the count of episodes is taken from.
        move_entry(&mut transaction, from, to, now).await?;
        move_by(
            &mut transaction,
            &[
                "INSERT INTO continue_hidden (anilist_id, hidden_at)
                 SELECT ?2, hidden_at FROM continue_hidden WHERE anilist_id = ?1
                 ON CONFLICT (anilist_id) DO UPDATE SET
                   hidden_at = max(hidden_at, excluded.hidden_at)",
                "DELETE FROM continue_hidden WHERE anilist_id = ?1",
            ],
            from,
            to,
        )
        .await?;
        transaction.commit().await?;
        Ok(())
    }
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
            "INSERT INTO watch_progress
               (anilist_id, episode, episode_sort, position_s, duration_s, watched, watched_at,
                mode, updated_at)
             SELECT ?2, episode, episode_sort, position_s, duration_s, watched, watched_at, mode,
                    updated_at
             FROM watch_progress WHERE anilist_id = ?1
             ON CONFLICT (anilist_id, episode) DO UPDATE SET
               position_s = CASE WHEN excluded.updated_at > updated_at
                                 THEN excluded.position_s ELSE position_s END,
               duration_s = CASE WHEN excluded.updated_at > updated_at
                                 THEN coalesce(excluded.duration_s, duration_s)
                                 ELSE coalesce(duration_s, excluded.duration_s) END,
               mode = CASE WHEN excluded.updated_at > updated_at
                           THEN coalesce(excluded.mode, mode)
                           ELSE coalesce(mode, excluded.mode) END,
               watched = max(watched, excluded.watched),
               watched_at = min(coalesce(watched_at, excluded.watched_at),
                                coalesce(excluded.watched_at, watched_at)),
               updated_at = max(updated_at, excluded.updated_at)",
            "DELETE FROM watch_progress WHERE anilist_id = ?1",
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
    now: i64,
) -> Result<(), sqlx::Error> {
    let old = library::entry(connection, from).await?;
    let new = library::entry(connection, to).await?;
    let before = new.clone();
    let mut entry = match (old, new) {
        (None, None) => return Ok(()),
        (Some(one), None) | (None, Some(one)) => one,
        (Some(old), Some(new)) if old.updated_at > new.updated_at => merged(old, new),
        (Some(old), Some(new)) => merged(new, old),
    };
    entry.progress = library::counted_on(connection, to, entry.progress).await?;
    sqlx::query("DELETE FROM library_entries WHERE anilist_id = ?")
        .bind(from.0)
        .execute(&mut *connection)
        .await?;
    if before.as_ref() != Some(&entry) {
        library::put_entry(connection, to, &entry, now).await?;
    }
    Ok(())
}

/// What the newest entry does not say comes from the other one.
fn merged(newest: LibraryEntry, other: LibraryEntry) -> LibraryEntry {
    LibraryEntry {
        status: newest.status,
        progress: newest.progress.max(other.progress),
        score: newest.score.or(other.score),
        // Text, but ISO dates sort like dates.
        started_on: match (newest.started_on, other.started_on) {
            (Some(one), Some(two)) => Some(one.min(two)),
            (one, two) => one.or(two),
        },
        finished_on: newest.finished_on.or(other.finished_on),
        rewatches: newest.rewatches.max(other.rewatches),
        notes: match (newest.notes, other.notes) {
            // Written by the user, so neither is thrown away.
            (Some(one), Some(two)) if one != two => Some(format!("{one}\n\n{two}")),
            (one, two) => one.or(two),
        },
        created_at: newest.created_at.min(other.created_at),
        updated_at: newest.updated_at,
    }
}
