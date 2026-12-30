// SPDX-License-Identifier: GPL-3.0-or-later

//! A copy of what the AniList account has as favourites, so that they show without a
//! connection too (docs/08-metadata-and-trackers.md, The AniList account).

use moonreel_common::ids::AnilistId;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use ts_rs::TS;

use crate::shows::not_flagged;
use crate::{Database, StorageError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum FavouriteKind {
    Show,
    Character,
    Staff,
    Studio,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Favourite {
    pub kind: FavouriteKind,
    /// AniList's.
    pub id: u32,
    pub name: String,
    pub image_url: Option<String>,
}

impl Database {
    /// All of them, in the order the user gave them.
    pub async fn favourites(&self) -> Result<Vec<Favourite>, StorageError> {
        Ok(sqlx::query_as(
            "SELECT kind, id, name, image_url FROM favourites ORDER BY kind, place, id",
        )
        .fetch_all(self.reader())
        .await?)
    }

    /// The shows among them, without those that are hidden.
    pub async fn favourite_shows(&self) -> Result<Vec<AnilistId>, StorageError> {
        let ids: Vec<u32> = sqlx::query_scalar(concat!(
            "SELECT id FROM favourites WHERE kind = 'show' AND ",
            not_flagged!("id"),
            " ORDER BY place, id"
        ))
        .fetch_all(self.reader())
        .await?;
        Ok(ids.into_iter().map(AnilistId).collect())
    }

    /// Takes over what the account has now.
    pub async fn replace_favourites(&self, all: &[Favourite]) -> Result<(), StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        sqlx::query("DELETE FROM favourites")
            .execute(&mut *transaction)
            .await?;
        for (place, one) in all.iter().enumerate() {
            sqlx::query(
                "INSERT INTO favourites (kind, id, name, image_url, place) VALUES (?, ?, ?, ?, ?)
                 ON CONFLICT (kind, id) DO NOTHING",
            )
            .bind(one.kind)
            .bind(one.id)
            .bind(&one.name)
            .bind(&one.image_url)
            .bind(i64::try_from(place).unwrap_or(i64::MAX))
            .execute(&mut *transaction)
            .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    /// Adds one after the others.
    pub async fn add_favourite(&self, one: &Favourite) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO favourites (kind, id, name, image_url, place)
             VALUES (?, ?, ?, ?, (SELECT coalesce(max(place), -1) + 1 FROM favourites))
             ON CONFLICT (kind, id) DO NOTHING",
        )
        .bind(one.kind)
        .bind(one.id)
        .bind(&one.name)
        .bind(&one.image_url)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    pub async fn remove_favourite(&self, kind: FavouriteKind, id: u32) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM favourites WHERE kind = ? AND id = ?")
            .bind(kind)
            .bind(id)
            .execute(self.writer()?)
            .await?;
        Ok(())
    }
}
