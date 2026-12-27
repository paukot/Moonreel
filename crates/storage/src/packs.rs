// SPDX-License-Identifier: GPL-3.0-or-later

//! The tables `engine_packs`, `engine_manifest` and `engine_health`
//! (docs/07-data-and-storage.md).

use sqlx::{FromRow, SqliteConnection};

use crate::{Database, StorageError};

const HEALTH_ROWS_KEPT: i64 = 500;

/// A row of `engine_packs`, apart from its state.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct PackRow {
    pub id: String,
    pub ani_cli_version: String,
    pub ani_cli_sha256: String,
    pub provider: String,
    pub bridge_protocol: Option<u32>,
    pub bridge_sha256: Option<String>,
    pub origin: String,
    pub fallback_only: bool,
    /// None without a bridge.
    pub mode_scope: Option<String>,
    pub installed_at: i64,
}

/// A pack with what became of it.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct StoredPack {
    #[sqlx(flatten)]
    pub pack: PackRow,
    pub state: String,
    /// Rises with each change of the active pack. None: never active.
    pub activated_at: Option<i64>,
    /// "passed", "failed" or "unclear".
    pub test_result: Option<String>,
    pub tested_at: Option<i64>,
    /// Of an untested pack: the release time of the newest listed pack when the user accepted
    /// this one.
    pub accepted_after: Option<i64>,
}

impl StoredPack {
    pub fn is_active(&self) -> bool {
        self.state == "active"
    }
}

/// The signed list that was accepted last.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct ManifestRow {
    /// The signature, an empty line and the JSON.
    pub signed: Vec<u8>,
    pub sequence: i64,
    /// "current" or "spare".
    pub signed_by: String,
    pub accepted_at: i64,
}

/// A row of `engine_health`.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct HealthRow {
    pub at: i64,
    pub op: String,
    pub pack_id: String,
    pub mode: String,
    /// "ok" or an error code.
    pub outcome: String,
    pub show_key: Option<String>,
    pub duration_ms: i64,
}

impl Database {
    pub async fn active_pack(&self) -> Result<Option<PackRow>, StorageError> {
        Ok(
            sqlx::query_as("SELECT * FROM engine_packs WHERE state = 'active'")
                .fetch_optional(self.reader())
                .await?,
        )
    }

    pub async fn pack(&self, id: &str) -> Result<Option<PackRow>, StorageError> {
        Ok(sqlx::query_as("SELECT * FROM engine_packs WHERE id = ?")
            .bind(id)
            .fetch_optional(self.reader())
            .await?)
    }

    pub async fn packs(&self) -> Result<Vec<StoredPack>, StorageError> {
        Ok(sqlx::query_as("SELECT * FROM engine_packs ORDER BY id")
            .fetch_all(self.reader())
            .await?)
    }

    /// Writes the row of a pack that was just installed. What is known about these files stays;
    /// with other files under the same ID nothing is known.
    pub async fn add_pack(&self, pack: &PackRow) -> Result<(), StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        insert_pack(&mut transaction, pack).await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Writes the row that says that the user takes an untested script: with it the engine may run
    /// it. `after` is the release time of the newest pack the user could have had instead.
    pub async fn accept_pack(&self, pack: &PackRow, after: i64) -> Result<(), StorageError> {
        // Together: without its time, no checked pack released later would replace it.
        let mut transaction = self.writer()?.begin().await?;
        insert_pack(&mut transaction, pack).await?;
        sqlx::query("UPDATE engine_packs SET accepted_after = ? WHERE id = ?")
            .bind(after)
            .bind(&pack.id)
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        Ok(())
    }

    pub async fn delete_pack(&self, id: &str) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM engine_packs WHERE id = ?")
            .bind(id)
            .execute(self.writer()?)
            .await?;
        Ok(())
    }

    /// Fails for a pack without a row: a result that is lost would be asked for again.
    pub async fn set_pack_test(&self, id: &str, result: &str, at: i64) -> Result<(), StorageError> {
        let changed =
            sqlx::query("UPDATE engine_packs SET test_result = ?, tested_at = ? WHERE id = ?")
                .bind(result)
                .bind(at)
                .bind(id)
                .execute(self.writer()?)
                .await?;
        if changed.rows_affected() == 0 {
            return Err(StorageError::UnknownPack { id: id.into() });
        }
        Ok(())
    }

    /// Whether the pack gave a stream at or after this time.
    pub async fn pack_worked_since(&self, id: &str, time: i64) -> Result<bool, StorageError> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM engine_health
               WHERE pack_id = ? AND op = 'resolve' AND outcome = 'ok' AND at >= ?)",
        )
        .bind(id)
        .bind(time)
        .fetch_one(self.reader())
        .await?)
    }

    pub async fn engine_manifest(&self) -> Result<Option<ManifestRow>, StorageError> {
        Ok(sqlx::query_as("SELECT * FROM engine_manifest")
            .fetch_optional(self.reader())
            .await?)
    }

    pub async fn put_engine_manifest(&self, row: &ManifestRow) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT OR REPLACE INTO engine_manifest
               (only_row, signed, sequence, signed_by, accepted_at)
             VALUES (1, ?, ?, ?, ?)",
        )
        .bind(&row.signed)
        .bind(row.sequence)
        .bind(&row.signed_by)
        .bind(row.accepted_at)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    /// Writes the row and makes this the one active pack. The first installation time stays,
    /// and so does the fallback-only mark as long as both files are the same; the result says
    /// whether the pack has it. Another pack may list other episodes, so with a change every
    /// stored list counts as old.
    pub async fn activate_pack(&self, pack: &PackRow) -> Result<bool, StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        sqlx::query(
            "UPDATE source_episodes SET fetched_at = 0 WHERE NOT EXISTS (
               SELECT 1 FROM engine_packs WHERE state = 'active' AND id = ?
                 AND ani_cli_sha256 = ? AND bridge_sha256 IS ?)",
        )
        .bind(&pack.id)
        .bind(&pack.ani_cli_sha256)
        .bind(&pack.bridge_sha256)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "UPDATE engine_packs SET state = 'installed' WHERE state = 'active' AND id <> ?",
        )
        .bind(&pack.id)
        .execute(&mut *transaction)
        .await?;
        let fallback_only = sqlx::query_scalar(
            "INSERT INTO engine_packs (id, ani_cli_version, ani_cli_sha256, provider,
               bridge_protocol, bridge_sha256, origin, state, fallback_only, mode_scope,
               installed_at, activated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, 'active', ?, ?, ?,
               -- An order, also after the clock was set back.
               max(?, (SELECT coalesce(max(activated_at), 0) + 1 FROM engine_packs)))
             ON CONFLICT (id) DO UPDATE SET
               ani_cli_version = excluded.ani_cli_version,
               ani_cli_sha256 = excluded.ani_cli_sha256,
               provider = excluded.provider,
               bridge_protocol = excluded.bridge_protocol,
               bridge_sha256 = excluded.bridge_sha256,
               origin = excluded.origin,
               state = excluded.state,
               activated_at = iif(engine_packs.state = 'active', engine_packs.activated_at,
                 excluded.activated_at),
               fallback_only = excluded.fallback_only OR (engine_packs.fallback_only
                 AND engine_packs.ani_cli_sha256 = excluded.ani_cli_sha256
                 AND engine_packs.bridge_sha256 IS excluded.bridge_sha256),
               mode_scope = excluded.mode_scope
             RETURNING fallback_only",
        )
        .bind(&pack.id)
        .bind(&pack.ani_cli_version)
        .bind(&pack.ani_cli_sha256)
        .bind(&pack.provider)
        .bind(pack.bridge_protocol)
        .bind(&pack.bridge_sha256)
        .bind(&pack.origin)
        .bind(pack.fallback_only)
        .bind(&pack.mode_scope)
        .bind(pack.installed_at)
        .bind(pack.installed_at)
        .fetch_one(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(fallback_only)
    }

    pub async fn mark_fallback_only(&self, id: &str) -> Result<(), StorageError> {
        sqlx::query("UPDATE engine_packs SET fallback_only = 1 WHERE id = ?")
            .bind(id)
            .execute(self.writer()?)
            .await?;
        Ok(())
    }

    /// Forgets the bundled packs of other builds.
    pub async fn delete_bundled_packs_except(&self, id: &str) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM engine_packs WHERE origin = 'bundled' AND id <> ?")
            .bind(id)
            .execute(self.writer()?)
            .await?;
        Ok(())
    }

    /// The SHA-256 of every script the user accepted through the escape hatch. Such a row is
    /// written when the user confirms, and by nothing else.
    pub async fn accepted_scripts(&self) -> Result<Vec<String>, StorageError> {
        Ok(sqlx::query_scalar(
            "SELECT ani_cli_sha256 FROM engine_packs
             WHERE origin = 'untested' AND state <> 'revoked'",
        )
        .fetch_all(self.reader())
        .await?)
    }

    /// Adds a row and trims the log to its newest rows.
    pub async fn add_health(&self, row: &HealthRow) -> Result<(), StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        sqlx::query(
            "INSERT INTO engine_health (at, op, pack_id, mode, outcome, show_key, duration_ms)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(row.at)
        .bind(&row.op)
        .bind(&row.pack_id)
        .bind(&row.mode)
        .bind(&row.outcome)
        .bind(&row.show_key)
        .bind(row.duration_ms)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "DELETE FROM engine_health WHERE id NOT IN
               (SELECT id FROM engine_health ORDER BY id DESC LIMIT ?)",
        )
        .bind(HEALTH_ROWS_KEPT)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(())
    }

    /// The newest row of a pack.
    pub async fn last_health(&self, pack: &str) -> Result<Option<HealthRow>, StorageError> {
        Ok(
            sqlx::query_as(
                "SELECT * FROM engine_health WHERE pack_id = ? ORDER BY id DESC LIMIT 1",
            )
            .bind(pack)
            .fetch_optional(self.reader())
            .await?,
        )
    }

    /// Newest first.
    pub async fn health(&self, limit: u32) -> Result<Vec<HealthRow>, StorageError> {
        Ok(
            sqlx::query_as("SELECT * FROM engine_health ORDER BY id DESC LIMIT ?")
                .bind(limit)
                .fetch_all(self.reader())
                .await?,
        )
    }
}

async fn insert_pack(
    connection: &mut SqliteConnection,
    pack: &PackRow,
) -> Result<(), StorageError> {
    sqlx::query(
        "DELETE FROM engine_packs WHERE id = ?
               AND (ani_cli_sha256 <> ? OR bridge_sha256 IS NOT ?)",
    )
    .bind(&pack.id)
    .bind(&pack.ani_cli_sha256)
    .bind(&pack.bridge_sha256)
    .execute(&mut *connection)
    .await?;
    sqlx::query(
        "INSERT INTO engine_packs (id, ani_cli_version, ani_cli_sha256, provider,
               bridge_protocol, bridge_sha256, origin, state, fallback_only, mode_scope,
               installed_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, 'installed', ?, ?, ?)
             ON CONFLICT (id) DO UPDATE SET origin = excluded.origin",
    )
    .bind(&pack.id)
    .bind(&pack.ani_cli_version)
    .bind(&pack.ani_cli_sha256)
    .bind(&pack.provider)
    .bind(pack.bridge_protocol)
    .bind(&pack.bridge_sha256)
    .bind(&pack.origin)
    .bind(pack.fallback_only)
    .bind(&pack.mode_scope)
    .bind(pack.installed_at)
    .execute(&mut *connection)
    .await?;
    Ok(())
}
