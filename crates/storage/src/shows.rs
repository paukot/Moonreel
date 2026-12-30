// SPDX-License-Identifier: GPL-3.0-or-later

//! The catalog cache: the rows of `shows` that AniList has filled
//! (docs/07-data-and-storage.md). The stubs the engine leaves are in `sources.rs`.

use std::collections::HashMap;

use moonreel_common::ids::{AnilistId, MalId};
use serde::{Deserialize, Serialize};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqliteConnection};
use ts_rs::TS;

use crate::{Database, StorageError};

/// What AniList says about a show. The addresses of its pictures stay in the host: the page
/// asks the image protocol for them by the show's ID.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ShowData {
    pub anilist_id: AnilistId,
    pub mal_id: Option<MalId>,
    pub title_romaji: Option<String>,
    pub title_english: Option<String>,
    pub title_native: Option<String>,
    pub synonyms: Vec<String>,
    /// AniList's word: `TV`, `MOVIE`, `OVA`, `ONA`, `SPECIAL` or `TV_SHORT`.
    pub format: Option<String>,
    /// AniList's word: `FINISHED`, `RELEASING`, `NOT_YET_RELEASED`, `CANCELLED` or `HIATUS`.
    pub status: Option<String>,
    pub episodes_total: Option<u32>,
    pub duration_min: Option<u32>,
    pub season: Option<String>,
    pub season_year: Option<u32>,
    /// ISO date, which may be a year or a year and month only.
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub genres: Vec<String>,
    /// AniList's average score, 0 to 100.
    pub score: Option<u32>,
    /// Plain text.
    pub synopsis: Option<String>,
    #[serde(skip)]
    #[ts(skip)]
    pub cover_url: Option<String>,
    #[serde(skip)]
    #[ts(skip)]
    pub cover_url_extra_large: Option<String>,
    pub cover_color: Option<String>,
    #[serde(skip)]
    #[ts(skip)]
    pub banner_url: Option<String>,
    pub next_airing_episode: Option<u32>,
    pub next_airing_at: Option<i64>,
    pub relations: Vec<Relation>,
    #[serde(flatten)]
    #[ts(flatten)]
    pub extra: ShowDetailExtra,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrailerInfo {
    pub id: String,
    pub site: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ShowTag {
    pub name: String,
    pub rank: Option<u32>,
    pub is_spoiler: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CharacterEntry {
    pub name: String,
    pub role: Option<String>,
    pub image_url: Option<String>,
    pub va_name: Option<String>,
    pub va_lang: Option<String>,
    pub va_image_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StaffEntry {
    pub name: String,
    pub role: Option<String>,
    pub image_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Recommendation {
    pub anilist_id: AnilistId,
    pub title_romaji: Option<String>,
    pub title_english: Option<String>,
    pub format: Option<String>,
    pub episodes_total: Option<u32>,
    pub score: Option<u32>,
    pub cover_color: Option<String>,
    #[serde(default)]
    pub cover_url: Option<String>,
    pub rating: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EpisodeTitle {
    pub episode: String,
    pub title: String,
}

/// Rich AniList show-page metadata cached in `shows.detail_extra_json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ShowDetailExtra {
    #[serde(default)]
    pub studios: Vec<String>,
    #[serde(default)]
    pub producers: Vec<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub popularity: Option<u32>,
    #[serde(default)]
    pub favourites: Option<u32>,
    #[serde(default)]
    pub hashtag: Option<String>,
    #[serde(default)]
    pub trailer: Option<TrailerInfo>,
    #[serde(default)]
    pub tags: Vec<ShowTag>,
    #[serde(default)]
    pub characters: Vec<CharacterEntry>,
    #[serde(default)]
    pub staff: Vec<StaffEntry>,
    #[serde(default)]
    pub recommendations: Vec<Recommendation>,
    #[serde(default)]
    pub episode_titles: Vec<EpisodeTitle>,
}

/// Cached per-episode title, synopsis, and air date (from Kitsu / AniList).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EpisodeMetadata {
    pub episode: String,
    pub title: Option<String>,
    pub synopsis: Option<String>,
    pub airdate: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Relation {
    pub anilist_id: AnilistId,
    /// AniList's word, such as `SEQUEL` or `SIDE_STORY`.
    pub relation: String,
    pub title_romaji: Option<String>,
    pub title_english: Option<String>,
    pub format: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StoredShow {
    pub data: ShowData,
    /// When AniList last filled the row. 0 for a stub.
    pub fetched_at: i64,
    /// When AniList last gave the fields a list shows. 0 for a stub.
    pub seen_at: i64,
    /// Whether the fields of the show page are filled, not those of a list only.
    pub detail: bool,
}

/// What a list says of a show.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct KnownShow {
    /// None while AniList has not filled the row.
    pub stored: Option<StoredShow>,
    /// The name kept for it, or else the one its source gives it.
    pub name: Option<String>,
}

/// Which of a show's pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picture {
    /// The larger of AniList's two, where it has both.
    Cover,
    Banner,
}

/// The bind of `IN (SELECT value FROM json_each(?))`: one text for any number of shows, so the
/// statement stays the same.
pub(crate) fn id_list(ids: &[AnilistId]) -> String {
    json(ids)
}

/// The condition that leaves a flagged show out of a list, for the column that names the
/// show. A macro, since sqlx takes only text that is constant.
macro_rules! not_flagged {
    ($id:literal) => {
        concat!($id, " NOT IN (SELECT anilist_id FROM shows WHERE is_adult)")
    };
}
pub(crate) use not_flagged;

/// The fields a list carries. A row that has the fields of the show page keeps its age:
/// a fresh list must not make an old synopsis look new.
const PUT_LIST_FIELDS: &str = "INSERT INTO shows
    (anilist_id, mal_id, title_romaji, title_english, title_native, synonyms, format, status,
     episodes_total, duration_min, season, season_year, genres, score, cover_url,
     cover_url_extra_large, cover_color, next_airing_episode, next_airing_at, fetched_at, seen_at)
    VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
    ON CONFLICT (anilist_id) DO UPDATE SET
      mal_id = coalesce(excluded.mal_id, shows.mal_id),
      title_romaji = coalesce(excluded.title_romaji, shows.title_romaji),
      title_english = excluded.title_english,
      title_native = excluded.title_native,
      synonyms = excluded.synonyms,
      format = excluded.format,
      status = excluded.status,
      episodes_total = excluded.episodes_total,
      duration_min = excluded.duration_min,
      season = excluded.season,
      season_year = excluded.season_year,
      genres = excluded.genres,
      score = excluded.score,
      cover_url = excluded.cover_url,
      cover_url_extra_large = excluded.cover_url_extra_large,
      cover_color = excluded.cover_color,
      next_airing_episode = excluded.next_airing_episode,
      next_airing_at = excluded.next_airing_at,
      fetched_at = CASE WHEN shows.detail_level >= 1 THEN shows.fetched_at
                        ELSE excluded.fetched_at END,
      seen_at = excluded.seen_at,
      is_adult = 0";

const PUT_DETAIL_FIELDS: &str = "UPDATE shows SET
    synopsis = ?, banner_url = ?, start_date = ?, end_date = ?, relations = ?,
    detail_extra_json = ?, fetched_at = ?, detail_level = 2
    WHERE anilist_id = ?";

impl Database {
    /// Keeps a show with everything the show page shows.
    pub async fn put_show(&self, show: &ShowData, now: i64) -> Result<(), StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        put_list_fields(&mut transaction, show, now).await?;
        let extra_json = serde_json::to_string(&show.extra).unwrap_or_else(|_| "{}".into());
        sqlx::query(PUT_DETAIL_FIELDS)
            .bind(&show.synopsis)
            .bind(&show.banner_url)
            .bind(&show.start_date)
            .bind(&show.end_date)
            .bind(json(&show.relations))
            .bind(&extra_json)
            .bind(now)
            .bind(show.anilist_id.0)
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Reads cached per-episode metadata (titles, synopses, air dates) and oldest fetch time.
    pub async fn episode_metadata(
        &self,
        id: AnilistId,
    ) -> Result<(Vec<EpisodeMetadata>, Option<i64>), StorageError> {
        let rows = sqlx::query(
            "SELECT episode_number, title, synopsis, airdate, fetched_at
             FROM episode_metadata WHERE anilist_id = ?",
        )
        .bind(id.0)
        .fetch_all(self.reader())
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        let mut fetched_at: Option<i64> = None;
        for row in rows {
            let ts: i64 = row.try_get("fetched_at")?;
            fetched_at = Some(fetched_at.map_or(ts, |prev| prev.min(ts)));
            out.push(EpisodeMetadata {
                episode: row.try_get("episode_number")?,
                title: row.try_get("title")?,
                synopsis: row.try_get("synopsis")?,
                airdate: row.try_get("airdate")?,
            });
        }
        Ok((out, fetched_at))
    }

    /// Replaces cached per-episode metadata for a show.
    pub async fn put_episode_metadata(
        &self,
        id: AnilistId,
        episodes: &[EpisodeMetadata],
        now: i64,
    ) -> Result<(), StorageError> {
        let mut tx = self.writer()?.begin().await?;
        sqlx::query("DELETE FROM episode_metadata WHERE anilist_id = ?")
            .bind(id.0)
            .execute(&mut *tx)
            .await?;
        for ep in episodes {
            sqlx::query(
                "INSERT OR REPLACE INTO episode_metadata
                 (anilist_id, episode_number, title, synopsis, airdate, fetched_at)
                 VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(id.0)
            .bind(&ep.episode)
            .bind(&ep.title)
            .bind(&ep.synopsis)
            .bind(&ep.airdate)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Keeps the shows of a list, which carry fewer fields.
    pub async fn put_listed_shows(&self, shows: &[ShowData], now: i64) -> Result<(), StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        for show in shows {
            put_list_fields(&mut transaction, show, now).await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    /// A show as AniList answered it. A stub, which holds only a title of the source, is none.
    pub async fn show(&self, id: AnilistId) -> Result<Option<StoredShow>, StorageError> {
        let row = sqlx::query("SELECT * FROM shows WHERE anilist_id = ? AND fetched_at > 0")
            .bind(id.0)
            .fetch_optional(self.reader())
            .await?;
        Ok(row.map(|row| stored_show(id, &row)).transpose()?)
    }

    /// What is known of these shows, in one query however many they are.
    pub async fn known_shows(
        &self,
        ids: &[AnilistId],
    ) -> Result<HashMap<AnilistId, KnownShow>, StorageError> {
        let rows = sqlx::query(
            "SELECT j.value AS id, s.*,
                    (SELECT r.source_title FROM source_refs AS r WHERE r.anilist_id = j.value
                     ORDER BY r.updated_at DESC LIMIT 1) AS source_title
             FROM (SELECT DISTINCT value FROM json_each(?)) AS j
             LEFT JOIN shows AS s ON s.anilist_id = j.value",
        )
        .bind(id_list(ids))
        .fetch_all(self.reader())
        .await?;
        let mut known = HashMap::with_capacity(rows.len());
        for row in rows {
            let id = AnilistId(row.try_get("id")?);
            let fetched_at: Option<i64> = row.try_get("fetched_at")?;
            let stored = match fetched_at {
                Some(at) if at > 0 => Some(stored_show(id, &row)?),
                _ => None,
            };
            let kept: Option<String> = row.try_get("title_romaji")?;
            let show = KnownShow {
                stored,
                name: match kept {
                    Some(title) => Some(title),
                    None => row.try_get("source_title")?,
                },
            };
            known.insert(id, show);
        }
        Ok(known)
    }

    /// The AniList ID of every show whose MyAnimeList ID is known. Where AniList gives one
    /// MyAnimeList ID to several shows, the lowest AniList ID stands.
    pub async fn anilist_ids_by_mal_id(&self) -> Result<HashMap<MalId, AnilistId>, StorageError> {
        let rows: Vec<(u32, u32)> = sqlx::query_as(
            "SELECT mal_id, min(anilist_id) FROM shows
             WHERE mal_id IS NOT NULL AND fetched_at > 0
             GROUP BY mal_id",
        )
        .fetch_all(self.reader())
        .await?;
        Ok(rows
            .into_iter()
            .map(|(mal_id, anilist_id)| (MalId(mal_id), AnilistId(anilist_id)))
            .collect())
    }

    /// Keeps nothing that AniList said of a show it flags as adult, only a marked row: every
    /// list leaves the show out, also when the library names it only later. Where it does
    /// already, the name stays too, so that nothing of the user's is lost. Whether a list has
    /// lost a show by this.
    pub async fn forget_flagged(&self, id: AnilistId, now: i64) -> Result<bool, StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        let old: Option<(Option<u32>, Option<String>, bool)> = sqlx::query_as(
            "SELECT mal_id, coalesce(nullif(title_romaji, ''), nullif(title_english, ''),
                                     nullif(title_native, '')), is_adult
             FROM shows WHERE anilist_id = ?",
        )
        .bind(id.0)
        .fetch_optional(&mut *transaction)
        .await?;
        let named: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM library_entries WHERE anilist_id = ?1)
                 OR EXISTS (SELECT 1 FROM watch_progress WHERE anilist_id = ?1)
                 OR EXISTS (SELECT 1 FROM history_events WHERE anilist_id = ?1)",
        )
        .bind(id.0)
        .fetch_one(&mut *transaction)
        .await?;
        let (mal_id, title, was_flagged) = old.unwrap_or_default();
        sqlx::query("DELETE FROM shows WHERE anilist_id = ?")
            .bind(id.0)
            .execute(&mut *transaction)
            .await?;
        sqlx::query(
            "INSERT INTO shows (anilist_id, mal_id, title_romaji, is_adult, seen_at)
             VALUES (?, ?, ?, 1, ?)",
        )
        .bind(id.0)
        .bind(mal_id.filter(|_| named))
        .bind(title.filter(|_| named))
        .bind(now)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(named && !was_flagged)
    }

    /// Whether the show is one that is in no list.
    pub async fn is_flagged(&self, id: AnilistId) -> Result<bool, StorageError> {
        let flagged = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM shows WHERE anilist_id = ? AND is_adult)",
        )
        .bind(id.0)
        .fetch_one(self.reader())
        .await?;
        Ok(flagged)
    }

    /// The address of a picture. None for a show that AniList has not filled.
    pub async fn picture_url(
        &self,
        id: AnilistId,
        picture: Picture,
    ) -> Result<Option<String>, StorageError> {
        let query = match picture {
            Picture::Cover => {
                "SELECT coalesce(cover_url_extra_large, cover_url) FROM shows WHERE anilist_id = ?"
            }
            Picture::Banner => "SELECT banner_url FROM shows WHERE anilist_id = ?",
        };
        let url: Option<Option<String>> = sqlx::query_scalar(query)
            .bind(id.0)
            .fetch_optional(self.reader())
            .await?;
        Ok(url.flatten())
    }

    /// Removes the rows that AniList filled or flagged before `cutoff` and that nothing the
    /// user did refers to. Stubs stay: they have no age. Says how many went.
    pub async fn prune_shows(&self, cutoff: i64) -> Result<u64, StorageError> {
        let result = sqlx::query(
            "DELETE FROM shows WHERE (fetched_at > 0 OR is_adult) AND seen_at < ?
               AND anilist_id NOT IN (SELECT anilist_id FROM library_entries)
               AND anilist_id NOT IN (SELECT anilist_id FROM watch_progress)
               AND anilist_id NOT IN (SELECT anilist_id FROM history_events)",
        )
        .bind(cutoff)
        .execute(self.writer()?)
        .await?;
        Ok(result.rows_affected())
    }

    /// The shows the library names that AniList has not described yet: an import brings them in
    /// with a title at most.
    pub async fn shows_to_fetch(&self) -> Result<Vec<AnilistId>, StorageError> {
        let ids: Vec<u32> = sqlx::query_scalar(
            "SELECT anilist_id FROM
               (SELECT anilist_id FROM library_entries
                UNION SELECT anilist_id FROM watch_progress
                UNION SELECT anilist_id FROM history_events)
             WHERE anilist_id NOT IN (SELECT anilist_id FROM shows WHERE fetched_at > 0)
             ORDER BY anilist_id",
        )
        .fetch_all(self.reader())
        .await?;
        Ok(ids.into_iter().map(AnilistId).collect())
    }
}

async fn put_list_fields(
    connection: &mut SqliteConnection,
    show: &ShowData,
    now: i64,
) -> Result<(), StorageError> {
    sqlx::query(PUT_LIST_FIELDS)
        .bind(show.anilist_id.0)
        .bind(show.mal_id.map(|id| id.0))
        .bind(&show.title_romaji)
        .bind(&show.title_english)
        .bind(&show.title_native)
        .bind(json(&show.synonyms))
        .bind(&show.format)
        .bind(&show.status)
        .bind(show.episodes_total)
        .bind(show.duration_min)
        .bind(&show.season)
        .bind(show.season_year)
        .bind(json(&show.genres))
        .bind(show.score)
        .bind(&show.cover_url)
        .bind(&show.cover_url_extra_large)
        .bind(&show.cover_color)
        .bind(show.next_airing_episode)
        .bind(show.next_airing_at)
        .bind(now)
        .bind(now)
        .execute(connection)
        .await?;
    Ok(())
}

/// The JSON of a list of texts or of plain records, which cannot fail to be written.
fn json<T: Serialize>(value: &[T]) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "[]".into())
}

fn stored_show(id: AnilistId, row: &SqliteRow) -> Result<StoredShow, sqlx::Error> {
    // A list that cannot be read is only a list that is not shown.
    let texts = |column| -> Result<Vec<String>, sqlx::Error> {
        let text: String = row.try_get(column)?;
        Ok(serde_json::from_str(&text).unwrap_or_default())
    };
    let relations: String = row.try_get("relations")?;
    let extra_json: Option<String> = row.try_get("detail_extra_json").ok().flatten();
    let extra: ShowDetailExtra = extra_json
        .as_deref()
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default();
    let data = ShowData {
        anilist_id: id,
        mal_id: row.try_get::<Option<u32>, _>("mal_id")?.map(MalId),
        title_romaji: row.try_get("title_romaji")?,
        title_english: row.try_get("title_english")?,
        title_native: row.try_get("title_native")?,
        synonyms: texts("synonyms")?,
        format: row.try_get("format")?,
        status: row.try_get("status")?,
        episodes_total: row.try_get("episodes_total")?,
        duration_min: row.try_get("duration_min")?,
        season: row.try_get("season")?,
        season_year: row.try_get("season_year")?,
        start_date: row.try_get("start_date")?,
        end_date: row.try_get("end_date")?,
        genres: texts("genres")?,
        score: row.try_get("score")?,
        synopsis: row.try_get("synopsis")?,
        cover_url: row.try_get("cover_url")?,
        cover_url_extra_large: row.try_get("cover_url_extra_large")?,
        cover_color: row.try_get("cover_color")?,
        banner_url: row.try_get("banner_url")?,
        next_airing_episode: row.try_get("next_airing_episode")?,
        next_airing_at: row.try_get("next_airing_at")?,
        relations: serde_json::from_str(&relations).unwrap_or_default(),
        extra,
    };
    Ok(StoredShow {
        data,
        fetched_at: row.try_get("fetched_at")?,
        seen_at: row.try_get("seen_at")?,
        detail: row.try_get::<i64, _>("detail_level")? >= 2,
    })
}
