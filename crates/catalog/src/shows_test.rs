// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::ids::AnilistId;
use moonreel_storage::settings::TitleLanguage;
use moonreel_storage::{ShowData, StoredShow};

use super::{display_title, is_stale};

const HOUR: i64 = 3600;

fn show(status: &str) -> ShowData {
    ShowData {
        anilist_id: AnilistId(1),
        mal_id: None,
        title_romaji: Some("Tou no Hi".into()),
        title_english: Some("Lighthouse".into()),
        title_native: None,
        synonyms: Vec::new(),
        format: None,
        status: Some(status.into()),
        episodes_total: None,
        duration_min: None,
        season: None,
        season_year: None,
        start_date: None,
        end_date: None,
        genres: Vec::new(),
        score: None,
        synopsis: None,
        cover_url: None,
        cover_url_extra_large: None,
        cover_color: None,
        banner_url: None,
        next_airing_episode: None,
        next_airing_at: None,
        relations: Vec::new(),
        extra: Default::default(),
    }
}

#[test]
fn a_full_row_lasts_six_hours_while_the_show_airs_and_a_week_otherwise() {
    let now = 1_000_000;
    for (status, detail, age, stale) in [
        ("RELEASING", true, 6 * HOUR - 1, false),
        ("RELEASING", true, 6 * HOUR, true),
        ("FINISHED", true, 6 * HOUR, false),
        ("FINISHED", true, 7 * 24 * HOUR - 1, false),
        ("FINISHED", true, 7 * 24 * HOUR, true),
        // The fields of a list are not enough for the show page.
        ("FINISHED", false, 0, true),
        // Fetched by a clock that ran ahead.
        ("FINISHED", true, -HOUR, true),
    ] {
        let stored = StoredShow {
            data: show(status),
            fetched_at: now - age,
            seen_at: now - age,
            detail,
        };
        assert_eq!(
            is_stale(Some(&stored), now),
            stale,
            "{status} {detail} {age}"
        );
    }
    assert!(is_stale(None, now));
}

#[test]
fn the_title_is_the_chosen_one_or_the_next_there_is() {
    let show = show("FINISHED");
    for (language, title) in [
        (TitleLanguage::English, "Lighthouse"),
        (TitleLanguage::Romaji, "Tou no Hi"),
        (TitleLanguage::Native, "Tou no Hi"),
    ] {
        assert_eq!(display_title(&show, language), Some(title));
    }
    let nameless = ShowData {
        title_romaji: None,
        title_english: Some(String::new()),
        ..show
    };
    assert_eq!(display_title(&nameless, TitleLanguage::English), None);
}
