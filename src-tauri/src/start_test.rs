// SPDX-License-Identifier: GPL-3.0-or-later
//! What the start lets go, with the host's own parts and made-up programs.
#![cfg(unix)]

use std::fs;

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref};
use moonreel_common::paths::AppPaths;
use moonreel_downloads::DownloadItem;
use moonreel_downloads::job::JobState;
use moonreel_storage::DeleteAll;
use moonreel_storage::settings::SubtitleHandling;
use tauri::async_runtime::block_on;

use super::go_on;
use crate::commands::setup;
use crate::engine::engine_test::Host;
use crate::state::AppState;

fn first_state(state: &AppState) -> JobState {
    // The queue answers in the order it is told things in: had it begun, this says so.
    let list = block_on(state.downloads().unwrap().list()).unwrap();
    list.jobs[0].status.state
}

/// Someone who used the app before quits with a download left, and starts the version that has
/// the setup.
#[test]
fn a_queue_of_before_waits_for_the_end_of_the_setup() {
    let host = Host::new();
    let state = host.start_with_services();
    let item = DownloadItem {
        anilist_id: AnilistId(7),
        episode: EpisodeNumber("2".into()),
        mode: Mode::Sub,
        quality: QualityPref::Best,
        subtitles: SubtitleHandling::Embed,
    };
    block_on(state.downloads().unwrap().enqueue(vec![item])).unwrap();
    block_on(state.close());

    let state = host.start_with_services();
    go_on(&state, || {});
    assert_eq!(first_state(&state), JobState::Queued);
    block_on(setup::accept_notice(&state)).unwrap();
    assert_eq!(first_state(&state), JobState::Queued);

    block_on(setup::finish(&state, false)).unwrap();
    assert_ne!(first_state(&state), JobState::Queued);
    block_on(state.close());

    // From then on the start itself lets it go.
    let state = host.start_with_services();
    go_on(&state, || {});
    assert_ne!(first_state(&state), JobState::Queued);
    block_on(state.close());
}

/// Only an `e2e` build asks servers of the test.
#[cfg(feature = "e2e")]
mod e2e {
    use moonreel_common::ids::AnilistId;
    use moonreel_storage::LibraryPatch;
    use moonreel_updates::SignedBy;
    use moonreel_updates::testing::ThrowawayKeys;
    use serde_json::json;
    use tauri::async_runtime::block_on;
    use tokio::sync::mpsc;
    use wiremock::matchers::any;
    use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

    use super::go_on;
    use crate::commands::library::set_entry;
    use crate::commands::setup;
    use crate::engine::engine_test::{Host, fake_pack};
    use crate::overrides::Overrides;

    /// Has nothing, and says what it was asked for.
    struct Asked(mpsc::UnboundedSender<String>);

    impl Respond for Asked {
        fn respond(&self, request: &Request) -> ResponseTemplate {
            let _ = self.0.send(request.url.path().into());
            ResponseTemplate::new(404)
        }
    }

    /// The signed list and AniList, for someone whose library has a show that is not described.
    #[test]
    fn nobody_is_asked_before_the_notice_is_accepted() {
        let host = Host::new();
        let keys = ThrowawayKeys::default();
        let server = block_on(MockServer::start());
        let (asked, mut requests) = mpsc::unbounded_channel();
        block_on(Mock::given(any()).respond_with(Asked(asked)).mount(&server));
        let bundled = fake_pack(&host.path("fake"), |_| {});
        let state = host.start(&Overrides {
            anilist: Some(*server.address()),
            manifest: Some(*server.address()),
            manifest_key: Some(keys.line(SignedBy::Current)),
            update: Some(*server.address()),
            update_key: Some("a key".into()),
            ..host.overrides(Some(bundled))
        });
        // Gives the catalog its connection again, which a test host is started without.
        block_on(state.apply_settings());
        let patch: LibraryPatch = serde_json::from_value(json!({ "status": "planning" })).unwrap();
        block_on(set_entry(&state, AnilistId(7), &patch)).unwrap();

        go_on(&state, || {});
        // All that would ask stand before the acceptance, so none can have asked.
        assert_eq!(state.waiting_for_the_notice(), 3);
        assert!(requests.try_recv().is_err());

        block_on(setup::accept_notice(&state)).unwrap();
        let mut heard = [
            block_on(requests.recv()).unwrap(),
            block_on(requests.recv()).unwrap(),
        ];
        heard.sort();
        assert_eq!(heard, ["/engine-manifest.signed", "/graphql"]);
        block_on(state.close());
    }
}

/// The data and cache folders are links to a drive with other things on it, in folders that are
/// named as Moonreel's own are.
#[test]
fn what_is_not_moonreels_survives_a_start_behind_linked_folders() {
    let host = Host::new();
    let drive = host.path("drive");
    let mine = [
        "images/2024/photo.jpg",
        "images/ab/holiday.jpg",
        "scratch/notes.txt",
        "tools/ffmpeg/bin/ffmpeg",
        "tools/yt-dlp/notes/kept",
        "tools/.partial/mine/file",
        "secrets.json",
    ];
    for file in mine.map(|file| drive.join(file)) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "the user's").unwrap();
    }
    std::os::unix::fs::symlink(&drive, host.path("data")).unwrap();
    std::os::unix::fs::symlink(&drive, host.path("cache")).unwrap();
    let gone = || -> Vec<&str> {
        mine.into_iter()
            .filter(|file| !drive.join(file).exists())
            .collect()
    };

    let state = host.start_with_services();
    let catalog = state.shared_catalog().unwrap();
    // What the start does beside the window.
    block_on(catalog.tidy());
    assert_eq!(gone(), Vec::<&str>::new(), "after the start");
    block_on(catalog.clear_images()).unwrap();
    assert_eq!(gone(), Vec::<&str>::new(), "after clearing the pictures");
    block_on(state.close());

    let paths = AppPaths::new(
        host.path("data"),
        host.path("cache"),
        host.path("logs"),
        host.path("videos"),
    )
    .for_testing();
    let deletion = DeleteAll {
        paths: &paths,
        identifier: "dev.moonreel.client",
        home: None,
    };
    deletion.mark(Vec::new()).unwrap();
    assert_eq!(deletion.at_exit(), Some(Vec::new()));
    assert_eq!(gone(), Vec::<&str>::new(), "after deleting all data");
    assert!(!drive.join("moonreel.db").exists());
}
