// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

//! The check for a newer app, against a server on this machine.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use moonreel_common::error::CommandError;
use moonreel_common::http::HttpClient;
use moonreel_storage::Database;
use moonreel_storage::settings::{SettingsDefaults, SettingsStore};
use moonreel_updates::{AppPlaces, AppUpdate, AppUpdateState, AppUpdates, AppUpdatesParts};
use serde_json::{Value, json};
use tempfile::TempDir;
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};

const NOW: i64 = 1_800_000_000;

struct World {
    _folder: TempDir,
    server: MockServer,
    settings: Arc<SettingsStore>,
}

impl World {
    async fn new() -> Self {
        let folder = TempDir::new().unwrap();
        Self {
            settings: settings_in(folder.path()).await,
            server: MockServer::start().await,
            _folder: folder,
        }
    }

    async fn serve(&self, name: &str, list: &Value) {
        Mock::given(path(name))
            .respond_with(ResponseTemplate::new(200).set_body_json(list))
            .mount(&self.server)
            .await;
    }

    fn parts(&self) -> AppUpdatesParts {
        AppUpdatesParts {
            settings: self.settings.clone(),
            version: "0.1.0".into(),
            places: Some(AppPlaces {
                stable: format!("{}/stable.json", self.server.uri()),
                beta: format!("{}/beta.json", self.server.uri()),
            }),
            can_install: true,
            repository: "https://github.com/paukot/Moonreel".into(),
            http: HttpClient::for_tests(&self.server.address().to_string()).ok(),
        }
    }

    fn updates(&self) -> Arc<AppUpdates> {
        Arc::new(AppUpdates::new(self.parts()))
    }

    async fn set(&self, updates: &AppUpdates, key: &str, value: Value) {
        self.settings.set(key, &value).await.unwrap();
        updates.settings_changed();
    }

    async fn asked(&self) -> Vec<String> {
        let requests = self.server.received_requests().await.unwrap();
        requests.iter().map(|got| got.url.path().into()).collect()
    }
}

async fn settings_in(folder: &Path) -> Arc<SettingsStore> {
    let database = Database::open(&folder.join("test.db")).await.unwrap();
    let defaults = SettingsDefaults {
        downloads_folder: "/videos".into(),
        pre_release: false,
    };
    Arc::new(SettingsStore::load(database, defaults).await.unwrap())
}

fn list(version: &str) -> Value {
    json!({ "version": version, "platforms": {} })
}

#[tokio::test]
async fn a_newer_version_is_offered() {
    let world = World::new().await;
    let mut newer = list("0.2.0");
    newer["changes"] = json!({
        "version": "0.2.0",
        "date": "2027-03-01",
        "intro": [],
        "sections": [{ "kind": "new", "points": ["Something."] }],
    });
    world.serve("/stable.json", &newer).await;
    let updates = world.updates();

    let status = updates.check(NOW).await.unwrap();
    let offer = status.offer.unwrap();
    assert_eq!(status.state, AppUpdateState::Idle);
    assert_eq!(status.checked_at, Some(NOW));
    assert_eq!(offer.version, "0.2.0");
    assert_eq!(
        offer.page,
        "https://github.com/paukot/Moonreel/releases/tag/v0.2.0"
    );
    assert!(offer.can_install && !offer.skipped && offer.changes.is_some());
    // Kept for the next start.
    assert_eq!(world.updates().status().checked_at, Some(NOW));
}

#[tokio::test]
async fn what_is_not_newer_is_no_offer() {
    for version in ["0.1.0", "0.0.9", "0.1.0-beta.1", "0.1.0+2"] {
        let world = World::new().await;
        world.serve("/stable.json", &list(version)).await;
        let status = world.updates().check(NOW).await.unwrap();
        assert_eq!(status.offer, None, "{version}");
        assert_eq!(status.checked_at, Some(NOW));
    }
}

/// The release after its own test versions.
#[tokio::test]
async fn the_release_is_newer_than_its_test_version() {
    let world = World::new().await;
    world.serve("/stable.json", &list("0.1.0")).await;
    let updates = AppUpdates::new(AppUpdatesParts {
        version: "0.1.0-beta.1".into(),
        ..world.parts()
    });
    assert!(updates.check(NOW).await.unwrap().offer.is_some());
}

#[tokio::test]
async fn changes_that_cannot_be_shown_do_not_take_the_offer_away() {
    let world = World::new().await;
    let mut newer = list("0.2.0");
    newer["changes"] = json!({ "version": "0.2.0", "date": "2027-13-01", "intro": ["a"] });
    world.serve("/stable.json", &newer).await;
    let offer = world.updates().check(NOW).await.unwrap().offer.unwrap();
    assert_eq!(offer.changes, None);
}

#[tokio::test]
async fn a_list_that_is_none_is_an_error_and_leaves_what_was_known() {
    let answers = [
        ResponseTemplate::new(500),
        ResponseTemplate::new(200).set_body_string("<html>"),
        ResponseTemplate::new(200).set_body_json(json!({ "version": "the newest" })),
        ResponseTemplate::new(200).set_body_json(list(&format!("0.2.0-{}", "a".repeat(60)))),
        ResponseTemplate::new(200).set_body_bytes(vec![b' '; 256 * 1024 + 1]),
    ];
    for answer in answers {
        let world = World::new().await;
        Mock::given(path("/stable.json"))
            .respond_with(ResponseTemplate::new(200).set_body_json(list("0.2.0")))
            .up_to_n_times(1)
            .mount(&world.server)
            .await;
        Mock::given(path("/stable.json"))
            .respond_with(answer)
            .mount(&world.server)
            .await;
        let updates = world.updates();
        let before = updates.check(NOW).await.unwrap();

        let error = CommandError::from(updates.check(NOW + 1).await.unwrap_err());
        assert_eq!(error.code, "updates.app_check_failed");
        assert_eq!(updates.status(), before);
    }
}

#[tokio::test]
async fn another_channel_has_its_own_list() {
    let world = World::new().await;
    world.serve("/stable.json", &list("0.2.0")).await;
    world.serve("/beta.json", &list("0.3.0-beta.1")).await;
    let updates = world.updates();
    updates.check(NOW).await.unwrap();

    world.set(&updates, "updates.channel", json!("beta")).await;
    assert_eq!(updates.status().offer, None, "that of the other channel");
    let offer = updates.check(NOW).await.unwrap().offer.unwrap();
    assert_eq!(offer.version, "0.3.0-beta.1");
}

/// What a click on "Check now" is for the user, this is for the app.
struct Running(tokio::task::JoinHandle<()>);

impl Running {
    /// The first look is over once this is here.
    async fn begin(updates: &Arc<AppUpdates>) -> Self {
        tokio::time::pause();
        let running = updates.clone();
        let running = tokio::spawn(async move { running.run(|| NOW).await });
        // It begins to wait before the clock moves.
        tokio::task::yield_now().await;
        tokio::time::advance(Duration::from_secs(31)).await;
        // The server is no part of the paused clock.
        tokio::time::resume();
        Self(running)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn told(updates: &AppUpdates, is_it: impl FnMut(&AppUpdate) -> bool) -> AppUpdate {
    updates.changes().wait_for(is_it).await.unwrap().clone()
}

#[tokio::test]
async fn only_an_answer_of_this_run_and_channel_says_that_nothing_is_newer() {
    let world = World::new().await;
    world.serve("/stable.json", &list("0.1.0")).await;
    let updates = world.updates();
    assert!(!updates.status().answered);
    let status = updates.check(NOW).await.unwrap();
    assert!(status.answered && status.offer.is_none());

    // The next start knows only when.
    let status = world.updates().status();
    assert_eq!((status.answered, status.checked_at), (false, Some(NOW)));

    // The time goes with the channel, also for the next start.
    world.set(&updates, "updates.channel", json!("beta")).await;
    let status = updates.status();
    assert_eq!((status.answered, status.checked_at), (false, None));
    assert!(updates.check(NOW).await.is_err(), "there is no such list");
    let status = updates.status();
    assert_eq!((status.answered, status.checked_at), (false, None));
    assert_eq!(world.updates().status().checked_at, None);
}

/// GitHub has no newest release while there are only test versions.
#[tokio::test]
async fn no_release_yet_is_an_answer_and_no_list_of_test_versions_is_none() {
    let world = World::new().await;
    let updates = world.updates();
    let status = updates.check(NOW).await.unwrap();
    assert!(status.answered && status.offer.is_none());
    assert_eq!(status.checked_at, Some(NOW));

    world.set(&updates, "updates.channel", json!("beta")).await;
    let error = CommandError::from(updates.check(NOW).await.unwrap_err());
    assert_eq!(error.code, "updates.app_check_failed");
}

#[tokio::test]
async fn a_channel_chosen_during_a_download_is_asked_once_that_is_over() {
    let world = World::new().await;
    world.serve("/stable.json", &list("0.2.0")).await;
    world.serve("/beta.json", &list("0.3.0")).await;
    let updates = world.updates();
    let _running = Running::begin(&updates).await;
    told(&updates, |status| status.offer.is_some()).await;

    let install = updates.begin_install().unwrap();
    world.set(&updates, "updates.channel", json!("beta")).await;
    // The schedule has its turn, and asks nobody.
    updates.check(NOW).await.unwrap();
    tokio::task::yield_now().await;
    assert_eq!(updates.status().offer.unwrap().version, "0.2.0");
    assert_eq!(world.asked().await, ["/stable.json"]);

    // Cancelled.
    drop(install);
    let status = told(&updates, |status| status.answered).await;
    assert_eq!(status.offer.unwrap().version, "0.3.0");
    assert_eq!(world.asked().await, ["/stable.json", "/beta.json"]);
}

#[tokio::test]
async fn why_an_installation_failed_stays_until_there_is_something_newer_or_a_click() {
    let world = World::new().await;
    world.serve("/stable.json", &list("0.2.0")).await;
    Mock::given(path("/beta.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(list("0.1.0")))
        .up_to_n_times(1)
        .mount(&world.server)
        .await;
    world.serve("/beta.json", &list("0.3.0")).await;
    let updates = world.updates();
    let _running = Running::begin(&updates).await;
    told(&updates, |status| status.offer.is_some()).await;
    let has_failed = |status: &AppUpdate| matches!(status.state, AppUpdateState::Failed { .. });

    let install = updates.begin_install().unwrap();
    world.set(&updates, "updates.channel", json!("beta")).await;
    install.has_failed(CommandError::new("updates.app_install_failed"));
    let status = told(&updates, |status| status.answered).await;
    assert!(has_failed(&status), "{status:?}");
    assert_eq!(status.offer.unwrap().version, "0.2.0");

    // The user asks.
    let status = updates.check(NOW).await.unwrap();
    assert_eq!(status.state, AppUpdateState::Idle);
    assert_eq!(status.offer.unwrap().version, "0.3.0");
}

#[tokio::test]
async fn a_skipped_version_is_marked_until_there_is_a_newer_one() {
    let world = World::new().await;
    Mock::given(path("/stable.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(list("0.2.0")))
        .up_to_n_times(2)
        .mount(&world.server)
        .await;
    world.serve("/stable.json", &list("0.3.0")).await;
    let updates = world.updates();
    let is_skipped = || updates.status().offer.unwrap().skipped;
    updates.check(NOW).await.unwrap();

    updates.skip("0.9.0").await.unwrap();
    assert!(!is_skipped(), "that version is not offered");
    updates.skip("0.2.0").await.unwrap();
    assert!(is_skipped());
    updates.check(NOW).await.unwrap();
    assert!(is_skipped());
    updates.check(NOW).await.unwrap();
    assert!(!is_skipped());
}

#[tokio::test]
async fn a_build_without_a_key_asks_nobody() {
    let world = World::new().await;
    let updates = AppUpdates::new(AppUpdatesParts {
        places: None,
        ..world.parts()
    });
    // It ends at once.
    updates.run(|| NOW).await;
    let status = updates.check(NOW).await.unwrap();
    assert_eq!(status.state, AppUpdateState::Off);
    assert!(world.asked().await.is_empty());
}

#[tokio::test]
async fn it_begins_half_a_minute_after_the_start() {
    let world = World::new().await;
    world.serve("/stable.json", &list("0.2.0")).await;
    let updates = world.updates();
    let mut changes = updates.changes();

    tokio::time::pause();
    let running = updates.clone();
    let running = tokio::spawn(async move { running.run(|| NOW).await });
    // It begins to wait before the clock moves.
    tokio::task::yield_now().await;
    tokio::time::advance(Duration::from_secs(29)).await;
    assert_eq!(updates.status().state, AppUpdateState::Idle);
    assert!(world.asked().await.is_empty());

    tokio::time::advance(Duration::from_secs(2)).await;
    // The server is no part of the paused clock.
    tokio::time::resume();
    changes
        .wait_for(|status| status.offer.is_some())
        .await
        .unwrap();
    assert_eq!(world.asked().await, ["/stable.json"]);
    running.abort();
}

#[tokio::test]
async fn an_offer_is_taken_on_once_and_the_download_can_be_cancelled() {
    let world = World::new().await;
    world.serve("/stable.json", &list("0.2.0")).await;
    let updates = world.updates();
    assert!(updates.begin_install().is_none(), "nothing is offered");
    updates.check(NOW).await.unwrap();

    let install = updates.begin_install().unwrap();
    assert_eq!(install.version, "0.2.0");
    assert_eq!(install.list, list("0.2.0"));
    assert!(updates.begin_install().is_none(), "it is on its way");
    updates.check(NOW + 1).await.unwrap();
    assert_eq!(world.asked().await.len(), 1);

    updates.cancel_install();
    assert!(install.cancel.is_cancelled());
    assert!(!install.is_received());
    drop(install);
    assert_eq!(updates.status().state, AppUpdateState::Idle);

    let install = updates.begin_install().unwrap();
    assert!(install.is_received());
    updates.cancel_install();
    assert!(!install.cancel.is_cancelled(), "too late");
    install.has_failed(CommandError::new("updates.app_install_failed"));
    assert!(matches!(
        updates.status().state,
        AppUpdateState::Failed { .. }
    ));

    updates.begin_install().unwrap().is_installed(true);
    assert_eq!(updates.status().state, AppUpdateState::Restarting);
}

/// The file is another one than that of this run, which is what an installation asks for.
#[tokio::test]
async fn once_installed_there_is_only_the_restart() {
    let world = World::new().await;
    world.serve("/stable.json", &list("0.2.0")).await;
    world.serve("/beta.json", &list("0.3.0")).await;
    let updates = world.updates();
    updates.check(NOW).await.unwrap();
    assert!(!updates.begin_restart(), "nothing is installed");

    let install = updates.begin_install().unwrap();
    assert!(install.is_received());
    install.is_installed(false);
    world.set(&updates, "updates.channel", json!("beta")).await;
    let status = updates.check(NOW).await.unwrap();
    assert_eq!(status.state, AppUpdateState::Installed);
    assert_eq!(status.offer.unwrap().version, "0.2.0");
    assert!(updates.begin_install().is_none());
    assert_eq!(world.asked().await, ["/stable.json"]);
    // A quit does not wait for anything.
    updates.close().await;

    assert!(updates.begin_restart());
    assert_eq!(updates.status().state, AppUpdateState::Restarting);
    assert!(!updates.begin_restart(), "it has begun");
}

/// A file that is cut off in the middle of being written would stay beside the app.
#[tokio::test]
async fn the_end_of_the_app_waits_for_a_file_that_is_being_written() {
    let world = World::new().await;
    world.serve("/stable.json", &list("0.2.0")).await;
    let updates = world.updates();
    updates.check(NOW).await.unwrap();

    let install = updates.begin_install().unwrap();
    updates.close().await;
    assert!(install.cancel.is_cancelled());
    drop(install);

    let install = updates.begin_install().unwrap();
    assert!(install.is_received());
    let mut closing = Box::pin(updates.close());
    assert!(asked_once(closing.as_mut()).is_none());
    install.is_installed(false);
    closing.await;
}

/// What a future gives when it is asked once.
fn asked_once<T>(future: std::pin::Pin<&mut impl Future<Output = T>>) -> Option<T> {
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    match future.poll(&mut context) {
        std::task::Poll::Ready(done) => Some(done),
        std::task::Poll::Pending => None,
    }
}

#[tokio::test]
async fn a_copy_that_cannot_install_only_says_so() {
    let world = World::new().await;
    world.serve("/stable.json", &list("0.2.0")).await;
    let updates = Arc::new(AppUpdates::new(AppUpdatesParts {
        can_install: false,
        ..world.parts()
    }));
    let offer = updates.check(NOW).await.unwrap().offer.unwrap();
    assert!(!offer.can_install);
    assert!(updates.begin_install().is_none());
}
