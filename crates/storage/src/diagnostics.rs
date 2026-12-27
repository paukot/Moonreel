// SPDX-License-Identifier: GPL-3.0-or-later

//! What the database holds that a report may not repeat: the searches and the show titles, by
//! which the diagnostics export finds them in the log (docs/10-errors-and-recovery.md).

use moonreel_common::ids::AnilistId;
use sqlx::Row;

use crate::{Database, StorageError};

/// Every search and title that is stored.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PrivateWords {
    pub searches: Vec<String>,
    /// With the show's ID where there is one.
    pub titles: Vec<(Option<AnilistId>, String)>,
}

/// Every place a title is kept in. `relations` holds JSON, read apart.
const TITLES: &str = "
    SELECT anilist_id AS id, title_romaji AS title FROM shows
    UNION SELECT anilist_id, title_english FROM shows
    UNION SELECT anilist_id, title_native FROM shows
    UNION SELECT s.anilist_id, j.value FROM shows s, json_each(s.synonyms) j
    UNION SELECT json_extract(j.value, '$.anilist_id'), json_extract(j.value, '$.title_romaji')
        FROM shows s, json_each(s.relations) j
    UNION SELECT json_extract(j.value, '$.anilist_id'), json_extract(j.value, '$.title_english')
        FROM shows s, json_each(s.relations) j
    UNION SELECT anilist_id, source_title FROM source_refs
    UNION SELECT anilist_id, token FROM source_refs
    UNION SELECT NULL, source_title FROM unmatched_shows
    UNION SELECT anilist_id, title FROM downloads
    UNION SELECT anilist_id, title FROM download_files";

const SEARCHES: &str = "
    SELECT query FROM recent_searches
    UNION SELECT query FROM source_refs
    UNION SELECT query FROM unmatched_shows";

impl Database {
    pub async fn private_words(&self) -> Result<PrivateWords, StorageError> {
        let mut words = PrivateWords::default();
        for row in sqlx::query(SEARCHES).fetch_all(self.reader()).await? {
            words.searches.extend(row.try_get::<Option<String>, _>(0)?);
        }
        for row in sqlx::query(TITLES).fetch_all(self.reader()).await? {
            let id = row.try_get::<Option<i64>, _>(0)?;
            let id = id.and_then(|id| u32::try_from(id).ok()).map(AnilistId);
            if let Some(title) = row.try_get::<Option<String>, _>(1)? {
                words.titles.push((id, title));
            }
        }
        Ok(words)
    }
}
