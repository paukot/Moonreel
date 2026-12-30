// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::ids::AnilistId;

use super::{RowId, question, season_after, season_of};
use crate::anilist::ListQuery;

#[test]
fn every_month_has_its_season_and_the_one_after() {
    for (month, name, next) in [
        (1, "WINTER", ("SPRING", 2026)),
        (3, "WINTER", ("SPRING", 2026)),
        (4, "SPRING", ("SUMMER", 2026)),
        (6, "SPRING", ("SUMMER", 2026)),
        (7, "SUMMER", ("FALL", 2026)),
        (9, "SUMMER", ("FALL", 2026)),
        (10, "FALL", ("WINTER", 2027)),
        (12, "FALL", ("WINTER", 2027)),
    ] {
        let season = season_of(2026, month);
        assert_eq!(season, (name, 2026), "{month}");
        assert_eq!(season_after(season), next, "{month}");
    }
}

#[test]
fn a_row_is_known_by_its_name() {
    for name in [
        "continue",
        "up_next",
        "new_on_disk",
        "ready_to_start",
        "rewatch",
        "trending",
        "top10",
        "season",
        "popular",
        "upcoming",
        "airing_today",
        "franchise_next",
        "because:1535",
        "genre:Slice of Life",
    ] {
        let id = RowId::try_from(name.to_owned()).unwrap();
        assert_eq!(id.to_string(), name);
    }
    for name in ["", "best", "because:", "because:x", "genre:", "trending:1"] {
        assert!(RowId::try_from(name.to_owned()).is_err(), "{name:?}");
    }
}

#[test]
fn a_kept_list_answers_the_same_shows_in_any_order() {
    let sequels = |ids: &[u32]| {
        let ids = ids.iter().copied().map(AnilistId).collect();
        question(&ListQuery::Sequels(ids))
    };
    assert_eq!(sequels(&[2, 1]), sequels(&[1, 2]));
    assert_ne!(sequels(&[2, 1]), sequels(&[1, 2, 3]));
    let season = |year| question(&ListQuery::Season { name: "FALL", year });
    assert_ne!(season(2026), season(2027));
}
