// SPDX-License-Identifier: GPL-3.0-or-later

//! Episode numbers that run on over the seasons of a show (docs/04-local-library.md).

use std::collections::HashMap;

use moonreel_common::ids::{AnilistId, EpisodeNumber};
use moonreel_storage::{Database, FileBeyondShow, GroupKind};

use crate::error::LibraryError;
use crate::matcher::{EpisodeCount, MOST_SEQUELS, MetadataLookup, RelatedShow};

/// What follows a show: its sequel, and how many episodes that has.
type Next = Option<(AnilistId, EpisodeCount)>;

/// Links each file whose number is above the count of its show to the sequel that has it. A
/// file that no sequel has stays with the show of its folder.
pub async fn place_files(
    database: &Database,
    lookup: &dyn MetadataLookup,
    root_id: i64,
) -> Result<(), LibraryError> {
    let mut known: HashMap<AnilistId, Next> = HashMap::new();
    for file in database.local_files_beyond_show(root_id).await? {
        if file.group_kind != GroupKind::Series {
            // Specials are numbered in many ways, so this may not be their show at all.
            database.doubt_group_match(file.group_id).await?;
            continue;
        }
        match find_place(lookup, &mut known, &file).await {
            Ok(Some((show, episode))) => {
                let episode = EpisodeNumber(episode.to_string());
                database.place_local_file(&file, show, &episode).await?;
            }
            Ok(None) => {}
            Err(error) => {
                tracing::warn!(file = file.id, %error, "the season of an episode could not be read");
            }
        }
    }
    Ok(())
}

async fn find_place(
    lookup: &dyn MetadataLookup,
    known: &mut HashMap<AnilistId, Next>,
    file: &FileBeyondShow,
) -> Result<Option<(AnilistId, u32)>, LibraryError> {
    let (mut show, mut count, mut episode) = (file.anilist_id, file.episodes_total, file.episode);
    for _ in 0..MOST_SEQUELS {
        let next = match known.get(&show) {
            Some(next) => *next,
            None => {
                let next = next_of(lookup, show).await?;
                known.insert(show, next);
                next
            }
        };
        episode -= count;
        match next {
            Some((sequel, EpisodeCount::Known(its_count))) if episode > its_count => {
                (show, count) = (sequel, its_count);
            }
            Some((sequel, EpisodeCount::Known(_) | EpisodeCount::Open)) => {
                return Ok(Some((sequel, episode)));
            }
            Some((_, EpisodeCount::Unknown)) | None => return Ok(None),
        }
    }
    Ok(None)
}

async fn next_of(lookup: &dyn MetadataLookup, show: AnilistId) -> Result<Next, LibraryError> {
    let related = lookup.relations(show).await?;
    // Some shows end in long specials that releases count as episodes.
    let special = |show: &&RelatedShow| {
        show.relation == "SEQUEL" && show.format.as_deref() == Some("SPECIAL")
    };
    let Some(sequel) = related
        .iter()
        .find(|show| show.is_next_season())
        .or_else(|| related.iter().find(special))
    else {
        return Ok(None);
    };
    let count = lookup.episodes(sequel.anilist_id).await?;
    Ok(Some((sequel.anilist_id, count)))
}
