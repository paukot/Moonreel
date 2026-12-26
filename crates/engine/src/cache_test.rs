// SPDX-License-Identifier: GPL-3.0-or-later

use std::time::Duration;

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};

use super::{Cache, SearchKey, ShowKey};
use crate::types::EngineMode;

const MINUTE: Duration = Duration::from_secs(60);

fn key(query: &str) -> SearchKey {
    SearchKey {
        provider: "made-up".into(),
        engine_mode: EngineMode::Bridge,
        query: query.into(),
        mode: None,
    }
}

#[tokio::test(start_paused = true)]
async fn a_search_is_kept_for_ten_minutes() {
    let cache = Cache::default();
    cache.put_search(key("a"), vec![]);
    assert_eq!(cache.search(&key("b")), None);
    let fallback = SearchKey {
        engine_mode: EngineMode::Fallback,
        ..key("a")
    };
    assert_eq!(cache.search(&fallback), None);

    tokio::time::advance(9 * MINUTE).await;
    assert_eq!(cache.search(&key("a")), Some(vec![]));
    tokio::time::advance(MINUTE).await;
    assert_eq!(cache.search(&key("a")), None);
}

#[tokio::test(start_paused = true)]
async fn episodes_are_kept_for_thirty_minutes_and_by_mode() {
    let cache = Cache::default();
    let show = || ShowKey::Anilist(AnilistId(1), "made-up".into());
    let list = vec![EpisodeNumber("1".into())];
    cache.put_episodes(show(), Some(Mode::Sub), list.clone());
    assert_eq!(cache.episodes(&show(), Some(Mode::Dub)), None);

    tokio::time::advance(29 * MINUTE).await;
    assert_eq!(cache.episodes(&show(), Some(Mode::Sub)), Some(list.clone()));
    tokio::time::advance(MINUTE).await;
    assert_eq!(cache.episodes(&show(), Some(Mode::Sub)), None);

    cache.put_episodes(show(), Some(Mode::Sub), list);
    cache.forget_episodes(&show());
    assert_eq!(cache.episodes(&show(), Some(Mode::Sub)), None);
}
