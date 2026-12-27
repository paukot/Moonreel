// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use moonreel_common::error::CommandError;
use moonreel_common::http::HttpClient;
use moonreel_common::pack::{ModeScope, PackInfo, PackList, PackOrigin, Verdict};
use moonreel_storage::settings::{SettingsDefaults, SettingsStore};
use moonreel_storage::{Database, HealthRow, PackRow};
use moonreel_updates::testing::{ThrowawayKeys, list, pack};
use moonreel_updates::{
    AppVersion, Asked, Bundled, Change, Changes, Engine, Keys, PackState, SignedBy, Stopped,
    Tested, Updates, UpdatesError, UpdatesParts, UserAct,
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::watch;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

#[path = "service/hatch_test.rs"]
mod hatch_test;

const BUNDLED: &str = "1.0.0-made-up-1";
const NEW: &str = "2.0.0-made-up-1";
const NEWER: &str = "3.0.0-made-up-1";
const HOUR: Duration = Duration::from_secs(60 * 60);

/// Notes what it is told, and answers tests as the test says.
struct FakeEngine {
    database: Database,
    active: Mutex<Option<String>>,
    list: Mutex<PackList>,
    refuses: Mutex<HashSet<String>>,
    verdicts: Mutex<VecDeque<Verdict>>,
    tested: watch::Sender<Vec<String>>,
    /// While true, a test does not end.
    holds: watch::Sender<bool>,
    passed: Mutex<Vec<bool>>,
    used: watch::Sender<()>,
    banner: watch::Sender<bool>,
}

#[async_trait]
impl Engine for FakeEngine {
    fn set_list(&self, list: PackList) {
        *self.list.lock().unwrap() = list;
    }

    fn active(&self) -> Option<String> {
        self.active.lock().unwrap().clone()
    }

    async fn use_pack(&self, id: Option<&str>, passed: bool) {
        let Some(id) = id else {
            *self.active.lock().unwrap() = None;
            return;
        };
        if self.refuses.lock().unwrap().contains(id) {
            return;
        }
        let row = self.database.pack(id).await.unwrap();
        self.database
            .activate_pack(&row.unwrap_or_else(|| row_of(id, "bundled")))
            .await
            .unwrap();
        self.passed.lock().unwrap().push(passed);
        *self.active.lock().unwrap() = Some(id.into());
    }

    async fn test(&self, id: &str, _by: UserAct) -> Tested {
        let verdict = self.verdicts.lock().unwrap().pop_front();
        self.tested.send_modify(|tested| tested.push(id.into()));
        let mut holds = self.holds.subscribe();
        holds.wait_for(|holds| !holds).await.unwrap();
        let verdict = verdict.unwrap_or(Verdict::Passed);
        Tested {
            verdict,
            stopped: (verdict != Verdict::Passed).then(|| Stopped {
                step: "search".into(),
                error: CommandError::new("engine.parse_failed"),
            }),
        }
    }

    fn source_used(&self) -> watch::Receiver<()> {
        self.used.subscribe()
    }

    fn banner(&self) -> watch::Receiver<bool> {
        self.banner.subscribe()
    }
}

fn row_of(id: &str, origin: &str) -> PackRow {
    PackRow {
        id: id.into(),
        ani_cli_version: "1.0.0".into(),
        ani_cli_sha256: "bundled script".into(),
        provider: "made-up".into(),
        bridge_protocol: None,
        bridge_sha256: None,
        origin: origin.into(),
        fallback_only: true,
        mode_scope: None,
        installed_at: 1,
    }
}

/// What the server gives at each path now.
#[derive(Clone, Default)]
struct Files(Arc<Mutex<HashMap<String, Vec<u8>>>>);

impl Respond for Files {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        match self.0.lock().unwrap().get(request.url.path()) {
            Some(bytes) => ResponseTemplate::new(200).set_body_bytes(bytes.clone()),
            None => ResponseTemplate::new(404),
        }
    }
}

struct World {
    folder: TempDir,
    server: MockServer,
    files: Files,
    signing: ThrowawayKeys,
    database: Database,
    settings: Arc<SettingsStore>,
    engine: Arc<FakeEngine>,
    updates: Arc<Updates>,
    changes: Changes,
}

impl World {
    async fn new() -> Self {
        let (folder, server) = (TempDir::new().unwrap(), MockServer::start().await);
        let files = Files::default();
        Mock::given(any())
            .respond_with(files.clone())
            .mount(&server)
            .await;
        let database = Database::open(&folder.path().join("test.db"))
            .await
            .unwrap();
        let defaults = SettingsDefaults {
            downloads_folder: "/videos".into(),
            pre_release: false,
        };
        let settings = SettingsStore::load(database.clone(), defaults)
            .await
            .unwrap();
        let settings = Arc::new(settings);
        // The first run is over: before that nothing installs by itself.
        settings.set("setup.completed", &json!(true)).await.unwrap();
        let engine = Arc::new(FakeEngine {
            database: database.clone(),
            active: Mutex::default(),
            list: Mutex::default(),
            refuses: Mutex::default(),
            verdicts: Mutex::default(),
            tested: watch::Sender::default(),
            holds: watch::Sender::default(),
            passed: Mutex::default(),
            used: watch::Sender::default(),
            banner: watch::Sender::default(),
        });
        engine.use_pack(Some(BUNDLED), false).await;
        let signing = ThrowawayKeys::default();
        let parts = parts(&folder, &server, &database, &settings, signing.keys());
        let (updates, changes) = Updates::open(parts).await;
        updates.join(engine.clone());
        Self {
            folder,
            server,
            files,
            signing,
            database,
            settings,
            engine,
            updates,
            changes,
        }
    }

    /// The app starts again with the same data and these keys.
    async fn restart(&mut self, keys: Keys) {
        self.restart_as(keys, |_| ()).await;
    }

    /// The same as another build of the app.
    async fn restart_as(&mut self, keys: Keys, change: impl FnOnce(&mut UpdatesParts)) {
        let mut parts = parts(
            &self.folder,
            &self.server,
            &self.database,
            &self.settings,
            keys,
        );
        change(&mut parts);
        (self.updates, self.changes) = Updates::open(parts).await;
        self.updates.join(self.engine.clone());
    }

    fn packs(&self) -> PathBuf {
        self.folder.path().join("packs")
    }

    /// An entry whose files the server gives.
    fn entry(&self, id: &str, released_at: &str) -> Value {
        let (script, bridge) = (format!("script of {id}"), b"bridge");
        for (name, bytes) in [
            ("ani-cli", script.as_bytes()),
            ("moonreel-bridge.sh", bridge),
        ] {
            self.publish(&format!("/{id}/{name}"), bytes.into());
        }
        let mut entry = pack(id, &self.server.uri(), script.as_bytes(), Some(bridge));
        entry["released_at"] = json!(released_at);
        entry["ani_cli_version"] = json!(id.split('-').next());
        entry
    }

    fn publish(&self, place: &str, signed: Vec<u8>) {
        self.files.0.lock().unwrap().insert(place.into(), signed);
    }

    /// The server has the files of this pack no longer, or again.
    fn withhold(&self, id: &str) -> Vec<u8> {
        let mut files = self.files.0.lock().unwrap();
        files.remove(&format!("/{id}/ani-cli")).unwrap()
    }

    fn publish_list(&self, sequence: u64, packs: &[Value]) {
        let signed = self.signing.sign(SignedBy::Current, &list(sequence, packs));
        self.publish("/first", signed);
    }

    async fn requests(&self, place: &str) -> usize {
        let requests = self.server.received_requests().await.unwrap();
        requests
            .iter()
            .filter(|request| request.url.path() == place)
            .count()
    }

    fn active(&self) -> String {
        self.engine.active().unwrap()
    }

    fn tests(&self) -> Vec<String> {
        self.engine.tested.borrow().clone()
    }

    fn will(&self, verdict: Verdict) {
        self.engine.verdicts.lock().unwrap().push_back(verdict);
    }

    async fn installed(&self) -> Vec<String> {
        let packs = self.database.packs().await.unwrap();
        packs.into_iter().map(|row| row.pack.id).collect()
    }

    /// The codes of the toasts, and `available <pack>`.
    fn told(&mut self) -> Vec<String> {
        let mut told = Vec::new();
        while let Ok(change) = self.changes.try_recv() {
            told.push(name(change));
        }
        told
    }

    async fn set(&self, key: &str, value: Value) {
        self.settings.set(key, &value).await.unwrap();
    }
}

fn name(change: Change) -> String {
    match change {
        Change::Toast(toast) => toast.code,
        Change::Available(offer) => format!("available {}", offer.pack),
        Change::Messages(messages) => format!("{} messages", messages.len()),
    }
}

/// What the build says about its own pack.
fn info_of(id: &str) -> PackInfo {
    PackInfo {
        id: id.into(),
        ani_cli_version: "1.0.0".into(),
        ani_cli_commit: None,
        ani_cli_sha256: "bundled script".into(),
        provider: "made-up".into(),
        bridge_protocol: None,
        bridge_sha256: None,
        mode_scope: ModeScope::All,
        min_app_version: None,
        origin: PackOrigin::Bundled,
        installed_at: String::new(),
    }
}

fn parts(
    folder: &TempDir,
    server: &MockServer,
    database: &Database,
    settings: &Arc<SettingsStore>,
    keys: Keys,
) -> UpdatesParts {
    UpdatesParts {
        database: database.clone(),
        settings: settings.clone(),
        packs: folder.path().join("packs"),
        bundled: Bundled {
            info: info_of(BUNDLED),
            released_at: 0,
        },
        app: AppVersion::parse("0.1.0").unwrap(),
        keys,
        places: ["first", "second"]
            .map(|place| format!("{}/{place}", server.uri()))
            .into(),
        lowest_sequence: 1,
        upstream: Some(format!("{}/pystardust/ani-cli/", server.uri())),
        http: Some(HttpClient::for_tests(&server.address().to_string()).unwrap()),
    }
}

#[tokio::test]
async fn a_new_pack_is_installed_on_the_timer_and_tested_behind_the_user() {
    let mut world = World::new().await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, &[entry]);
    sources_of_two_providers(&world).await;

    world.updates.check(Asked::Timer).await.unwrap();
    assert_eq!(world.active(), BUNDLED);
    assert_eq!(world.installed().await, [BUNDLED, NEW]);
    assert!(world.tests().is_empty());
    let folder = world.packs().join(NEW);
    let info: PackInfo =
        serde_json::from_slice(&std::fs::read(folder.join("pack.json")).unwrap()).unwrap();
    assert_eq!((info.id.as_str(), info.origin), (NEW, PackOrigin::Signed));
    assert_eq!(info.check_files(&folder), Ok(()));
    assert_eq!(
        std::fs::read(folder.join("ani-cli")).unwrap(),
        b"script of 2.0.0-made-up-1"
    );
    assert_eq!(world.engine.list.lock().unwrap().packs[0].id, NEW);

    world.updates.check(Asked::SourceInUse).await.unwrap();
    assert_eq!(world.tests(), [NEW]);
    assert_eq!(world.active(), NEW);
    assert_eq!(world.engine.passed.lock().unwrap().last(), Some(&true));
    assert_eq!(world.told(), ["updates.engine_updated"]);
    let left = world.database.latest_source(SHOW).await.unwrap().unwrap();
    assert_eq!(left.provider, "made-up");

    // Nothing is left to do.
    world.updates.check(Asked::Click).await.unwrap();
    assert_eq!(world.tests(), [NEW]);
    assert!(world.told().is_empty());
}

const SHOW: moonreel_common::ids::AnilistId = moonreel_common::ids::AnilistId(7);

/// One show, found at the provider of the packs first and at another one later.
async fn sources_of_two_providers(world: &World) {
    use moonreel_common::ids::{SourceRef, SourceRefKind, SourceShow};
    for (at, provider) in [(1, "made-up"), (2, "other")] {
        let show = SourceShow {
            source_ref: SourceRef {
                provider: provider.into(),
                kind: SourceRefKind::Bridge { token: "t".into() },
            },
            title: String::new(),
            anilist_id: Some(SHOW),
            local_id: None,
            mal_id: None,
        };
        world.database.remember_shows(&[show], at).await.unwrap();
    }
}

#[tokio::test]
async fn the_timer_never_asks_the_source() {
    let world = World::new().await;
    for day in 1..=9 {
        let id = format!("2.0.{day}-made-up-1");
        let entry = world.entry(&id, &format!("2026-12-0{day}T00:00:00Z"));
        world.publish_list(day, &[entry]);
        world.updates.check(Asked::Timer).await.unwrap();
        // Also not when nothing works.
        world.engine.banner.send_replace(day > 5);
    }
    assert!(world.tests().is_empty());
    assert_eq!(world.active(), "2.0.9-made-up-1");
}

#[tokio::test]
async fn a_failed_test_keeps_a_pack_that_works() {
    let mut world = World::new().await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, &[entry]);
    world.will(Verdict::Failed);

    world.updates.check(Asked::Click).await.unwrap();
    assert_eq!((world.active().as_str(), world.tests().len()), (BUNDLED, 1));
    world.updates.check(Asked::SourceInUse).await.unwrap();
    assert_eq!(world.tests().len(), 1, "tested again only on a click");

    world.engine.banner.send_replace(true);
    world.updates.check(Asked::Timer).await.unwrap();
    assert_eq!(world.active(), NEW);
    assert_eq!(world.engine.passed.lock().unwrap().last(), Some(&false));
    assert_eq!(world.told(), ["updates.engine_updated"]);
}

#[tokio::test]
async fn an_unclear_test_rests_for_an_hour() {
    let world = World::new().await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, &[entry]);
    world.will(Verdict::Unclear);
    world.updates.check(Asked::Timer).await.unwrap();

    world.updates.check(Asked::SourceInUse).await.unwrap();
    world.updates.check(Asked::SourceInUse).await.unwrap();
    assert_eq!(world.tests().len(), 1);
    let before = moonreel_common::time::unix_now() - 3601;
    world
        .database
        .set_pack_test(NEW, "unclear", before)
        .await
        .unwrap();
    world.updates.check(Asked::SourceInUse).await.unwrap();
    assert_eq!((world.tests().len(), world.active().as_str()), (2, NEW));
}

#[tokio::test]
async fn a_pack_whose_test_failed_works_once_it_has_given_a_stream() {
    let world = World::new().await;
    let old = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, std::slice::from_ref(&old));
    world.engine.banner.send_replace(true);
    world.will(Verdict::Failed);
    world.updates.check(Asked::Click).await.unwrap();
    assert_eq!(world.active(), NEW);
    world.engine.banner.send_replace(false);
    world
        .database
        .add_health(&HealthRow {
            at: moonreel_common::time::unix_now() + 1,
            op: "resolve".into(),
            pack_id: NEW.into(),
            mode: "bridge".into(),
            outcome: "ok".into(),
            show_key: None,
            duration_ms: 1,
        })
        .await
        .unwrap();

    let new = world.entry(NEWER, "2026-12-02T00:00:00Z");
    world.publish_list(2, &[old, new]);
    world.updates.check(Asked::Timer).await.unwrap();
    assert_eq!(
        world.active(),
        NEW,
        "it is not left for one that was never tried"
    );
}

#[tokio::test]
async fn nothing_is_installed_before_the_setup_is_finished() {
    let mut world = World::new().await;
    world.set("setup.completed", json!(false)).await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, &[entry]);

    world.updates.check(Asked::Timer).await.unwrap();

    assert_eq!(world.active(), BUNDLED);
    assert_eq!(world.requests(&format!("/{NEW}/ani-cli")).await, 0);
    assert_eq!(world.told(), [format!("available {NEW}")]);

    world.set("setup.completed", json!(true)).await;
    world.updates.check(Asked::Timer).await.unwrap();

    assert_eq!(world.requests(&format!("/{NEW}/ani-cli")).await, 1);
    assert!(world.installed().await.contains(&NEW.to_owned()));
}

#[tokio::test]
async fn a_withdrawn_pack_is_left_at_once() {
    let mut world = World::new().await;
    let mut entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, std::slice::from_ref(&entry));
    world.updates.check(Asked::Click).await.unwrap();
    assert_eq!(world.active(), NEW);
    world.told();

    entry["state"] = json!("revoked");
    world.publish_list(2, &[entry]);
    world.set("engine.auto_update", json!(false)).await;
    world.updates.check(Asked::Timer).await.unwrap();

    assert_eq!(world.active(), BUNDLED);
    assert_eq!(world.told(), ["updates.pack_withdrawn"]);
    assert_eq!(world.engine.list.lock().unwrap().revoked, [NEW]);
    let refused = world.updates.install(NEW).await;
    assert!(matches!(refused, Err(UpdatesError::PackUnknown(_))));
    let refused = world.updates.use_pack(Some(NEW)).await;
    assert!(matches!(refused, Err(UpdatesError::PackUnknown(_))));
}

#[tokio::test]
async fn without_a_pack_that_may_run_there_is_none() {
    let world = World::new().await;
    world.publish_list(1, &[json!({ "id": BUNDLED, "state": "revoked" })]);
    world.updates.check(Asked::Timer).await.unwrap();
    assert_eq!(world.engine.active(), None);
}

/// The bundled pack runs and is withdrawn, and the only other one is not installed.
async fn with_a_withdrawn_pack_alone() -> World {
    let world = World::new().await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, &[json!({ "id": BUNDLED, "state": "revoked" }), entry]);
    world
}

#[tokio::test]
async fn a_withdrawn_pack_is_stopped_before_another_one_is_offered() {
    let mut world = with_a_withdrawn_pack_alone().await;
    world.set("engine.auto_update", json!(false)).await;

    world.updates.check(Asked::Timer).await.unwrap();
    assert_eq!(world.engine.active(), None);
    assert_eq!(world.told(), [format!("available {NEW}")]);

    world.updates.install(NEW).await.unwrap();
    assert_eq!(world.active(), NEW);
    assert_eq!(world.told(), ["updates.pack_withdrawn"]);
    world.updates.check(Asked::Timer).await.unwrap();
    assert!(world.told().is_empty(), "once is enough");
}

#[tokio::test]
async fn an_offer_is_repeated_when_the_engine_has_stopped() {
    let mut world = World::new().await;
    world.set("engine.auto_update", json!(false)).await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, std::slice::from_ref(&entry));
    world.updates.check(Asked::Timer).await.unwrap();
    assert_eq!(world.told(), [format!("available {NEW}")]);

    world.publish_list(2, &[json!({ "id": BUNDLED, "state": "revoked" }), entry]);
    for told in [vec![format!("available {NEW}")], vec![]] {
        world.updates.check(Asked::Timer).await.unwrap();
        assert_eq!(world.engine.active(), None);
        assert_eq!(world.told(), told);
    }
}

#[tokio::test]
async fn a_damaged_bundled_pack_is_not_offered() {
    let mut world = World::new().await;
    world.set("engine.auto_update", json!(false)).await;
    world.publish_list(1, &[]);
    world.engine.refuses.lock().unwrap().insert(BUNDLED.into());
    *world.engine.active.lock().unwrap() = None;

    world.updates.check(Asked::Click).await.unwrap();

    assert_eq!(world.engine.active(), None);
    assert_eq!(world.updates.packs().await.unwrap().available, None);
    assert!(world.told().is_empty());
}

#[tokio::test]
async fn a_pack_that_comes_back_was_not_replaced() {
    let mut world = World::new().await;
    world.publish_list(1, &[json!({ "id": BUNDLED, "state": "revoked" })]);
    world.updates.check(Asked::Timer).await.unwrap();
    assert_eq!(world.engine.active(), None);

    world.publish_list(2, &[]);
    world.updates.check(Asked::Timer).await.unwrap();
    assert_eq!(world.active(), BUNDLED);
    assert!(world.told().is_empty());
}

#[tokio::test]
async fn a_withdrawn_pack_is_stopped_before_another_one_is_downloaded() {
    let mut world = with_a_withdrawn_pack_alone().await;
    let script = world.withhold(NEW);

    let failed = world.updates.check(Asked::Timer).await;
    assert!(matches!(
        failed,
        Err(UpdatesError::PackInstallFailed { .. })
    ));
    assert_eq!(world.engine.active(), None);
    assert!(world.told().is_empty());

    world.publish(&format!("/{NEW}/ani-cli"), script);
    // Nothing that is not a check gets a pack.
    for asked in [Asked::SourceInUse, Asked::Banner] {
        world.updates.check(asked).await.unwrap();
        assert_eq!(world.engine.active(), None);
    }
    assert!(world.told().is_empty());
    for told in [vec!["updates.pack_withdrawn"], vec![]] {
        world.updates.check(Asked::Timer).await.unwrap();
        assert_eq!(world.active(), NEW);
        assert_eq!(world.told(), told);
    }
}

#[tokio::test]
async fn the_user_hears_that_a_pack_was_withdrawn_also_after_a_download() {
    let mut world = with_a_withdrawn_pack_alone().await;
    world.updates.check(Asked::Timer).await.unwrap();
    assert_eq!(world.active(), NEW);
    assert_eq!(world.told(), ["updates.pack_withdrawn"]);
}

#[tokio::test]
async fn an_installation_that_failed_is_not_repeated_behind_the_user() {
    let world = World::new().await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, &[entry]);
    world.withhold(NEW);
    let path = format!("/{NEW}/ani-cli");
    world.updates.check(Asked::Timer).await.unwrap_err();
    let before = world.requests(&path).await;

    for asked in [Asked::SourceInUse, Asked::Banner, Asked::SourceInUse] {
        world.updates.check(asked).await.unwrap();
    }
    assert_eq!(world.requests(&path).await, before);
    // One click is one attempt.
    world.updates.install(NEW).await.unwrap_err();
    assert_eq!(world.requests(&path).await, 2 * before);
}

#[tokio::test]
async fn a_failed_installation_does_not_keep_a_withdrawn_pack_running() {
    let mut world = World::new().await;
    let (mut old, mut new) = (
        world.entry(NEW, "2026-12-01T00:00:00Z"),
        world.entry(NEWER, "2026-12-02T00:00:00Z"),
    );
    world.publish_list(1, std::slice::from_ref(&old));
    world.updates.check(Asked::Click).await.unwrap();
    assert_eq!(world.active(), NEW);
    world.told();

    (old["state"], new["state"]) = (json!("revoked"), json!("revoked"));
    world.publish_list(2, &[old, new]);
    let refused = world.updates.install(NEWER).await;
    assert!(matches!(refused, Err(UpdatesError::PackUnknown(_))));
    assert_eq!(world.active(), BUNDLED);
    assert_eq!(world.told(), ["updates.pack_withdrawn"]);
}

#[tokio::test]
async fn only_the_newest_pack_is_installed_and_an_older_one_is_pinned() {
    let world = World::new().await;
    world.set("engine.auto_update", json!(false)).await;
    let mut old = world.entry(NEW, "2026-12-01T00:00:00Z");
    old["state"] = json!("superseded");
    let new = world.entry(NEWER, "2026-12-02T00:00:00Z");
    world.publish_list(1, &[old, new]);

    let refused = world.updates.install(NEW).await;
    assert!(matches!(refused, Err(UpdatesError::PackNotNewest(_))));
    assert_eq!(world.requests(&format!("/{NEW}/ani-cli")).await, 0);
    assert_eq!(world.installed().await, [BUNDLED]);

    world.updates.use_pack(Some(NEW)).await.unwrap();
    world.updates.check(Asked::Click).await.unwrap();
    assert_eq!(world.active(), NEW);
}

#[tokio::test]
async fn the_newer_pack_of_a_new_build_is_tested_once() {
    let mut world = World::new().await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, &[entry]);
    world.updates.check(Asked::Click).await.unwrap();
    assert_eq!(world.tests(), [NEW]);

    // The engine runs the signed pack, so it has never written a row for this one.
    let keys = world.signing.keys();
    world
        .restart_as(keys, |parts| {
            parts.bundled = Bundled {
                info: info_of(NEWER),
                released_at: i64::MAX,
            };
        })
        .await;
    for _ in 0..2 {
        world.updates.check(Asked::SourceInUse).await.unwrap();
        assert_eq!(world.tests(), [NEW, NEWER]);
        assert_eq!(world.active(), NEWER);
    }
}

#[tokio::test]
async fn a_pin_holds_until_its_pack_is_withdrawn() {
    let mut world = World::new().await;
    let mut old = world.entry(NEW, "2026-12-01T00:00:00Z");
    old["state"] = json!("superseded");
    let new = world.entry(NEWER, "2026-12-02T00:00:00Z");
    world.publish_list(1, &[old.clone(), new.clone()]);
    world.updates.refresh_list().await.unwrap();

    // Not installed yet, and used without a test.
    world.updates.use_pack(Some(NEW)).await.unwrap();
    assert_eq!((world.active().as_str(), world.tests().len()), (NEW, 0));
    world.updates.check(Asked::Click).await.unwrap();
    assert_eq!(world.active(), NEW);
    let status = world.updates.packs().await.unwrap();
    assert!(
        status
            .packs
            .iter()
            .any(|pack| pack.id == NEW && pack.pinned && pack.active)
    );

    old["state"] = json!("revoked");
    world.publish_list(2, &[old, new]);
    world.told();
    world.updates.check(Asked::Click).await.unwrap();
    assert_eq!(world.active(), NEWER);
    assert_eq!(world.settings.current().engine_pinned_pack, None);
    assert_eq!(
        world.told()[..2],
        ["updates.pin_removed", "updates.pack_withdrawn"]
    );
}

#[tokio::test]
async fn installing_the_newest_pack_takes_the_pin_away_once_it_is_there() {
    let world = World::new().await;
    world.set("engine.auto_update", json!(false)).await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, &[entry]);
    world.updates.use_pack(Some(BUNDLED)).await.unwrap();
    let pin = || world.settings.current().engine_pinned_pack.clone();

    let script = world.withhold(NEW);
    let refused = world.updates.install(NEW).await;
    assert!(matches!(
        refused,
        Err(UpdatesError::PackInstallFailed { .. })
    ));
    assert_eq!(
        (world.active(), pin()),
        (BUNDLED.into(), Some(BUNDLED.into()))
    );

    world.publish(&format!("/{NEW}/ani-cli"), script);
    world.updates.install(NEW).await.unwrap();
    assert_eq!((world.active(), pin()), (NEW.into(), None));
    let packs = world.updates.packs().await.unwrap().packs;
    let new = packs.iter().find(|pack| pack.id == NEW).unwrap();
    assert!(new.activated_at.is_some());
    assert_eq!(world.tests(), [NEW]);
}

#[tokio::test]
async fn taking_the_pin_away_goes_back_to_the_newest() {
    let world = World::new().await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, &[entry]);
    world.updates.use_pack(Some(BUNDLED)).await.unwrap();
    world.updates.check(Asked::Click).await.unwrap();
    assert_eq!(world.active(), BUNDLED);

    world.updates.use_pack(None).await.unwrap();
    assert_eq!((world.active().as_str(), world.tests().len()), (NEW, 1));
}

/// The health banner goes only when something has just shown that the source works.
#[tokio::test]
async fn only_a_test_of_now_speaks_for_a_pack() {
    let world = World::new().await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, &[entry]);
    world.updates.check(Asked::Click).await.unwrap();
    assert_eq!(world.engine.passed.lock().unwrap().last(), Some(&true));
    world.updates.use_pack(Some(BUNDLED)).await.unwrap();
    world.engine.banner.send_replace(true);

    world.updates.use_pack(None).await.unwrap();
    assert_eq!((world.active().as_str(), world.tests().len()), (NEW, 1));
    assert_eq!(world.engine.passed.lock().unwrap().last(), Some(&false));
}

#[tokio::test]
async fn a_pack_the_engine_does_not_take_is_not_pinned() {
    let world = World::new().await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, &[entry]);
    world.updates.refresh_list().await.unwrap();
    world.engine.refuses.lock().unwrap().insert(NEW.into());

    let refused = world.updates.use_pack(Some(NEW)).await;
    assert!(matches!(
        refused,
        Err(UpdatesError::PackInstallFailed { .. })
    ));
    assert_eq!(world.settings.current().engine_pinned_pack, None);
    assert_eq!(world.active(), BUNDLED);
}

#[tokio::test]
async fn with_updates_off_a_pack_is_offered_once_and_installed_on_request() {
    let mut world = World::new().await;
    world.set("engine.auto_update", json!(false)).await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, &[entry]);

    for asked in [Asked::Timer, Asked::Click, Asked::Timer] {
        world.updates.check(asked).await.unwrap();
    }
    assert_eq!(world.told(), [format!("available {NEW}")]);
    assert_eq!(world.installed().await, [BUNDLED]);
    let status = world.updates.packs().await.unwrap();
    assert_eq!(status.available.unwrap().version, "2.0.0");

    world.updates.install(NEW).await.unwrap();
    assert_eq!((world.active().as_str(), world.tests().len()), (NEW, 1));
    assert_eq!(world.updates.packs().await.unwrap().available, None);
}

#[tokio::test]
async fn the_list_alone_can_be_fetched() {
    let world = World::new().await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, &[entry]);
    let mut state = world.updates.list();
    assert_eq!(state.borrow().last, None);

    world.updates.refresh_list().await.unwrap();
    assert_eq!(state.borrow_and_update().last, Some(Ok(())));
    assert!(state.borrow().list.is_some());
    assert_eq!(world.installed().await, [BUNDLED]);
    assert_eq!(world.requests(&format!("/{NEW}/ani-cli")).await, 0);
    assert!(world.tests().is_empty());
}

#[tokio::test]
async fn an_older_list_changes_nothing_also_after_a_restart() {
    let mut world = World::new().await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(5, &[entry]);
    world.updates.check(Asked::Timer).await.unwrap();
    world.publish_list(4, &[]);

    for _ in 0..2 {
        let refused = world.updates.check(Asked::Timer).await;
        assert!(matches!(refused, Err(UpdatesError::ManifestRollback)));
        assert_eq!(world.updates.for_engine().packs.len(), 1);
        world.restart(world.signing.keys()).await;
    }
}

#[tokio::test]
async fn a_build_with_a_higher_lowest_number_keeps_the_stored_list() {
    let mut world = World::new().await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(5, &[entry]);
    world.updates.check(Asked::Click).await.unwrap();
    assert_eq!(world.active(), NEW);

    let keys = world.signing.keys();
    world
        .restart_as(keys, |parts| parts.lowest_sequence = 9)
        .await;
    assert_eq!(world.updates.for_engine().packs.len(), 1);
    // The same list again: the number counts for what is fetched.
    let refused = world.updates.check(Asked::Timer).await;
    assert!(matches!(refused, Err(UpdatesError::ManifestRollback)));
    assert_eq!(world.active(), NEW);
}

#[tokio::test]
async fn the_spare_key_retires_the_current_one() {
    let mut world = World::new().await;
    let sign = |world: &World, key, sequence| world.signing.sign(key, &list(sequence, &[]));
    world.publish("/first", sign(&world, SignedBy::Current, 900));
    world.updates.refresh_list().await.unwrap();
    world.publish("/first", sign(&world, SignedBy::Spare, 6));
    world.updates.refresh_list().await.unwrap();
    world.restart(world.signing.keys()).await;
    world.publish("/first", sign(&world, SignedBy::Current, 901));

    let refused = world.updates.refresh_list().await;
    assert!(matches!(refused, Err(UpdatesError::SignatureInvalid)));

    // The next version has the spare as its current key and a new spare. The list stays.
    let next = ThrowawayKeys::default();
    let line = |keys: &ThrowawayKeys| keys.line(SignedBy::Spare);
    world
        .restart(Keys::new(&line(&world.signing), &line(&next)))
        .await;
    let kept = world.updates.list().borrow().list.clone().unwrap();
    assert_eq!(
        (kept.manifest.sequence, kept.signed_by),
        (6, SignedBy::Current)
    );
    // One without that key does not trust it.
    world.restart(next.keys()).await;
    assert!(world.updates.list().borrow().list.is_none());
}

#[tokio::test]
async fn a_click_asks_every_place() {
    let world = World::new().await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, &[]);
    let newer = world.signing.sign(SignedBy::Current, &list(2, &[entry]));
    world.publish("/second", newer);

    world.updates.check(Asked::Timer).await.unwrap();
    assert_eq!(world.requests("/second").await, 0);
    world.updates.check(Asked::Click).await.unwrap();
    assert_eq!(world.active(), NEW);
}

#[tokio::test]
async fn the_next_place_is_asked_when_one_gives_nothing_usable() {
    let world = World::new().await;
    world.publish("/first", b"<html></html>".to_vec());
    let refused = world.updates.check(Asked::Timer).await;
    // That something was wrong says more than that the other place is not there.
    assert!(matches!(refused, Err(UpdatesError::SignatureInvalid)));

    let signed = world.signing.sign(SignedBy::Current, &list(1, &[]));
    world.publish("/second", signed);
    world.updates.check(Asked::Timer).await.unwrap();
}

#[tokio::test]
async fn without_a_connection_everything_stays() {
    let world = World::new().await;
    let refused = world.updates.check(Asked::Click).await;
    assert!(matches!(refused, Err(UpdatesError::ManifestUnreachable(_))));
    let status = world.updates.packs().await.unwrap();
    assert_eq!(
        status.check_error.unwrap().code,
        "updates.manifest_unreachable"
    );
    assert_eq!((status.checked_at, status.checked_recently), (None, false));

    world.updates.set_client(None);
    assert!(world.updates.check(Asked::Click).await.is_err());
    assert_eq!(world.active(), BUNDLED);
}

#[tokio::test]
async fn a_build_without_keys_asks_for_no_list() {
    let mut world = World::new().await;
    world.publish_list(1, &[]);
    world.restart(Keys::new("", "")).await;
    assert!(world.updates.check(Asked::Click).await.is_err());
    assert_eq!(world.requests("/first").await, 0);
    // Nor does it say that a check has failed.
    let status = world.updates.packs().await.unwrap();
    assert_eq!((status.can_check, status.check_error), (false, None));
    assert_eq!(status.checked_at, None);
}

#[tokio::test]
async fn a_wrong_file_leaves_nothing_behind() {
    let world = World::new().await;
    let mut entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    entry["bridge"]["sha256"] = json!("0".repeat(64));
    world.publish_list(1, &[entry]);

    let refused = world.updates.check(Asked::Click).await;
    assert!(matches!(
        refused,
        Err(UpdatesError::PackChecksumMismatch(_))
    ));
    assert_eq!(world.installed().await, [BUNDLED]);
    assert_eq!(std::fs::read_dir(world.packs()).unwrap().count(), 0);
}

#[tokio::test]
async fn a_damaged_or_half_installed_pack_is_installed_again() {
    let mut world = World::new().await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, &[entry]);
    world.updates.check(Asked::Click).await.unwrap();
    let script = world.packs().join(NEW).join("ani-cli");
    std::fs::write(&script, "changed").unwrap();

    world.updates.check(Asked::Timer).await.unwrap();
    assert_eq!(
        std::fs::read(&script).unwrap(),
        b"script of 2.0.0-made-up-1"
    );
    // Its test still counts: the files are the ones that passed.
    assert_eq!((world.active().as_str(), world.tests().len()), (NEW, 1));

    // A folder without a row, and one that was never finished.
    world.database.delete_pack(NEW).await.unwrap();
    std::fs::create_dir(world.packs().join(".new-x")).unwrap();
    world.restart(world.signing.keys()).await;
    assert!(!world.packs().join(".new-x").exists());
    world.updates.check(Asked::Timer).await.unwrap();
    assert_eq!(world.installed().await, [BUNDLED, NEW]);
}

#[tokio::test]
async fn packs_that_are_not_needed_go() {
    let world = World::new().await;
    let mut entries = Vec::new();
    for (at, id) in [(1, "2.0.0-x"), (2, "3.0.0-x"), (3, "4.0.0-x")] {
        for entry in &mut entries {
            let entry: &mut Value = entry;
            entry["state"] = json!("superseded");
        }
        entries.push(world.entry(id, &format!("2026-12-0{at}T00:00:00Z")));
        world.publish_list(at, &entries);
        world.updates.check(Asked::Click).await.unwrap();
    }
    assert_eq!(world.active(), "4.0.0-x");
    assert_eq!(world.installed().await, [BUNDLED, "3.0.0-x", "4.0.0-x"]);
    assert!(!world.packs().join("2.0.0-x").exists());

    for needed in [BUNDLED, "4.0.0-x"] {
        let refused = world.updates.remove(needed).await;
        assert!(
            matches!(refused, Err(UpdatesError::PackInUse(_))),
            "{needed}"
        );
    }
    let refused = world.updates.remove("2.0.0-x").await;
    assert!(matches!(refused, Err(UpdatesError::PackUnknown(_))));
    world.updates.remove("3.0.0-x").await.unwrap();
    assert!(!world.packs().join("3.0.0-x").exists());
}

/// The clean-up deletes the folder of every pack that is not needed, and the names come from the
/// database.
#[tokio::test]
async fn a_row_with_a_strange_name_deletes_nothing() {
    let world = World::new().await;
    let kept = world.packs().join("kept");
    let outside = world.folder.path().join("outside");
    for folder in [&kept, &outside] {
        std::fs::create_dir_all(folder).unwrap();
    }
    for id in ["", "..", ".", "../outside", outside.to_str().unwrap()] {
        let row = row_of(id, "signed");
        world.database.add_pack(&row).await.unwrap();
    }

    world.updates.check(Asked::Click).await.unwrap_err();
    assert!(kept.exists() && outside.exists());
    assert_eq!(world.installed().await, [BUNDLED]);

    let row = row_of("..", "signed");
    world.database.add_pack(&row).await.unwrap();
    world.updates.remove("..").await.unwrap_err();
    assert!(kept.exists() && outside.exists());
}

#[tokio::test]
async fn the_page_sees_every_pack() {
    let world = World::new().await;
    let mut old = world.entry(NEW, "2026-12-01T00:00:00Z");
    old["state"] = json!("superseded");
    let mut too_new = world.entry(NEWER, "2026-12-03T00:00:00Z");
    too_new["min_app_version"] = json!("0.2.0");
    let gone = json!({ "id": "0.9.0-x", "state": "revoked" });
    world
        .database
        .add_pack(&row_of("0.9.0-x", "signed"))
        .await
        .unwrap();
    world.publish_list(1, &[old, too_new, gone]);
    world.updates.refresh_list().await.unwrap();

    let status = world.updates.packs().await.unwrap();
    let packs: Vec<_> = status
        .packs
        .iter()
        .map(|pack| (pack.id.as_str(), pack.state, pack.installed, pack.removable))
        .collect();
    assert_eq!(
        packs,
        [
            (NEW, PackState::Superseded, false, false),
            (BUNDLED, PackState::Unlisted, true, false),
            ("0.9.0-x", PackState::Revoked, true, true),
        ]
    );
    assert_eq!(status.needs_app.unwrap().version, "0.2.0");
    assert_eq!(status.list_date, Some(1_796_083_200));
    assert!(status.checked_recently && status.checked_at.is_some());
    let refused = world.updates.install(NEWER).await;
    assert!(matches!(
        refused,
        Err(UpdatesError::PackNeedsNewerApp { .. })
    ));
}

#[tokio::test]
async fn new_messages_are_told_once() {
    let mut world = World::new().await;
    for sequence in [1, 2] {
        let mut full = list(sequence, &[]);
        full["messages"] = json!([{ "id": "a", "level": "info", "text": { "en": "x" } }]);
        world.publish("/first", world.signing.sign(SignedBy::Current, &full));
        world.updates.check(Asked::Timer).await.unwrap();
    }
    assert_eq!(world.told(), ["1 messages"]);
    assert_eq!(world.updates.messages().len(), 1);
}

/// The clock moves by hand, so that no wait for the server or the database counts as idle.
async fn pass(time: Duration) {
    tokio::time::pause();
    tokio::time::advance(time).await;
    tokio::time::resume();
}

#[tokio::test]
async fn the_task_checks_at_once_and_at_each_interval() {
    let world = World::new().await;
    world.publish_list(1, &[]);
    let mut state = world.updates.list();
    let updates = world.updates.clone();
    let task = tokio::spawn(async move { updates.run().await });

    // From here on every change is the end of an attempt: the list itself stays the same.
    state.wait_for(|state| state.last.is_some()).await.unwrap();
    for count in 2..=4 {
        pass(5 * HOUR).await;
        assert!(!state.has_changed().unwrap());
        pass(HOUR).await;
        state.changed().await.unwrap();
        assert_eq!(world.requests("/first").await, count);
    }
    assert!(world.tests().is_empty());
    task.abort();
}

#[tokio::test]
async fn the_task_tests_behind_the_user_and_follows_the_banner_and_the_setting() {
    let mut world = World::new().await;
    world.set("engine.auto_update", json!(false)).await;
    let first = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, std::slice::from_ref(&first));
    let updates = world.updates.clone();
    let task = tokio::spawn(async move { updates.run().await });
    let told = async |world: &mut World| name(world.changes.recv().await.unwrap());
    assert_eq!(told(&mut world).await, format!("available {NEW}"));

    // With the setting on it is installed, and waits for the user.
    world.set("engine.auto_update", json!(true)).await;
    world.updates.settings_changed();
    while !world.installed().await.contains(&NEW.to_owned()) {
        tokio::task::yield_now().await;
    }
    let mut tested = world.engine.tested.subscribe();
    world.engine.used.send_replace(());
    tested.changed().await.unwrap();
    assert_eq!(told(&mut world).await, "updates.engine_updated");
    assert_eq!(world.tests(), [NEW]);

    // When nothing works any more, the next one takes over without a test.
    let second = world.entry(NEWER, "2026-12-02T00:00:00Z");
    world.publish_list(2, &[first, second]);
    world.updates.check(Asked::Timer).await.unwrap();
    assert_eq!(world.active(), NEW);
    world.engine.banner.send_replace(true);
    assert_eq!(told(&mut world).await, "updates.engine_updated");
    assert_eq!((world.active().as_str(), world.tests().len()), (NEWER, 1));
    task.abort();
}
