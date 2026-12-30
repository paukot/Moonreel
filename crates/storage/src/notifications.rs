// SPDX-License-Identifier: GPL-3.0-or-later

//! What happened while the user was elsewhere (docs/08-metadata-and-trackers.md,
//! Notifications).

use moonreel_common::ids::AnilistId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::shows::not_flagged;
use crate::{Database, StorageError, TrackerAccountStatus, TrackerKind};

const DAY_S: i64 = 24 * 60 * 60;
/// Older ones go, and of the others the oldest where there are too many.
const KEPT_FOR_S: i64 = 90 * DAY_S;
const MOST_KEPT: u32 = 200;
/// How long before a sign-in runs out it is told of.
const SAID_BEFORE_S: i64 = 14 * DAY_S;
/// New files of more shows than these are told of in one line.
const MOST_SHOWS: usize = 5;

/// What a notification says. The page has the words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Notice {
    Aired {
        episode: u32,
    },
    /// Of its show, or of several.
    NewFiles {
        count: u32,
    },
    SyncConflict {
        tracker: TrackerKind,
    },
    /// The tracker takes the sign-in no longer.
    SignInEnded {
        tracker: TrackerKind,
    },
    /// The sign-in runs out soon, and only the user can renew it.
    SignInEnds {
        tracker: TrackerKind,
        #[ts(type = "number")]
        at: i64,
    },
    AppUpdate {
        version: String,
    },
}

impl Notice {
    /// Its kind, and what makes two of that kind the same.
    fn identity(&self, show: Option<AnilistId>, now: i64) -> (&'static str, String) {
        let show = show.map_or_else(String::new, |id| id.0.to_string());
        match self {
            Self::Aired { episode } => ("aired", format!("{show}:{episode}")),
            Self::NewFiles { .. } => ("new_files", format!("{show}:{now}")),
            Self::SyncConflict { tracker } => {
                ("sync_conflict", format!("{}:{show}", tracker.as_str()))
            }
            Self::SignInEnded { tracker } => ("sign_in_ended", tracker.as_str().into()),
            Self::SignInEnds { tracker, at } => {
                ("sign_in_ends", format!("{}:{at}", tracker.as_str()))
            }
            Self::AppUpdate { version } => ("app_update", version.clone()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredNotification {
    pub id: i64,
    pub notice: Notice,
    pub anilist_id: Option<AnilistId>,
    pub created_at: i64,
    pub read: bool,
}

impl Database {
    /// Whether it was not told of before.
    pub async fn notify(
        &self,
        notice: &Notice,
        show: Option<AnilistId>,
        now: i64,
    ) -> Result<bool, StorageError> {
        let (kind, subject) = notice.identity(show, now);
        let mut transaction = self.writer()?.begin().await?;
        let added = sqlx::query(
            "INSERT INTO notifications (kind, subject, anilist_id, notice, created_at)
             VALUES (?, ?, ?, ?, ?) ON CONFLICT (kind, subject) DO NOTHING",
        )
        .bind(kind)
        .bind(subject)
        .bind(show.map(|id| id.0))
        .bind(serde_json::json!(notice).to_string())
        .bind(now)
        .execute(&mut *transaction)
        .await?
        .rows_affected();
        if added > 0 {
            sqlx::query(
                "DELETE FROM notifications WHERE created_at < ?
                 OR id NOT IN (SELECT id FROM notifications ORDER BY id DESC LIMIT ?)",
            )
            .bind(now - KEPT_FOR_S)
            .bind(MOST_KEPT)
            .execute(&mut *transaction)
            .await?;
        }
        transaction.commit().await?;
        Ok(added > 0)
    }

    /// Tells of the files that a scan has added since then: by show, or in one line where they
    /// are of many. The first files of all are no news. Whether there were any.
    pub async fn notify_new_files(&self, since: i64, now: i64) -> Result<bool, StorageError> {
        let found: Vec<(Option<u32>, u32)> = sqlx::query_as(
            "SELECT anilist_id, count(*) FROM local_files
             WHERE added_at >= ?1 AND NOT missing AND kind <> 'extra'
               AND EXISTS (SELECT 1 FROM local_files WHERE added_at < ?1)
             GROUP BY anilist_id ORDER BY anilist_id",
        )
        .bind(since)
        .fetch_all(self.reader())
        .await?;
        let told = if found.len() > MOST_SHOWS {
            vec![(None, found.iter().map(|(_, count)| count).sum())]
        } else {
            found
        };
        for (show, count) in &told {
            let notice = Notice::NewFiles { count: *count };
            self.notify(&notice, show.map(AnilistId), now).await?;
        }
        Ok(!told.is_empty())
    }

    /// Tells of the conflicts and the ended sign-ins there are, and takes away those that are
    /// over. Whether that changed anything.
    pub async fn notify_of_trackers(&self, now: i64) -> Result<bool, StorageError> {
        let settled = sqlx::query(
            "DELETE FROM notifications WHERE
               (kind = 'sync_conflict' AND subject NOT IN
                 (SELECT tracker || ':' || anilist_id FROM sync_conflicts))
               OR (kind = 'sign_in_ended' AND subject NOT IN
                 (SELECT tracker FROM tracker_accounts WHERE status <> 'connected'))
               OR (kind = 'sign_in_ends' AND subject NOT IN
                 (SELECT tracker || ':' || signed_in_until FROM tracker_accounts
                  WHERE status = 'connected' AND signed_in_until IS NOT NULL))",
        )
        .execute(self.writer()?)
        .await?;
        let mut changed = settled.rows_affected() > 0;
        for account in self.tracker_accounts_list().await? {
            if account.status != TrackerAccountStatus::Connected {
                let tracker = account.tracker;
                let notice = Notice::SignInEnded { tracker };
                changed |= self.notify(&notice, None, now).await?;
            } else if let Some(at) = account
                .signed_in_until
                .filter(|at| at - now < SAID_BEFORE_S)
            {
                let tracker = account.tracker;
                let notice = Notice::SignInEnds { tracker, at };
                changed |= self.notify(&notice, None, now).await?;
            }
        }
        for conflict in self.sync_conflicts_list().await? {
            let tracker = conflict.tracker;
            let notice = Notice::SyncConflict { tracker };
            changed |= self.notify(&notice, Some(conflict.anilist_id), now).await?;
        }
        Ok(changed)
    }

    /// Takes away what is said of new versions, but for `offered`. Whether there was any.
    pub async fn forget_updates_but(&self, offered: Option<&str>) -> Result<bool, StorageError> {
        let gone =
            sqlx::query("DELETE FROM notifications WHERE kind = 'app_update' AND subject IS NOT ?")
                .bind(offered)
                .execute(self.writer()?)
                .await?;
        Ok(gone.rows_affected() > 0)
    }

    /// The newest first.
    pub async fn notifications(&self) -> Result<Vec<StoredNotification>, StorageError> {
        let rows: Vec<(i64, String, Option<u32>, i64, bool)> = sqlx::query_as(concat!(
            "SELECT id, notice, anilist_id, created_at, read_at IS NOT NULL FROM notifications
             WHERE anilist_id IS NULL OR ",
            not_flagged!("anilist_id"),
            " ORDER BY id DESC"
        ))
        .fetch_all(self.reader())
        .await?;
        Ok(rows
            .into_iter()
            .filter_map(|(id, notice, show, created_at, read)| {
                Some(StoredNotification {
                    id,
                    notice: serde_json::from_str(&notice).ok()?,
                    anilist_id: show.map(AnilistId),
                    created_at,
                    read,
                })
            })
            .collect())
    }

    pub async fn unread_notifications(&self) -> Result<u32, StorageError> {
        Ok(sqlx::query_scalar(concat!(
            "SELECT count(*) FROM notifications
             WHERE read_at IS NULL AND (anilist_id IS NULL OR ",
            not_flagged!("anilist_id"),
            ")"
        ))
        .fetch_one(self.reader())
        .await?)
    }

    /// Marks one as read, or all of them. Whether that changed anything.
    pub async fn read_notifications(
        &self,
        id: Option<i64>,
        now: i64,
    ) -> Result<bool, StorageError> {
        let read = sqlx::query(
            "UPDATE notifications SET read_at = ?1 WHERE read_at IS NULL AND (?2 IS NULL OR id = ?2)",
        )
        .bind(now)
        .bind(id)
        .execute(self.writer()?)
        .await?;
        Ok(read.rows_affected() > 0)
    }
}
