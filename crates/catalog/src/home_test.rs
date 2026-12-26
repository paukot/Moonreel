// SPDX-License-Identifier: GPL-3.0-or-later

use super::{CachedList, HomeCache, season_is_stale, season_of, trending_is_stale};

#[test]
fn every_month_has_its_season() {
    for (month, name) in [
        (1, "WINTER"),
        (3, "WINTER"),
        (4, "SPRING"),
        (6, "SPRING"),
        (7, "SUMMER"),
        (9, "SUMMER"),
        (10, "FALL"),
        (12, "FALL"),
    ] {
        let season = season_of(2026, month);
        assert_eq!((season.name.as_str(), season.year), (name, 2026), "{month}");
    }
}

#[test]
fn the_lists_age_by_themselves_and_a_new_season_replaces_the_old_one() {
    let now = 1_000_000;
    let cached = |age| {
        Some(CachedList {
            fetched_at: now - age,
            ids: Vec::new(),
            season: Some(season_of(2026, 10)),
        })
    };
    let cache = HomeCache {
        trending: cached(3600),
        season: cached(3600),
    };

    assert!(trending_is_stale(&cache, now));
    assert!(!season_is_stale(&cache, &season_of(2026, 12), now));
    assert!(season_is_stale(&cache, &season_of(2027, 1), now));
    assert!(season_is_stale(
        &cache,
        &season_of(2026, 10),
        now + 5 * 3600
    ));
    let empty = HomeCache::default();
    assert!(trending_is_stale(&empty, now));
    assert!(season_is_stale(&empty, &season_of(2026, 10), now));
}
