// SPDX-License-Identifier: GPL-3.0-or-later

//! Which AniList a test build asks.

use std::path::PathBuf;

use super::Server;
use crate::overrides::Overrides;

#[test]
fn a_mock_is_asked_only_beside_a_data_folder_of_its_own() {
    let anilist = Some("127.0.0.1:9".parse().unwrap());
    let run = |data: Option<PathBuf>| Overrides {
        data,
        anilist,
        ..Overrides::default()
    };

    let without = Server::of_this_run(&run(None));
    let with = Server::of_this_run(&run(Some("data".into())));

    assert!(without.client("test", "").is_none());
    assert!(with.client("test", "").is_some());
}
