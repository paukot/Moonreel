// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used, clippy::panic)]

//! The whole engine over a made-up source that answers in both engine modes. The clock is the
//! real one, because the database needs it, so each start after the first takes a second.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, SourceRef, SourceRefKind, SourceShow};
use moonreel_common::pack::PackOrigin;
use moonreel_engine::bundled::PackFolders;
use moonreel_engine::env::EngineEnv;
use moonreel_engine::pack::{Bundled, BundledBridge, BundledScript, ListedPack, PackList};
use moonreel_engine::runner::Runner;
use moonreel_engine::service::{EngineParts, EngineService};
use moonreel_engine::{
    Engine, EngineError, EngineHealth, EngineMode, HealthStep, LimitedBy, ModeScope, Operation,
    SearchOpts, Shows, StartedBy, StepOutcome, Verdict, WantedShow,
};
use moonreel_storage::{Database, Guess, GuessOutcome, LibraryRules, PackRow, StoredSource, Word};
use moonreel_tools::discovery::{Discovery, Tool};
use moonreel_tools::process::{Arg, Output, Process, ProcessError, Processes};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::time::Duration;
use tempfile::TempDir;
use tokio::sync::{Notify, Semaphore};
use tokio_util::sync::CancellationToken;

const SCRIPT: &str = "#!/bin/sh\nagent=\"From/1 (the script)\"\n";
const BRIDGE: &str = "#!/bin/sh\n# bridge\n";

fn hash(text: &str) -> String {
    hex::encode(Sha256::digest(text))
}

/// What the source knows, and how the pack behaves.
struct Site {
    shows: Vec<(u32, &'static str)>,
    /// What fallback mode finds for these queries instead.
    found_for: Vec<(&'static str, Vec<(u32, &'static str)>)>,
    episodes: &'static str,
    /// The shows whose list is another one.
    own_episodes: Vec<(u32, &'static str)>,
    bridge_fits: bool,
    /// The bridge passes its self-test and fits even so not.
    fits_offline_only: bool,
    /// Ends every run but the self-test with this message.
    broken: Option<&'static str>,
    /// The same for searches alone.
    broken_search: Option<&'static str>,
    /// The next run waits until it is cancelled or let go on.
    hangs: bool,
    /// How the links begin.
    scheme: &'static str,
}

impl Site {
    fn episodes_of(&self, id: u32) -> Vec<&'static str> {
        let own = self.own_episodes.iter().find(|(show, _)| *show == id);
        own.map_or(self.episodes, |(_, episodes)| episodes)
            .split_whitespace()
            .collect()
    }
}

struct FakeSource {
    site: Mutex<Site>,
    started: Mutex<Vec<String>>,
    /// The folder of the pack that ran last.
    pack: Mutex<String>,
    /// What the last run got.
    env: Mutex<HashMap<OsString, OsString>>,
    waiting: Notify,
    /// Ends the wait of a run that hangs.
    go_on: Notify,
}

impl FakeSource {
    /// A variable of the last run.
    fn variable(&self, name: &str) -> Option<OsString> {
        self.env.lock().unwrap().get(OsStr::new(name)).cloned()
    }

    /// The runs since the last call.
    fn started(&self) -> Vec<String> {
        std::mem::take(&mut *self.started.lock().unwrap())
    }
}

fn exit(code: i32, stdout: String, stderr: &str) -> Output {
    Output {
        code: Some(code),
        stdout: stdout.into(),
        stderr: stderr.into(),
    }
}

/// One answer of the bridge: a header, the records, the trailer.
fn records(operation: &str, records: &[String]) -> Output {
    let mut text = format!("MRB\t1\t{operation}\t1\n");
    for record in records {
        text += record;
        text.push('\n');
    }
    text += &format!("END\t{}\n", records.len());
    exit(0, text, "")
}

fn bridge(site: &Site, args: &[&str]) -> Output {
    if !site.bridge_fits {
        return exit(70, String::new(), "");
    }
    if args[0] == "selftest" {
        let lines = ["OK\tmade-up\tlinks", "UA\tFrom/2 (the bridge)"];
        return records("selftest", &lines.map(String::from));
    }
    if site.fits_offline_only {
        return exit(70, String::new(), "");
    }
    if let Some(message) = site.broken {
        return exit(1, String::new(), message);
    }
    match args[0] {
        "search" => {
            let shows = site.shows.iter();
            let line = |(id, title): &(u32, &str)| format!("R\ttoken-{id}\t{id}\t\t{title}");
            records("search", &shows.map(line).collect::<Vec<_>>())
        }
        "episodes" => {
            let id = args[1].trim_start_matches("token-").parse().unwrap();
            let lines = site.episodes_of(id).into_iter();
            let lines: Vec<_> = lines.map(|number| format!("E\t{number}")).collect();
            records("episodes", &lines)
        }
        _ => {
            let url = format!("https://example.invalid/{}/{}", args[1], args[2]);
            records("links", &[format!("L\t720p\tA\t{url}\t\t\t1\t\t")])
        }
    }
}

fn fallback(site: &Site, args: &[&str], env: &HashMap<OsString, OsString>) -> Output {
    let own = site
        .found_for
        .iter()
        .find(|(query, _)| args.last() == Some(query));
    let shows = own.map_or(&site.shows, |(_, shows)| shows);
    let stopped = |message: &str| exit(1, String::new(), message);
    if let Some(message) = site.broken {
        return stopped(message);
    }
    let option = |name: &str| {
        let at = args.iter().position(|arg| *arg == name)?;
        Some(args[at + 1])
    };
    let menu = |prompt: &str, lines: Vec<String>, message: &str| {
        let text = format!("PROMPT\t{prompt}: \n{}\n", lines.join("\n"));
        fs::write(&env[&OsString::from("MOONREEL_CAPTURE")], text).unwrap();
        stopped(message)
    };
    let index = option("-S");
    if index.is_none()
        && let Some(message) = site.broken_search
    {
        return stopped(message);
    }
    // As the script does it, a list of one is not offered in a menu.
    let Some(index) = index.or((shows.len() == 1).then_some("1")) else {
        let listed = shows.iter().enumerate();
        let line = |(at, (_, title)): (usize, &(u32, &str))| format!("{} {title}", at + 1);
        return menu(
            "Select anime",
            listed.map(line).collect(),
            "Invalid anime selection",
        );
    };
    let Some((id, title)) = shows.get(index.parse::<usize>().unwrap() - 1) else {
        return stopped("Invalid anime selection");
    };
    let episodes = site.episodes_of(*id);
    if episodes.is_empty() {
        return stopped("Episodes not released yet!");
    }
    let only = (episodes.len() == 1).then(|| episodes[0]);
    let Some(episode) = option("-e").or(only) else {
        return menu(
            "Select episode",
            episodes.into_iter().map(String::from).collect(),
            "Invalid episode selection",
        );
    };
    if !episodes.contains(&episode) {
        return stopped("Invalid episode!");
    }
    let history = Path::new(&env[&OsString::from("ANI_CLI_HIST_DIR")]).join("ani-hsts");
    fs::write(history, format!("{episode}\tal:{id}\t{title}\n")).unwrap();
    let scheme = site.scheme;
    let link = format!("720p A >{scheme}://example.invalid/{id}/{episode}|||1||");
    exit(0, format!("All links:\n{link}\nSelected link:\nx\n"), "")
}

#[async_trait]
impl Runner for FakeSource {
    async fn run(
        &self,
        process: Process,
        cancel: &CancellationToken,
    ) -> Result<Output, ProcessError> {
        let args: Vec<_> = process.args.iter().map(text).collect();
        let is_bridge = args[0].ends_with("moonreel-bridge.sh");
        let folder = Path::new(&args[0]).parent().unwrap().file_name().unwrap();
        *self.pack.lock().unwrap() = folder.to_str().unwrap().into();
        let rest: Vec<_> = args[if is_bridge { 2 } else { 1 }..]
            .iter()
            .map(|arg| &**arg)
            .collect();
        let name = if is_bridge { "bridge" } else { "fallback" };
        *self.env.lock().unwrap() = process.env.iter().cloned().collect();
        self.started
            .lock()
            .unwrap()
            .push(format!("{name} {}", rest.join(" ")));
        if std::mem::take(&mut self.site.lock().unwrap().hangs) {
            self.waiting.notify_one();
            tokio::select! {
                () = cancel.cancelled() => return Err(ProcessError::Cancelled),
                () = self.go_on.notified() => {}
            }
        }
        let site = self.site.lock().unwrap();
        if !is_bridge {
            assert_only_stand_ins(&process);
        }
        Ok(if is_bridge {
            bridge(&site, &rest)
        } else {
            fallback(&site, &rest, &process.env.into_iter().collect())
        })
    }
}

/// What is first on PATH was made for this run and holds nothing else.
fn assert_only_stand_ins(process: &Process) {
    let (_, path) = process.env.iter().find(|(name, _)| name == "PATH").unwrap();
    let first = std::env::split_paths(path).next().unwrap();
    assert!(first.starts_with(&process.folder), "{first:?}");
    let files = fs::read_dir(first).unwrap();
    let mut names: Vec<_> = files.map(|file| file.unwrap().file_name()).collect();
    names.sort();
    assert_eq!(names, ["dmenu", "rofi"]);
}

fn text(arg: &Arg) -> String {
    match arg {
        Arg::Plain(value) => value.to_string_lossy().into_owned(),
        Arg::Query(value) | Arg::Title(value) | Arg::User(value) | Arg::Stream(value) => {
            value.clone()
        }
    }
}

/// What the catalog would say.
struct FakeShows {
    database: Database,
    titles: Mutex<Vec<&'static str>>,
    /// The results that surely are the show, whichever is asked about.
    sure: Mutex<Vec<&'static str>>,
    corrected: Mutex<Vec<(u32, u32, SourceShow)>>,
    /// Told when a correction begins, which then waits for a permit.
    began: Notify,
    may_go_on: Semaphore,
}

#[async_trait]
impl Shows for FakeShows {
    async fn titles(&self, _: AnilistId) -> Vec<String> {
        let titles = self.titles.lock().unwrap();
        titles.iter().map(ToString::to_string).collect()
    }

    async fn find(&self, _: AnilistId, titles: &[String]) -> Option<usize> {
        let sure = self.sure.lock().unwrap();
        titles
            .iter()
            .position(|title| sure.contains(&title.as_str()))
    }

    async fn correct(&self, from: AnilistId, to: AnilistId, show: &SourceShow) {
        self.began.notify_one();
        self.may_go_on.acquire().await.unwrap().forget();
        let rules = LibraryRules {
            auto_add: true,
            auto_complete: true,
        };
        let word = Word::Source(show);
        let moved = self
            .database
            .move_show(from, to, "made-up", word, rules, 9)
            .await;
        assert!(moved.unwrap());
        let correction = (from.0, to.0, show.clone());
        self.corrected.lock().unwrap().push(correction);
    }
}

struct Fixture {
    discovery: Arc<Discovery>,
    shows: Arc<FakeShows>,
    folder: TempDir,
    source: Arc<FakeSource>,
    bundled: Bundled,
    database: Database,
}

impl Fixture {
    /// The app's resources hold a bundled pack, and nothing is installed yet.
    async fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let database = Database::open(&folder.path().join("test.db"))
            .await
            .unwrap();
        // A shell that is never run: the fake source answers instead.
        let sh = folder.path().join("sh");
        fs::write(&sh, "").unwrap();
        let fixture = Self {
            discovery: Arc::new(Discovery::new(
                Processes::default(),
                OsString::new(),
                Vec::new(),
                folder.path().join("checks"),
                HashMap::from([(Tool::Sh, sh)]),
            )),
            shows: Arc::new(FakeShows {
                database: database.clone(),
                titles: Mutex::default(),
                sure: Mutex::default(),
                corrected: Mutex::default(),
                began: Notify::new(),
                may_go_on: Semaphore::new(1),
            }),
            source: Arc::new(FakeSource {
                site: Mutex::new(Site {
                    shows: vec![(1, "First Show"), (2, "Second Show"), (3, "Third Show")],
                    episodes: "1 2 2.5",
                    found_for: Vec::new(),
                    own_episodes: Vec::new(),
                    bridge_fits: true,
                    fits_offline_only: false,
                    broken: None,
                    broken_search: None,
                    hangs: false,
                    scheme: "https",
                }),
                started: Mutex::default(),
                pack: Mutex::default(),
                env: Mutex::default(),
                waiting: Notify::new(),
                go_on: Notify::new(),
            }),
            bundled: Bundled {
                id: "1-made-up-1".into(),
                ani_cli_version: "1".into(),
                ani_cli_commit: "0123".into(),
                provider: "made-up".into(),
                mode_scope: ModeScope::Links,
                ani_cli: BundledScript {
                    sha256: hash(SCRIPT),
                },
                bridge: BundledBridge {
                    protocol: 1,
                    sha256: hash(BRIDGE),
                },
                released_at: "2026-12-01T00:00:00Z".into(),
                min_app_version: "0.1.0".into(),
                selftest_title: "a well-known show".into(),
            },
            database,
            folder,
        };
        fixture.write_resource(SCRIPT, BRIDGE);
        fixture
    }

    fn write_resource(&self, script: &str, bridge: &str) {
        let list = &self.bundled;
        let description = json!({
            "id": list.id, "ani_cli_version": list.ani_cli_version,
            "ani_cli_commit": list.ani_cli_commit, "ani_cli_sha256": hash(script),
            "provider": list.provider, "bridge_protocol": 1, "bridge_sha256": hash(bridge),
            "mode_scope": "links", "min_app_version": list.min_app_version,
            "origin": "bundled", "installed_at": "2026-12-26T00:00:00Z"
        });
        write_pack(
            &self.path("resources").join(&list.id),
            script,
            Some(bridge),
            &description,
        );
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn installed(&self, file: &str) -> PathBuf {
        self.path("packs").join(&self.bundled.id).join(file)
    }

    async fn start(&self) -> EngineService {
        self.start_with(PackList::default()).await
    }

    async fn start_with(&self, listed: PackList) -> EngineService {
        self.start_as(listed, false).await
    }

    async fn start_as(&self, listed: PackList, force_fallback: bool) -> EngineService {
        EngineService::start(EngineParts {
            runner: self.source.clone(),
            database: self.database.clone(),
            discovery: self.discovery.clone(),
            env: EngineEnv {
                scratch: self.path("scratch"),
                ..EngineEnv::default()
            },
            folders: PackFolders {
                resources: self.path("resources"),
                installed: self.path("packs"),
            },
            bundled: self.bundled.clone(),
            listed,
            shows: self.shows.clone(),
            force_fallback,
        })
        .await
    }

    /// Installs a second pack, as a signed list would bring it, and gives that list.
    async fn install_listed(&self, bridge: Option<&str>) -> PackList {
        let bridge_sha256 = bridge.map(hash);
        let description = json!({
            "id": NEWER, "ani_cli_version": "2", "ani_cli_commit": "4567",
            "ani_cli_sha256": hash(NEWER_SCRIPT), "provider": "made-up",
            "bridge_protocol": bridge.map(|_| 1), "bridge_sha256": bridge_sha256,
            "mode_scope": "links", "min_app_version": "0.1.0", "origin": "signed",
            "installed_at": "2026-12-26T00:00:00Z"
        });
        let folder = self.path("packs").join(NEWER);
        write_pack(&folder, NEWER_SCRIPT, bridge, &description);
        PackList {
            packs: vec![ListedPack {
                id: NEWER.into(),
                ani_cli_sha256: hash(NEWER_SCRIPT),
                bridge_sha256,
                selftest_title: "another show".into(),
            }],
            ..PackList::default()
        }
    }

    fn last_pack(&self) -> String {
        self.source.pack.lock().unwrap().clone()
    }

    /// An engine whose bridge has already turned out not to fit.
    async fn start_in_fallback(&self) -> EngineService {
        self.site().bridge_fits = false;
        let engine = self.start().await;
        assert_eq!(engine.status().mode, Some(EngineMode::Fallback));
        self.source.started();
        engine
    }

    fn site(&self) -> std::sync::MutexGuard<'_, Site> {
        self.source.site.lock().unwrap()
    }

    /// Operation, mode and outcome, oldest first.
    async fn health(&self) -> Vec<String> {
        let rows = self.database.health(100).await.unwrap();
        let line = |row: moonreel_storage::HealthRow| {
            assert!(row.show_key.is_some_and(|key| key.len() == 16));
            format!("{} {} {}", row.op, row.mode, row.outcome)
        };
        rows.into_iter().rev().map(line).collect()
    }
}

fn write_pack(folder: &Path, script: &str, bridge: Option<&str>, description: &serde_json::Value) {
    fs::create_dir_all(folder).unwrap();
    fs::write(folder.join("ani-cli"), script).unwrap();
    if let Some(bridge) = bridge {
        fs::write(folder.join("moonreel-bridge.sh"), bridge).unwrap();
    }
    fs::write(folder.join("pack.json"), description.to_string()).unwrap();
}

const NEWER: &str = "2-made-up-1";
const NEWER_SCRIPT: &str = "#!/bin/sh\nagent=\"From/3 (the newer script)\"\n";

const SUB: SearchOpts = SearchOpts {
    mode: Mode::Sub,
    exact: false,
};

fn episode(number: &str) -> EpisodeNumber {
    EpisodeNumber(number.into())
}

fn titles(shows: &[SourceShow]) -> Vec<&str> {
    shows.iter().map(|show| &*show.title).collect()
}

fn fallback_ref(query: &str, index: u32, title: &str) -> SourceRef {
    SourceRef {
        provider: "made-up".into(),
        kind: SourceRefKind::Fallback {
            query: query.into(),
            index,
            title: title.into(),
        },
    }
}

fn code<T>(result: Result<T, EngineError>) -> &'static str {
    result.map_or_else(|error| error.code(), |_| "ok")
}

// Packs

#[tokio::test]
async fn the_first_start_installs_the_bundled_pack() {
    let fixture = Fixture::new().await;
    fs::create_dir_all(fixture.path("scratch/run-old")).unwrap();

    let engine = fixture.start().await;

    let status = engine.status();
    assert_eq!(status.pack.as_deref(), Some("1-made-up-1"));
    assert_eq!(status.mode, Some(EngineMode::Bridge));
    assert_eq!(status.mode_scope, ModeScope::Links);
    assert_eq!(status.user_agent.as_deref(), Some("From/2 (the bridge)"));
    assert_eq!(status.shell, Some(fixture.path("sh")));
    assert_eq!(
        fs::read_to_string(fixture.installed("ani-cli")).unwrap(),
        SCRIPT
    );
    assert_eq!(fs::read_dir(fixture.path("packs")).unwrap().count(), 1);
    assert_eq!(fs::read_dir(fixture.path("scratch")).unwrap().count(), 0);
    assert_eq!(fixture.source.started(), ["bridge selftest"]);
    assert_eq!(fixture.health().await, [""; 0]);
}

#[tokio::test]
async fn a_changed_copy_is_replaced_from_the_resources() {
    let fixture = Fixture::new().await;
    fixture.start().await;
    for (file, damage) in [
        ("ani-cli", "#!/bin/sh\n# something else\n"),
        ("moonreel-bridge.sh", ""),
        ("pack.json", "{}"),
    ] {
        let path = fixture.installed(file);
        let good = fs::read_to_string(&path).unwrap();
        fs::write(&path, damage).unwrap();

        let engine = fixture.start().await;

        assert_eq!(engine.status().mode, Some(EngineMode::Bridge), "{file}");
        assert_eq!(fs::read_to_string(&path).unwrap(), good, "{file}");
    }
}

#[tokio::test]
async fn an_update_replaces_the_pack_of_the_older_build() {
    let mut fixture = Fixture::new().await;
    fixture.start().await;
    let users = fixture.path("packs/of-the-user");
    fs::create_dir(&users).unwrap();

    // The same name with another script, then another name.
    let script = "#!/bin/sh\n# newer\n";
    fixture.bundled.ani_cli.sha256 = hash(script);
    fixture.write_resource(script, BRIDGE);
    fixture.start().await;
    let installed = fs::read_to_string(fixture.installed("ani-cli")).unwrap();
    assert_eq!(installed, script);

    let old = fixture.path("packs/1-made-up-1");
    fixture.bundled.id = "2-made-up-1".into();
    fixture.write_resource(script, BRIDGE);
    let engine = fixture.start().await;
    assert_eq!(engine.status().pack.as_deref(), Some("2-made-up-1"));
    assert!(!old.exists());
    assert!(users.exists());
    assert_eq!(fixture.database.pack("1-made-up-1").await.unwrap(), None);
}

#[tokio::test]
async fn resources_that_fail_their_checksum_are_never_installed() {
    let fixture = Fixture::new().await;
    fixture.write_resource("#!/bin/sh\n# something else\n", BRIDGE);

    let engine = fixture.start().await;

    assert_eq!(engine.status().pack, None);
    assert_eq!(code(engine.search("x", SUB).await), "engine.pack_invalid");
    assert!(!fixture.path("packs").exists());
    assert_eq!(fixture.source.started(), [""; 0]);
}

#[tokio::test]
async fn a_build_without_a_pack_says_so() {
    let fixture = Fixture::new().await;
    fs::remove_dir_all(fixture.path("resources")).unwrap();

    let engine = fixture.start().await;

    assert_eq!(code(engine.search("x", SUB).await), "engine.no_pack");
    let health = engine.self_test().await;
    assert_eq!(health.mode, None);
    assert_eq!(
        health.steps[0].outcome,
        StepOutcome::Failed(EngineError::NoPack)
    );
}

#[tokio::test]
async fn an_untested_pack_runs_only_after_its_script_was_accepted() {
    let fixture = Fixture::new().await;
    let id = "untested-1";
    let description = json!({
        "id": id, "ani_cli_version": "2", "ani_cli_sha256": hash("other"),
        "provider": "made-up", "origin": "untested", "installed_at": "2026-12-26T00:00:00Z"
    });
    write_pack(&fixture.path("packs").join(id), "other", None, &description);
    let row = |origin: &str, script: &str| PackRow {
        id: id.into(),
        ani_cli_version: "2".into(),
        ani_cli_sha256: hash(script),
        provider: "made-up".into(),
        bridge_protocol: None,
        bridge_sha256: None,
        origin: origin.into(),
        fallback_only: true,
        mode_scope: None,
        installed_at: 0,
    };

    // The user accepted another script under this name.
    fixture
        .database
        .activate_pack(&row("untested", "another"))
        .await
        .unwrap();
    let engine = fixture.start().await;
    assert_eq!(engine.status().pack.as_deref(), Some("1-made-up-1"));

    fixture
        .database
        .activate_pack(&row("untested", "other"))
        .await
        .unwrap();
    let engine = fixture.start().await;
    let status = engine.status();
    assert_eq!(status.pack.as_deref(), Some(id));
    assert_eq!(status.mode, Some(EngineMode::Fallback));
    assert_eq!(status.mode_scope, ModeScope::All);
}

// The packs of the signed list

#[tokio::test]
async fn a_listed_pack_is_used_until_no_list_names_it() {
    let fixture = Fixture::new().await;
    let list = fixture.install_listed(Some(BRIDGE)).await;
    let engine = fixture.start().await;
    engine.use_pack(Some(NEWER), false).await;
    assert_eq!(
        engine.active_pack().as_deref(),
        Some("1-made-up-1"),
        "unlisted"
    );
    engine.search("show", SUB).await.unwrap();
    let mut status = engine.status_changes();
    status.mark_unchanged();

    engine.set_list(list.clone());
    engine.use_pack(Some(NEWER), false).await;

    assert!(status.has_changed().unwrap());
    assert_eq!(engine.status().pack.as_deref(), Some(NEWER));
    let row = fixture.database.active_pack().await.unwrap().unwrap();
    assert_eq!((&*row.id, &*row.origin), (NEWER, "signed"));
    // What the pack before it found is not kept.
    engine.search("show", SUB).await.unwrap();
    assert_eq!(fixture.last_pack(), NEWER);

    // The update module decides when to leave a pack that is not listed any more.
    engine.set_list(PackList::default());
    engine.search("another", SUB).await.unwrap();
    assert_eq!(fixture.last_pack(), NEWER);

    let engine = fixture.start_with(list).await;
    assert_eq!(engine.active_pack().as_deref(), Some(NEWER));
    let engine = fixture.start().await;
    assert_eq!(engine.active_pack().as_deref(), Some("1-made-up-1"));
}

#[tokio::test]
async fn a_pack_that_cannot_be_used_is_not_taken() {
    let fixture = Fixture::new().await;
    let list = fixture.install_listed(Some(BRIDGE)).await;
    let engine = fixture.start_with(list.clone()).await;
    let stays = || assert_eq!(engine.active_pack().as_deref(), Some("1-made-up-1"));

    for id in ["3-made-up-1", "../packs/2-made-up-1", ""] {
        engine.use_pack(Some(id), false).await;
        stays();
    }
    let script = fixture.path("packs").join(NEWER).join("ani-cli");
    fs::write(&script, "#!/bin/sh\n# changed\n").unwrap();
    engine.use_pack(Some(NEWER), false).await;
    stays();
    fs::write(&script, NEWER_SCRIPT).unwrap();
    engine.set_list(PackList {
        revoked: vec![NEWER.into()],
        ..list
    });
    engine.use_pack(Some(NEWER), false).await;
    stays();
    let row = fixture.database.active_pack().await.unwrap().unwrap();
    assert_eq!(row.id, "1-made-up-1");
}

#[tokio::test]
async fn a_withdrawn_pack_of_this_build_does_not_run() {
    let fixture = Fixture::new().await;
    let list = PackList {
        revoked: vec![fixture.bundled.id.clone()],
        ..fixture.install_listed(Some(BRIDGE)).await
    };

    let engine = fixture.start_with(list).await;
    assert_eq!(code(engine.search("x", SUB).await), "engine.pack_revoked");
    assert_eq!(engine.status().pack, None);
    assert_eq!(fixture.source.started(), [""; 0]);

    engine.use_pack(Some(NEWER), false).await;
    engine.search("x", SUB).await.unwrap();
    assert_eq!(fixture.last_pack(), NEWER);

    engine.use_pack(None, false).await;
    assert_eq!(code(engine.search("y", SUB).await), "engine.pack_revoked");
    assert_eq!(engine.active_pack(), None);
}

#[tokio::test]
async fn an_accepted_script_does_not_run_once_it_is_withdrawn() {
    let fixture = Fixture::new().await;
    let description = json!({
        "id": "untested-1", "ani_cli_version": "2", "ani_cli_sha256": hash("other"),
        "provider": "made-up", "origin": "untested", "installed_at": "2026-12-26T00:00:00Z"
    });
    let folder = fixture.path("packs/untested-1");
    write_pack(&folder, "other", None, &description);
    let engine = fixture.start().await;
    // The engine reads what was accepted when it takes a pack, not only at the start.
    let accepted = PackRow {
        id: "untested-1".into(),
        ani_cli_version: "2".into(),
        ani_cli_sha256: hash("other"),
        provider: "made-up".into(),
        bridge_protocol: None,
        bridge_sha256: None,
        origin: "untested".into(),
        fallback_only: true,
        mode_scope: None,
        installed_at: 0,
    };
    fixture.database.add_pack(&accepted).await.unwrap();
    engine.use_pack(Some("untested-1"), false).await;
    assert_eq!(engine.active_pack().as_deref(), Some("untested-1"));

    let list = PackList {
        revoked_scripts: vec![hash("other")],
        ..PackList::default()
    };
    let engine = fixture.start_with(list).await;
    assert_eq!(engine.active_pack().as_deref(), Some("1-made-up-1"));
}

// Trying a pack

#[tokio::test]
async fn a_pack_is_tried_beside_the_one_in_use() {
    let fixture = Fixture::new().await;
    let list = fixture.install_listed(Some(BRIDGE)).await;
    let engine = fixture.start_with(list).await;
    fixture.source.started();
    let (reach, used) = (engine.reach(), engine.source_used());

    let health = StartedBy::User.run(engine.test_pack(NEWER)).await;

    assert_eq!(health.verdict(), Verdict::Passed);
    assert_eq!(health.mode, Some(EngineMode::Bridge));
    assert_eq!(
        fixture.source.started(),
        [
            "bridge selftest",
            "bridge search another show sub",
            "bridge episodes token-1 sub",
            "bridge links token-1 1 sub"
        ]
    );
    assert_eq!(fixture.last_pack(), NEWER);
    let rows = fixture.database.health(9).await.unwrap();
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|row| row.pack_id == NEWER));
    // Nothing the user has or sees is touched.
    assert_eq!(engine.active_pack().as_deref(), Some("1-made-up-1"));
    assert!(!reach.has_changed().unwrap() && !used.has_changed().unwrap());
    let database = &fixture.database;
    assert_eq!(
        database.source_of(AnilistId(1), "made-up").await.unwrap(),
        None
    );
    let row = database.active_pack().await.unwrap().unwrap();
    assert_eq!(row.id, "1-made-up-1");
}

#[tokio::test]
async fn a_failed_trial_says_nothing_about_the_pack_in_use() {
    let fixture = Fixture::new().await;
    let list = fixture.install_listed(Some(BRIDGE)).await;
    let engine = fixture.start_with(list).await;
    let banner = engine.banner();
    fixture.site().episodes = "";

    for (expected, verdict) in [
        ("no_episodes", Verdict::Failed),
        ("http_status", Verdict::Unclear),
        ("http_status", Verdict::Unclear),
    ] {
        let health = engine.test_pack(NEWER).await;
        assert_eq!(health.verdict(), verdict);
        let StepOutcome::Failed(error) = &health.steps.last().unwrap().outcome else {
            panic!("{health:?}");
        };
        assert_eq!(error.code(), format!("engine.{expected}"));
        fixture.site().broken = Some("Request failed: HTTP 503 from https://example.invalid/a");
    }

    assert!(!*banner.borrow());
}

#[tokio::test]
async fn a_bridge_that_does_not_fit_is_tried_again_in_fallback_mode() {
    let fixture = Fixture::new().await;
    let list = fixture.install_listed(Some(BRIDGE)).await;
    let engine = fixture.start_with(list).await;
    fixture.source.started();
    fixture.site().fits_offline_only = true;

    let health = engine.test_pack(NEWER).await;

    assert_eq!(health.verdict(), Verdict::Passed);
    assert_eq!(health.mode, Some(EngineMode::Fallback));
    assert_eq!(
        fixture.source.started(),
        [
            "bridge selftest",
            "bridge search another show sub",
            "fallback another show",
            "fallback -S 1 another show",
            "fallback -S 1 -e 1 another show"
        ]
    );
    // The pack in use has a bridge that nobody has asked yet.
    assert_eq!(engine.status().mode, Some(EngineMode::Bridge));
}

#[tokio::test]
async fn a_pack_that_cannot_run_is_not_judged() {
    let fixture = Fixture::new().await;
    let list = fixture.install_listed(None).await;
    let engine = fixture.start_with(list).await;
    fs::write(fixture.path("packs").join(NEWER).join("ani-cli"), "").unwrap();
    fixture.source.started();

    let health = engine.test_pack(NEWER).await;

    assert_eq!(health.verdict(), Verdict::Unclear);
    assert_eq!(health.steps[0].operation, Operation::Selftest);
    assert_eq!(fixture.source.started(), [""; 0]);
}

#[test]
fn only_an_answer_of_the_source_speaks_against_a_pack() {
    let detail = String::new;
    let status = |status: &str| EngineError::HttpStatus {
        status: status.into(),
        detail: detail(),
    };
    let verdict = |operation, outcome| {
        let took = Duration::ZERO;
        let steps = vec![HealthStep {
            operation,
            outcome,
            took,
        }];
        EngineHealth { mode: None, steps }.verdict()
    };
    for error in [
        EngineError::ParseFailed { detail: detail() },
        EngineError::UpstreamFailed { detail: detail() },
        status("403"),
        status("404"),
        status("410"),
        EngineError::NoValidSources,
        EngineError::NoSources { mode: Mode::Sub },
        EngineError::NoEpisodes,
        EngineError::ResultShifted,
    ] {
        let failed = verdict(Operation::Search, StepOutcome::Failed(error.clone()));
        assert_eq!(failed, Verdict::Failed, "{error:?}");
    }
    // It is down or has had enough for now, with every pack.
    for error in [
        status("408"),
        status("429"),
        status("500"),
        status("503"),
        EngineError::Network { detail: detail() },
        EngineError::CloudflareBlocked { detail: detail() },
        EngineError::Timeout {
            after: Duration::ZERO,
        },
        EngineError::DependencyMissing {
            program: "curl".into(),
        },
        EngineError::RuntimeMissing { detail: detail() },
        EngineError::PackRevoked { pack: NEWER.into() },
        EngineError::Cancelled,
        EngineError::Internal { detail: detail() },
    ] {
        let failed = verdict(Operation::Search, StepOutcome::Failed(error.clone()));
        assert_eq!(failed, Verdict::Unclear, "{error:?}");
    }
    assert_eq!(
        verdict(Operation::Resolve, StepOutcome::Passed),
        Verdict::Passed
    );
    assert_eq!(
        verdict(Operation::Search, StepOutcome::Passed),
        Verdict::Unclear
    );
}

// Switching to fallback mode

#[tokio::test]
async fn a_bridge_that_does_not_fit_switches_the_pack_once_and_for_good() {
    let mut fixture = Fixture::new().await;
    let engine = fixture.start().await;
    let mut status = engine.status_changes();
    status.mark_unchanged();
    fixture.site().bridge_fits = false;
    fixture.source.started();

    let shows = engine.search("show", SUB).await.unwrap();

    assert_eq!(shows[1].source_ref, fallback_ref("show", 2, "Second Show"));
    assert_eq!(
        fixture.source.started(),
        ["bridge search show sub", "fallback show"]
    );
    assert!(status.has_changed().unwrap());
    let status = engine.status();
    assert_eq!(status.mode, Some(EngineMode::Fallback));
    assert_eq!(status.limited_by, Some(LimitedBy::Mismatch));
    assert_eq!(fixture.health().await, ["search fallback ok"]);

    // Remembered over a restart, without another try.
    let engine = fixture.start().await;
    let status = engine.status();
    assert_eq!(status.mode, Some(EngineMode::Fallback));
    assert_eq!(status.user_agent.as_deref(), Some("From/1 (the script)"));
    assert_eq!(fixture.source.started(), [""; 0]);

    // Another bridge gets its chance, even under the same name.
    let bridge = "#!/bin/sh\n# repaired\n";
    fixture.bundled.bridge.sha256 = hash(bridge);
    fixture.write_resource(SCRIPT, bridge);
    fixture.site().bridge_fits = true;
    let engine = fixture.start().await;
    assert_eq!(engine.status().mode, Some(EngineMode::Bridge));
}

#[tokio::test]
async fn fallback_mode_can_be_forced_for_one_run() {
    let fixture = Fixture::new().await;
    fixture.source.started();

    let engine = fixture.start_as(PackList::default(), true).await;
    assert_eq!(engine.status().mode, Some(EngineMode::Fallback));
    engine.search("show", SUB).await.unwrap();
    assert_eq!(fixture.source.started(), ["fallback show"]);
    assert_eq!(engine.status().limited_by, Some(LimitedBy::Forced));

    let engine = fixture.start().await;
    assert_eq!(engine.status().mode, Some(EngineMode::Bridge));
}

#[tokio::test]
async fn the_status_says_where_the_pack_is_from_and_how_its_last_use_ended() {
    let fixture = Fixture::new().await;
    let list = fixture.install_listed(None).await;
    let engine = fixture.start_with(list.clone()).await;
    let status = engine.status();
    assert_eq!(status.origin, Some(PackOrigin::Bundled));
    assert_eq!((status.limited_by, status.last_use), (None, None));

    engine.search("show", SUB).await.unwrap();
    let last = || engine.status().last_use.unwrap();
    assert_eq!(last().code, None);
    fixture.site().broken = Some("Request failed: HTTP 404 from https://example.invalid/a");
    engine.search("another", SUB).await.unwrap_err();
    assert_eq!(last().code.as_deref(), Some("engine.http_status"));

    // A new start still knows it, and another pack has a last use of its own.
    let engine = fixture.start_with(list).await;
    let last = engine.status().last_use.unwrap();
    assert_eq!(last.code.as_deref(), Some("engine.http_status"));
    engine.use_pack(Some(NEWER), false).await;
    let status = engine.status();
    assert_eq!(status.ani_cli_version.as_deref(), Some("2"));
    assert_eq!(status.origin, Some(PackOrigin::Signed));
    assert_eq!(status.limited_by, Some(LimitedBy::NoBridge));
    assert_eq!(status.last_use, None);

    engine.use_pack(None, false).await;
    let status = engine.status();
    assert_eq!(status.pack, None);
    assert_eq!(status.problem.unwrap().code, "engine.pack_revoked");
}

#[tokio::test]
async fn an_address_of_bridge_mode_is_found_again_in_fallback_mode() {
    let fixture = Fixture::new().await;
    let engine = fixture.start().await;
    let shows = engine.search("show", SUB).await.unwrap();
    assert_eq!(shows[1].anilist_id, Some(AnilistId(2)));
    fixture.site().bridge_fits = false;
    fixture.source.started();

    let resolved = engine
        .resolve(None, &shows[1].source_ref, &episode("2"), Mode::Dub)
        .await
        .unwrap();

    assert_eq!(resolved.links[0].url, "https://example.invalid/2/2");
    let started = fixture.source.started();
    // The list first, because the bridge must know the number.
    assert_eq!(started[0], "bridge episodes token-2 dub");
    assert_eq!(
        started[1..],
        [
            "fallback --dub Second Show",
            "fallback -S 2 -e 2 --dub Second Show"
        ]
    );

    // Both addresses are kept, so no third search.
    let id = WantedShow::Anilist(AnilistId(2));
    assert_eq!(
        engine.source_ref(id, Mode::Sub).await,
        Ok(fallback_ref("Second Show", 2, "Second Show"))
    );
    let row = fixture.database.source_of(AnilistId(2), "made-up").await;
    let row = row.unwrap().unwrap();
    assert_eq!(row.bridge(), Some(shows[1].source_ref.clone()));
    assert!(row.verified);
    assert_eq!(fixture.source.started(), [""; 0]);
}

// Shifted results

#[tokio::test]
async fn a_shifted_result_is_searched_again_and_resolved() {
    let fixture = Fixture::new().await;
    let engine = fixture.start_in_fallback().await;
    let shows = engine.search("show", SUB).await.unwrap();
    fixture.site().shows.insert(0, (9, "New Show"));
    fixture.source.started();

    let resolved = engine
        .resolve(None, &shows[1].source_ref, &episode("1"), Mode::Sub)
        .await
        .unwrap();

    assert_eq!(resolved.anilist_id, Some(AnilistId(2)));
    assert_eq!(
        fixture.source.started(),
        [
            "fallback -S 2 -e 1 show",
            "fallback Second Show",
            "fallback -S 3 -e 1 Second Show"
        ]
    );
    assert_eq!(
        fixture.health().await[1..],
        ["search fallback ok", "resolve fallback ok"]
    );
}

#[tokio::test]
async fn a_show_that_is_gone_is_not_searched_for_ever() {
    let fixture = Fixture::new().await;
    let engine = fixture.start_in_fallback().await;
    fixture.site().shows = vec![(1, "First Show"), (4, "Fourth Show")];
    let gone = fallback_ref("show", 3, "Second Show");

    for searches in [1, 1, 1, 0] {
        let list = engine.episodes(None, &gone, Mode::Sub).await;
        assert_eq!(list, Err(EngineError::ResultShifted));
        let started = fixture.source.started();
        assert_eq!(started.len(), 1 + searches, "{started:?}");
    }
}

#[tokio::test]
async fn another_show_with_the_same_title_is_not_played() {
    let fixture = Fixture::new().await;
    let engine = fixture.start().await;
    engine.search("show", SUB).await.unwrap();
    {
        let mut site = fixture.site();
        site.bridge_fits = false;
        site.shows = vec![(8, "Second Show"), (1, "First Show")];
    }
    let engine = fixture.start().await;
    // Only a resolve can tell that this is number 8.
    let address = engine.source_ref(SECOND, Mode::Sub).await.unwrap();
    assert_eq!(address, fallback_ref("Second Show", 1, "Second Show"));

    let resolved = engine
        .resolve(None, &address, &episode("1"), Mode::Sub)
        .await;
    assert_eq!(resolved, Err(EngineError::ResultShifted));

    // From then on it is known, so it is not played again just to find that out.
    let again = engine.source_ref(SECOND, Mode::Sub).await;
    assert_eq!(again, Err(EngineError::ResultShifted));
    let found = engine.search("Second Show", SUB).await.unwrap();
    assert_eq!(found[0].anilist_id, Some(AnilistId(8)));
}

/// AniList's first two titles find a namesake, the third one the show.
#[tokio::test]
async fn after_another_show_the_other_titles_get_their_turn() {
    let fixture = Fixture::new().await;
    *fixture.shows.titles.lock().unwrap() = vec!["Second Show (2021)", "Second Show", "Zweite"];
    *fixture.shows.sure.lock().unwrap() = vec!["Second Show", "Second Show II"];
    fixture.site().found_for = vec![
        ("Zweite", vec![(1, "First Show"), (2, "Second Show II")]),
        (
            "Second Show (2021)",
            vec![(8, "Second Show"), (1, "First Show")],
        ),
        ("Second Show", vec![(1, "First Show"), (8, "Second Show")]),
    ];
    let engine = fixture.start_in_fallback().await;
    let address = engine.source_ref(SECOND, Mode::Sub).await.unwrap();

    let resolved = engine
        .resolve(None, &address, &episode("1"), Mode::Sub)
        .await;

    assert_eq!(resolved.unwrap().anilist_id, Some(AnilistId(2)));
    assert_eq!(
        fixture.source.started(),
        [
            "fallback Second Show (2021)",
            "fallback -S 1 -e 1 Second Show (2021)",
            // What the first title finds is known by now.
            "fallback Second Show",
            "fallback Zweite",
            "fallback -S 2 -e 1 Zweite",
        ]
    );
    let source = fixture.database.source_of(AnilistId(2), "made-up").await;
    let source = source.unwrap().unwrap();
    assert!(source.verified);
    assert_eq!(source.title(), "Second Show II");
}

/// There are three searches, and the title of the other show would take one of them.
#[tokio::test]
async fn the_title_of_the_other_show_is_not_searched() {
    let fixture = Fixture::new().await;
    *fixture.shows.titles.lock().unwrap() = vec!["Second", "No", "Zweite"];
    *fixture.shows.sure.lock().unwrap() = vec!["Second Show", "Second Show II"];
    let namesake = vec![(1, "First Show"), (8, "Second Show")];
    fixture.site().found_for = vec![
        ("Second", namesake),
        ("Zweite", vec![(1, "First Show"), (2, "Second Show II")]),
    ];
    fixture.site().shows = vec![(1, "First Show"), (3, "Third Show")];
    let engine = fixture.start_in_fallback().await;
    let address = engine.source_ref(SECOND, Mode::Sub).await.unwrap();

    let wanted = SECOND.anilist_id();
    let first = episode("1");
    let resolved = engine.resolve(wanted, &address, &first, Mode::Sub).await;

    assert_eq!(resolved.unwrap().anilist_id, wanted);
    let started = fixture.source.started();
    assert!(
        !started.contains(&"fallback Second Show".into()),
        "{started:?}"
    );
}

/// The script shows no title for it, so nothing says that it is the show.
#[tokio::test]
async fn a_result_that_comes_alone_is_taken_when_no_title_finds_the_show() {
    let fixture = Fixture::new().await;
    let titles = &fixture.shows.titles;
    *titles.lock().unwrap() = vec!["Lone", "Second Show"];
    fixture.site().found_for = vec![("Lone", vec![(8, "Another")])];
    let engine = fixture.start_in_fallback().await;
    let address = engine.source_ref(SECOND, Mode::Sub).await.unwrap();
    assert_eq!(address, fallback_ref("Second Show", 2, "Second Show"));

    // Also when the limit ends the search for something better.
    for others in [vec!["Lone", "No", "Nor This"], vec!["Lone", "A", "B", "C"]] {
        let third = WantedShow::Anilist(AnilistId(30 + u32::try_from(others.len()).unwrap()));
        *titles.lock().unwrap() = others;
        let address = engine.source_ref(third, Mode::Sub).await.unwrap();
        assert_eq!(address, fallback_ref("Lone", 1, ""));
    }
}

#[tokio::test]
async fn two_callers_share_the_search_for_a_show() {
    let fixture = Fixture::new().await;
    *fixture.shows.titles.lock().unwrap() = vec!["One", "Two", "Second Show"];
    let engine = fixture.start_in_fallback().await;

    let look = || engine.source_ref(SECOND, Mode::Sub);
    let (first, second) = tokio::join!(look(), look());

    assert_eq!(first, Ok(fallback_ref("Second Show", 2, "Second Show")));
    assert_eq!(second, first);
    let expected = ["fallback One", "fallback Two", "fallback Second Show"];
    assert_eq!(fixture.source.started(), expected);
}

/// AniList has two shows of one title, and the source lists it once.
#[tokio::test]
async fn an_address_of_two_shows_is_judged_as_that_of_the_wanted_one() {
    let fixture = Fixture::new().await;
    *fixture.shows.titles.lock().unwrap() = vec!["Second Show"];
    fixture.site().shows = vec![(8, "Second Show"), (1, "First Show")];
    let engine = fixture.start_in_fallback().await;
    let owner = AnilistId(8);
    let address = engine.source_ref(SECOND, Mode::Sub).await.unwrap();
    let same = engine.source_ref(WantedShow::Anilist(owner), Mode::Sub);
    assert_eq!(same.await.unwrap(), address);

    let (wanted, first) = (SECOND.anilist_id(), episode("1"));
    let wrong = engine.resolve(wanted, &address, &first, Mode::Sub).await;
    assert_eq!(wrong, Err(EngineError::ResultShifted));

    let row = fixture.database.source_of(AnilistId(2), "made-up").await;
    assert_eq!(row.unwrap().unwrap().fallback(), None);
    let right = engine.resolve(Some(owner), &address, &first, Mode::Sub);
    assert_eq!(right.await.unwrap().anilist_id, Some(owner));
}

// Guesses

/// The page has opened the second result as this show, which is what its title looks like.
const GUESSED: AnilistId = AnilistId(5);

async fn guess(fixture: &Fixture, engine: &EngineService) -> SourceRef {
    let shows = engine.search("show", SUB).await.unwrap();
    let guess = Guess {
        confidence: 0.95,
        needs_check: false,
    };
    let database = &fixture.database;
    let stored = database.remember_guess(GUESSED, &shows[1], guess, 1).await;
    assert_eq!(stored.unwrap(), GuessOutcome::Kept);
    let show = WantedShow::Anilist(GUESSED);
    let address = engine.source_ref(show, Mode::Sub).await.unwrap();
    assert_eq!(address, shows[1].source_ref);
    address
}

#[tokio::test]
async fn a_wrong_guess_is_corrected_by_the_first_resolve() {
    let fixture = Fixture::new().await;
    let engine = fixture.start_in_fallback().await;
    let address = guess(&fixture, &engine).await;
    let list = engine.episodes(None, &address, Mode::Sub).await.unwrap();
    fixture.source.started();

    let resolved = engine
        .resolve(None, &address, &episode("1"), Mode::Sub)
        .await;

    assert_eq!(resolved.unwrap().anilist_id, Some(AnilistId(2)));
    let corrected = std::mem::take(&mut *fixture.shows.corrected.lock().unwrap());
    let [(5, 2, show)] = &corrected[..] else {
        panic!("one correction from 5 to 2, not {corrected:?}");
    };
    assert_eq!(show.source_ref, address);
    assert_eq!(show.anilist_id, Some(AnilistId(2)));
    // One run: the title was right, so nothing is searched again.
    assert_eq!(fixture.source.started().len(), 1);
    // From here on it is an ordinary show, with the list it had.
    assert_eq!(engine.source_ref(SECOND, Mode::Sub).await.unwrap(), address);
    assert_eq!(
        engine.episodes(None, &address, Mode::Sub).await.unwrap(),
        list
    );
    assert_eq!(fixture.source.started(), [""; 0]);
    let again = engine
        .resolve(None, &address, &episode("2"), Mode::Sub)
        .await;
    assert_eq!(again.unwrap().anilist_id, Some(AnilistId(2)));
    assert!(fixture.shows.corrected.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_right_guess_is_confirmed_by_the_first_resolve() {
    let fixture = Fixture::new().await;
    fixture.site().shows[1].0 = GUESSED.0;
    let engine = fixture.start_in_fallback().await;
    let address = guess(&fixture, &engine).await;

    let resolved = engine
        .resolve(None, &address, &episode("1"), Mode::Sub)
        .await;

    assert_eq!(resolved.unwrap().anilist_id, Some(GUESSED));
    let source = fixture.database.source_of(GUESSED, "made-up").await;
    assert!(source.unwrap().unwrap().verified);
    assert!(fixture.shows.corrected.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_correction_goes_on_when_the_caller_gives_up() {
    let fixture = Fixture::new().await;
    fixture.shows.may_go_on.forget_permits(1);
    let engine = Arc::new(fixture.start_in_fallback().await);
    let address = guess(&fixture, &engine).await;

    let resolving = tokio::spawn({
        let engine = engine.clone();
        async move {
            engine
                .resolve(None, &address, &episode("1"), Mode::Sub)
                .await
        }
    });
    fixture.shows.began.notified().await;
    resolving.abort();
    assert!(resolving.await.unwrap_err().is_cancelled());
    fixture.shows.may_go_on.add_permits(1);
    while fixture.shows.corrected.lock().unwrap().is_empty() {
        tokio::task::yield_now().await;
    }
    let source = fixture.database.source_of(AnilistId(2), "made-up").await;
    assert!(source.unwrap().unwrap().verified);
}

#[tokio::test]
async fn a_match_of_the_users_is_left_alone() {
    let fixture = Fixture::new().await;
    let engine = fixture.start_in_fallback().await;
    let shows = engine.search("show", SUB).await.unwrap();
    let chosen = StoredSource::chosen(GUESSED, &shows[1], 1);
    fixture
        .database
        .choose_source(GUESSED, &chosen)
        .await
        .unwrap();

    let address = &shows[1].source_ref;
    let resolved = engine
        .resolve(None, address, &episode("1"), Mode::Sub)
        .await;

    assert_eq!(resolved.unwrap().anilist_id, Some(GUESSED));
    assert!(fixture.shows.corrected.lock().unwrap().is_empty());
    let source = fixture.database.source_of(GUESSED, "made-up").await;
    assert!(source.unwrap().unwrap().manual);

    // A later search finds it under the ID the user gave it, also when the same result was
    // guessed to be a third show since.
    let guess = Guess {
        confidence: 1.0,
        needs_check: false,
    };
    let database = &fixture.database;
    let third = database.remember_guess(AnilistId(6), &shows[1], guess, 50);
    third.await.unwrap();
    let again = engine.search("show", SUB).await.unwrap();
    assert_eq!(again[1].anilist_id, Some(GUESSED));
    let resolved = engine
        .resolve(None, address, &episode("2"), Mode::Sub)
        .await;
    assert_eq!(resolved.unwrap().anilist_id, Some(GUESSED));
    assert!(fixture.shows.corrected.lock().unwrap().is_empty());
}

/// The user has chosen the result for the show it is, and an older guess leads there too.
#[tokio::test]
async fn a_guess_is_corrected_although_the_address_has_a_settled_show() {
    let fixture = Fixture::new().await;
    let engine = fixture.start_in_fallback().await;
    let address = guess(&fixture, &engine).await;
    let shows = engine.search("show", SUB).await.unwrap();
    let right = AnilistId(2);
    let chosen = StoredSource::chosen(right, &shows[1], 5);
    let database = &fixture.database;
    database.choose_source(right, &chosen).await.unwrap();

    let first = episode("1");
    let resolved = engine.resolve(Some(GUESSED), &address, &first, Mode::Sub);

    assert_eq!(resolved.await.unwrap().anilist_id, Some(right));
    let corrected = std::mem::take(&mut *fixture.shows.corrected.lock().unwrap());
    assert!(matches!(corrected[..], [(5, 2, _)]), "{corrected:?}");
    let row = database.source_of(right, "made-up").await.unwrap().unwrap();
    assert!(row.manual && row.leads_to(&address));
}

/// The page keeps lists by show, and two results can be guessed to be the same one.
#[tokio::test]
async fn a_list_that_comes_after_the_show_got_another_address_is_not_kept() {
    for by_the_user in [false, true] {
        let fixture = Fixture::new().await;
        fixture.site().own_episodes = vec![(3, "1 2 3 4 5")];
        let engine = Arc::new(fixture.start_in_fallback().await);
        let shows = engine.search("show", SUB).await.unwrap();
        let first = guess(&fixture, &engine).await;
        fixture.site().hangs = true;
        let fetching = tokio::spawn({
            let engine = engine.clone();
            async move { engine.episodes(None, &first, Mode::Sub).await }
        });
        fixture.source.waiting.notified().await;

        let second = Guess {
            confidence: 0.95,
            needs_check: false,
        };
        let database = &fixture.database;
        if by_the_user {
            let chosen = StoredSource::chosen(GUESSED, &shows[2], 2);
            database.choose_source(GUESSED, &chosen).await.unwrap();
        } else {
            let kept = database.remember_guess(GUESSED, &shows[2], second, 2).await;
            assert_eq!(kept.unwrap(), GuessOutcome::Replaced);
        }
        engine.forget_show(GUESSED);
        fixture.source.go_on.notify_one();
        assert_eq!(fetching.await.unwrap().unwrap().len(), 3);

        let list = engine.episodes(None, &shows[2].source_ref, Mode::Sub).await;
        assert_eq!(list.unwrap().len(), 5);
    }
}

#[tokio::test]
async fn a_choice_that_is_made_while_a_run_goes_on_stays() {
    // While the show is searched for, and while its first episode is resolved.
    for looks_it_up in [true, false] {
        let fixture = Fixture::new().await;
        fixture.site().shows[1].0 = GUESSED.0;
        *fixture.shows.titles.lock().unwrap() = vec!["Second Show"];
        let engine = Arc::new(fixture.start_in_fallback().await);
        let shows = engine.search("show", SUB).await.unwrap();
        if !looks_it_up {
            guess(&fixture, &engine).await;
        }
        fixture.site().hangs = true;
        let playing = tokio::spawn({
            let engine = engine.clone();
            async move {
                let show = WantedShow::Anilist(GUESSED);
                let address = engine.source_ref(show, Mode::Sub).await?;
                let first = episode("1");
                engine
                    .resolve(Some(GUESSED), &address, &first, Mode::Sub)
                    .await
            }
        });
        fixture.source.waiting.notified().await;
        let chosen = StoredSource::chosen(GUESSED, &shows[2], 2);
        let database = &fixture.database;
        database.choose_source(GUESSED, &chosen).await.unwrap();
        fixture.source.go_on.notify_one();
        assert!(playing.await.unwrap().is_ok());

        let row = database.source_of(GUESSED, "made-up").await.unwrap();
        assert_eq!(row, Some(chosen), "looked up: {looks_it_up}");
    }
}

#[tokio::test]
async fn a_show_opened_by_its_id_is_searched_by_its_titles_in_order() {
    let fixture = Fixture::new().await;
    *fixture.shows.titles.lock().unwrap() = vec!["Second: the Show", "second show", "Other"];
    let engine = fixture.start_in_fallback().await;

    // The second title is that of a result.
    let address = engine.source_ref(SECOND, Mode::Sub).await.unwrap();
    assert_eq!(address, fallback_ref("second show", 2, "Second Show"));
    let expected = ["fallback Second: the Show", "fallback second show"];
    assert_eq!(fixture.source.started(), expected);
    // Stored, but not confirmed. The ID is no guess: another one means another show.
    let source = fixture.database.source_of(AnilistId(2), "made-up").await;
    let source = source.unwrap().unwrap();
    assert!(!source.verified && !source.is_guess());
    let resolved = engine
        .resolve(None, &address, &episode("1"), Mode::Sub)
        .await;
    assert!(resolved.is_ok());
    let source = fixture.database.source_of(AnilistId(2), "made-up").await;
    assert!(source.unwrap().unwrap().verified);

    // Spelled in another way, but surely the show.
    *fixture.shows.titles.lock().unwrap() = vec!["The 3rd Show"];
    *fixture.shows.sure.lock().unwrap() = vec!["Third Show"];
    let third = WantedShow::Anilist(AnilistId(3));
    let address = engine.source_ref(third, Mode::Sub).await.unwrap();
    assert_eq!(address, fallback_ref("The 3rd Show", 3, "Third Show"));
}

#[tokio::test]
async fn in_bridge_mode_only_the_id_counts() {
    let fixture = Fixture::new().await;
    *fixture.shows.titles.lock().unwrap() = vec!["First Show", "Another"];
    *fixture.shows.sure.lock().unwrap() = vec!["First Show"];
    let engine = fixture.start().await;
    fixture.source.started();
    let unknown = WantedShow::Anilist(AnilistId(77));
    let nowhere = engine.source_ref(unknown, Mode::Sub).await;
    assert_eq!(code(nowhere), "engine.result_shifted");
    assert_eq!(fixture.source.started().len(), 2);
    assert!(engine.source_ref(SECOND, Mode::Sub).await.is_ok());
}

#[tokio::test]
async fn at_most_three_searches_look_for_one_show() {
    let fixture = Fixture::new().await;
    *fixture.shows.titles.lock().unwrap() = vec!["One", "Two", "ONE", "Three", "Four"];
    let engine = fixture.start_in_fallback().await;

    let nowhere = engine.source_ref(SECOND, Mode::Sub).await;
    assert_eq!(code(nowhere), "engine.result_shifted");
    let expected = ["fallback One", "fallback Two", "fallback Three"];
    assert_eq!(fixture.source.started(), expected);
    let nowhere = engine.source_ref(SECOND, Mode::Sub).await;
    assert_eq!(code(nowhere), "engine.result_shifted");
    assert_eq!(fixture.source.started(), [""; 0]);
}

// Shows, lists and what is kept

#[tokio::test]
async fn a_repeated_search_is_answered_without_the_source() {
    let fixture = Fixture::new().await;
    let engine = fixture.start().await;
    fixture.source.started();

    let all = engine.search(" show ", SUB).await.unwrap();
    assert_eq!(titles(&all), ["First Show", "Second Show", "Third Show"]);
    let exact = SearchOpts { exact: true, ..SUB };
    let found = engine.search("show", exact).await.unwrap();
    assert_eq!(titles(&found), [""; 0]);
    assert_eq!(fixture.source.started(), ["bridge search show sub"]);
    assert_eq!(fixture.health().await, ["search bridge ok"]);

    assert_eq!(engine.search("  ", SUB).await, Ok(vec![]));
    assert_eq!(fixture.source.started(), [""; 0]);
}

#[tokio::test]
async fn an_unmatched_show_has_a_local_id_until_a_resolve_names_it() {
    let fixture = Fixture::new().await;
    let engine = fixture.start_in_fallback().await;

    let shows = engine.search("show", SUB).await.unwrap();
    let local = WantedShow::Local(shows[1].local_id.unwrap());
    assert_eq!(shows[1].anilist_id, None);
    assert_eq!(engine.search("show", SUB).await.unwrap(), shows);

    let address = engine.source_ref(local, Mode::Sub).await.unwrap();
    assert_eq!(address, shows[1].source_ref);
    let list = engine.episodes(None, &address, Mode::Sub).await.unwrap();
    let resolved = engine
        .resolve(None, &address, &episode("1"), Mode::Sub)
        .await;
    assert_eq!(resolved.unwrap().anilist_id, Some(AnilistId(2)));

    let gone = engine.source_ref(local, Mode::Sub).await;
    assert_eq!(gone, Err(EngineError::ResultShifted));
    fixture.source.started();
    let known = engine.source_ref(SECOND, Mode::Sub).await.unwrap();
    assert_eq!(known, address);
    assert_eq!(engine.episodes(None, &known, Mode::Sub).await, Ok(list));
    let again = engine.search("show", SUB).await.unwrap();
    assert_eq!(again[1].anilist_id, Some(AnilistId(2)));
    assert_eq!(again[1].local_id, None);
    assert_eq!(fixture.source.started(), [""; 0]);

    let stored = fixture.database.source_of(AnilistId(2), "made-up").await;
    assert!(stored.unwrap().unwrap().verified);
    let title = fixture.database.show_title(AnilistId(2)).await;
    assert_eq!(title.unwrap().as_deref(), Some("Second Show"));
}

#[tokio::test]
async fn every_local_id_of_a_named_show_is_gone() {
    let fixture = Fixture::new().await;
    let engine = fixture.start_in_fallback().await;
    let old = engine.search("show", SUB).await.unwrap()[1].clone();
    fixture.site().shows.insert(0, (9, "New Show"));
    let new = engine.search("Second Show", SUB).await.unwrap()[2].clone();
    assert_ne!(old.local_id, new.local_id);

    // It is found again where the second search has it already.
    let resolved = engine
        .resolve(None, &old.source_ref, &episode("1"), Mode::Sub)
        .await;

    assert_eq!(resolved.unwrap().anilist_id, Some(AnilistId(2)));
    for show in [old, new] {
        let local = WantedShow::Local(show.local_id.unwrap());
        let gone = engine.source_ref(local, Mode::Sub).await;
        assert_eq!(gone, Err(EngineError::ResultShifted));
    }
}

#[tokio::test]
async fn links_that_leave_the_web_are_no_links() {
    let fixture = Fixture::new().await;
    let engine = fixture.start_in_fallback().await;
    let show = engine.search("show", SUB).await.unwrap()[0].clone();
    fixture.site().scheme = "file";

    let resolved = engine
        .resolve(None, &show.source_ref, &episode("1"), Mode::Sub)
        .await;

    assert_eq!(resolved, Err(EngineError::NoValidSources));
}

#[tokio::test]
async fn an_episode_list_is_kept_until_it_is_refreshed_or_proves_old() {
    let fixture = Fixture::new().await;
    let engine = fixture.start_in_fallback().await;
    let show = engine.search("show", SUB).await.unwrap()[0]
        .source_ref
        .clone();
    fixture.source.started();
    let count = async |engine: &EngineService| {
        let list = engine.episodes(None, &show, Mode::Sub).await;
        list.unwrap().len()
    };

    assert_eq!(count(&engine).await, 3);
    fixture.site().episodes = "1 2 2.5 3";
    assert_eq!(count(&engine).await, 3);
    assert_eq!(fixture.source.started(), ["fallback -S 1 show"]);
    let list = engine
        .refresh_episodes(None, &show, Mode::Sub)
        .await
        .unwrap();
    assert_eq!(list.len(), 4);
    assert_eq!(count(&engine).await, 4);

    fixture.site().episodes = "1";
    let gone = engine.resolve(None, &show, &episode("2"), Mode::Sub).await;
    assert_eq!(gone, Err(EngineError::InvalidEpisode));
    assert_eq!(count(&engine).await, 1);
}

#[tokio::test]
async fn a_stored_list_outlives_the_app_and_none_is_an_answer() {
    let fixture = Fixture::new().await;
    let engine = fixture.start().await;
    let shows = engine.search("show", SUB).await.unwrap();
    let list = engine.episodes(None, &shows[0].source_ref, Mode::Sub).await;
    assert_eq!(list.unwrap().len(), 3);

    let engine = fixture.start().await;
    fixture.source.started();
    let again = engine.episodes(None, &shows[0].source_ref, Mode::Dub).await;
    assert_eq!(again.unwrap().len(), 3);
    assert_eq!(fixture.source.started(), [""; 0]);

    fixture.site().episodes = "";
    let none = engine.episodes(None, &shows[1].source_ref, Mode::Sub).await;
    assert_eq!(none, Err(EngineError::NoEpisodes));
}

#[tokio::test]
async fn a_text_that_is_no_episode_starts_nothing() {
    let fixture = Fixture::new().await;
    let engine = fixture.start_in_fallback().await;
    let show = fallback_ref("show", 1, "First Show");
    for text in ["-1", "1-3", "", "-U"] {
        let result = engine.resolve(None, &show, &episode(text), Mode::Sub).await;
        assert_eq!(result, Err(EngineError::InvalidEpisode), "{text:?}");
    }
    assert_eq!(fixture.source.started(), [""; 0]);
}

// Health

#[tokio::test]
async fn a_replaced_search_leaves_no_trace_in_the_health_log() {
    let fixture = Fixture::new().await;
    let engine = Arc::new(fixture.start().await);
    fixture.site().hangs = true;
    let first = tokio::spawn({
        let engine = engine.clone();
        async move { engine.search("fir", SUB).await }
    });
    fixture.source.waiting.notified().await;

    let second = engine.search("first", SUB).await;

    assert_eq!(second.unwrap().len(), 3);
    assert_eq!(first.await.unwrap(), Err(EngineError::Cancelled));
    assert_eq!(fixture.health().await, ["search bridge ok"]);
}

#[tokio::test]
async fn failures_are_logged_and_raise_the_banner() {
    let fixture = Fixture::new().await;
    let engine = fixture.start().await;
    let mut banner = engine.banner();
    let shows = engine.search("show", SUB).await.unwrap();
    fixture.site().broken = Some("Request failed: HTTP 404 from https://example.invalid/a");

    for show in [0, 1, 1] {
        assert!(!banner.has_changed().unwrap());
        let list = engine
            .episodes(None, &shows[show].source_ref, Mode::Sub)
            .await;
        assert_eq!(code(list), "engine.http_status");
    }

    assert!(*banner.borrow_and_update());
    assert_eq!(
        fixture.health().await[1..],
        ["episodes bridge engine.http_status"; 3]
    );
}

#[tokio::test]
async fn a_pack_that_has_just_passed_takes_the_banner_down() {
    let fixture = Fixture::new().await;
    let list = fixture.install_listed(Some(BRIDGE)).await;
    let engine = fixture.start_with(list).await;
    let banner = engine.banner();
    let shows = engine.search("show", SUB).await.unwrap();
    fixture.site().broken = Some("Request failed: HTTP 404 from https://example.invalid/a");
    for show in [0, 1, 1] {
        let address = &shows[show].source_ref;
        engine.episodes(None, address, Mode::Sub).await.unwrap_err();
    }

    engine.use_pack(Some(NEWER), false).await;
    assert!(*banner.borrow(), "nothing has shown that this one works");
    engine.use_pack(Some(NEWER), true).await;
    assert!(!*banner.borrow());
}

#[tokio::test]
async fn whatever_the_source_says_shows_that_it_is_in_use() {
    let fixture = Fixture::new().await;
    let engine = fixture.start().await;
    let mut used = engine.source_used();
    let mut asked = async |query: &str| {
        let result = StartedBy::User.run(engine.search(query, SUB)).await;
        let was_used = used.has_changed().unwrap();
        used.mark_unchanged();
        (code(result), was_used)
    };

    assert_eq!(asked("one").await, ("ok", true));
    assert_eq!(asked("one").await, ("ok", false), "from the cache");
    fixture.site().broken = Some("Request failed: HTTP 404 from https://example.invalid/a");
    assert_eq!(asked("two").await, ("engine.http_status", true));
    // The next request would get no better answer, also not one of a test.
    fixture.site().broken = Some("Request failed: HTTP 503 from https://example.invalid/a");
    assert_eq!(asked("three").await, ("engine.http_status", false));
    fixture.site().broken = Some("Connection error: could not fetch https://example.invalid/a");
    assert_eq!(asked("four").await, ("engine.network", false));
}

#[tokio::test]
async fn only_what_the_user_started_shows_that_the_source_is_in_use() {
    let fixture = Fixture::new().await;
    let engine = fixture.start().await;
    let used = engine.source_used();

    // As the queue does it: it says nothing about who started it.
    let show = engine.search("show", SUB).await.unwrap().remove(0);
    let (address, one) = (&show.source_ref, EpisodeNumber("1".into()));
    engine.episodes(None, address, Mode::Sub).await.unwrap();
    engine
        .resolve(None, address, &one, Mode::Sub)
        .await
        .unwrap();
    engine.self_test().await;
    assert!(!used.has_changed().unwrap());

    let play = engine.resolve(None, address, &one, Mode::Sub);
    StartedBy::User.run(play).await.unwrap();
    assert!(used.has_changed().unwrap());
}

#[tokio::test]
async fn the_self_test_stops_at_the_first_failed_step() {
    let fixture = Fixture::new().await;
    let engine = fixture.start().await;
    fixture.source.started();

    let health = engine.self_test().await;

    assert_eq!(health.mode, Some(EngineMode::Bridge));
    let steps = |health: &moonreel_engine::EngineHealth| {
        let step = |step: &moonreel_engine::HealthStep| {
            (step.operation, step.outcome == StepOutcome::Passed)
        };
        health.steps.iter().map(step).collect::<Vec<_>>()
    };
    assert_eq!(
        steps(&health),
        [
            (Operation::Search, true),
            (Operation::Episodes, true),
            (Operation::Resolve, true)
        ]
    );
    assert_eq!(
        fixture.source.started(),
        [
            "bridge search a well-known show sub",
            "bridge episodes token-1 sub",
            "bridge links token-1 1 sub"
        ]
    );

    // Not from what is kept: it has to be the source that answers.
    fixture.site().episodes = "";
    let health = engine.self_test().await;
    assert_eq!(
        steps(&health),
        [(Operation::Search, true), (Operation::Episodes, false)]
    );
}

#[tokio::test]
async fn a_changed_proxy_setting_reaches_the_next_run() {
    let fixture = Fixture::new().await;
    let engine = fixture.start().await;
    engine.search("first", SUB).await.unwrap();
    assert_eq!(fixture.source.variable("all_proxy"), None);

    engine.set_proxy("http://127.0.0.1:8080".into());
    engine.search("second", SUB).await.unwrap();

    let proxy = fixture.source.variable("all_proxy");
    assert_eq!(proxy, Some("http://127.0.0.1:8080".into()));
}

#[cfg(unix)]
#[tokio::test]
async fn a_curl_impersonate_brought_along_is_the_first_on_path_until_it_is_switched_off() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::new().await;
    let engine = fixture.start().await;
    engine.search("first", SUB).await.unwrap();
    assert_eq!(fixture.source.variable("PATH"), Some(OsString::new()));

    let curl = |folder: &str| {
        let path = fixture.path(folder).join("curl_chrome136");
        fs::create_dir(fixture.path(folder)).unwrap();
        fs::write(&path, "#!/bin/sh\necho curl 8.15.0\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    };
    let choose = async |path: &Path| {
        let sh = (Tool::Sh, fixture.path("sh"));
        let chosen = HashMap::from([sh, (Tool::CurlImpersonate, path.to_owned())]);
        fixture.discovery.set_user_paths(chosen).await;
        engine.tools_changed().await;
    };
    let status = engine.status_changes();

    let good = curl("own");
    choose(&good).await;
    assert_eq!(status.borrow().curl.as_ref(), Some(&good));
    engine.search("second", SUB).await.unwrap();
    let path = fixture.source.variable("PATH");
    assert_eq!(path, Some(fixture.path("own").into()));

    // A `PATH` would take it for two folders.
    choose(&curl("a:b")).await;
    assert_eq!(status.borrow().curl, None);
    engine.search("third", SUB).await.unwrap();
    assert_eq!(fixture.source.variable("PATH"), Some(OsString::new()));

    choose(&good).await;
    let discovery = &fixture.discovery;
    discovery.set_system_only(Tool::CurlImpersonate, true).await;
    engine.tools_changed().await;
    assert_eq!(status.borrow().curl, None);
    engine.search("fourth", SUB).await.unwrap();
    assert_eq!(fixture.source.variable("PATH"), Some(OsString::new()));
}

// What a search again leaves behind

const SECOND: WantedShow = WantedShow::Anilist(AnilistId(2));
const REFUSED: &str = "Request failed: HTTP 404 from https://example.invalid/a";

/// An engine in fallback mode that has an address there for each show it knew in bridge mode.
async fn with_known_shows(fixture: &Fixture) -> EngineService {
    let engine = fixture.start().await;
    engine.search("show", SUB).await.unwrap();
    let engine = fixture.start_in_fallback().await;
    engine.source_ref(SECOND, Mode::Sub).await.unwrap();
    fixture.source.started();
    engine
}

#[tokio::test]
async fn a_show_without_an_id_keeps_the_address_it_was_found_at() {
    let mut fixture = Fixture::new().await;
    let engine = fixture.start_in_fallback().await;
    let shows = engine.search("show", SUB).await.unwrap();
    let [other, show] = [0, 1].map(|at| WantedShow::Local(shows[at].local_id.unwrap()));
    fixture.site().shows.insert(0, (9, "New Show"));
    fixture.source.started();

    for show in [show, SECOND] {
        let address = engine.source_ref(show, Mode::Sub).await.unwrap();
        let resolved = engine
            .resolve(None, &address, &episode("1"), Mode::Sub)
            .await;
        assert_eq!(resolved.unwrap().anilist_id, Some(AnilistId(2)));
    }
    assert_eq!(
        fixture.source.started(),
        [
            "fallback -S 2 -e 1 show",
            "fallback Second Show",
            "fallback -S 3 -e 1 Second Show",
            "fallback -S 3 -e 1 Second Show"
        ]
    );

    // Another pack brings bridge mode back.
    let bridge = "#!/bin/sh\n# repaired\n";
    fixture.bundled.bridge.sha256 = hash(bridge);
    fixture.write_resource(SCRIPT, bridge);
    fixture.site().bridge_fits = true;
    let engine = fixture.start().await;
    fixture.source.started();
    for _ in 0..2 {
        let address = engine.source_ref(other, Mode::Sub).await.unwrap();
        engine.episodes(None, &address, Mode::Sub).await.unwrap();
    }
    assert_eq!(
        fixture.source.started(),
        [
            "bridge search First Show sub",
            "bridge episodes token-1 sub"
        ]
    );

    // The bridge has named it, and the resolve makes it an ordinary show.
    let address = engine.source_ref(other, Mode::Sub).await.unwrap();
    let resolved = engine
        .resolve(None, &address, &episode("1"), Mode::Sub)
        .await;
    assert_eq!(resolved.unwrap().anilist_id, Some(AnilistId(1)));
    let gone = engine.source_ref(other, Mode::Sub).await;
    assert_eq!(gone, Err(EngineError::ResultShifted));
}

#[tokio::test]
async fn the_list_of_the_wrong_show_goes_with_its_address() {
    let fixture = Fixture::new().await;
    let engine = with_known_shows(&fixture).await;
    {
        let mut site = fixture.site();
        site.shows.insert(0, (9, "New Show"));
        site.own_episodes = vec![(1, "1 2")];
    }
    let address = engine.source_ref(SECOND, Mode::Sub).await.unwrap();
    // Nothing in a list of several episodes says whose it is.
    let wrong = engine.episodes(None, &address, Mode::Sub).await.unwrap();
    assert_eq!(wrong.len(), 2);

    let resolved = engine
        .resolve(None, &address, &episode("1"), Mode::Sub)
        .await;

    assert_eq!(resolved.unwrap().anilist_id, Some(AnilistId(2)));
    let stored = fixture
        .database
        .source_episodes(AnilistId(2), "made-up", None);
    assert_eq!(stored.await.unwrap(), None);
    let address = engine.source_ref(SECOND, Mode::Sub).await.unwrap();
    let right = engine.episodes(None, &address, Mode::Sub).await.unwrap();
    assert_eq!(right.len(), 3);
}

/// The script has resolved it during the search, so the history has named it.
#[tokio::test]
async fn a_film_that_is_found_alone_is_not_asked_for_its_episodes_again() {
    let fixture = Fixture::new().await;
    fixture.site().shows = vec![(9, "A Film")];
    fixture.site().own_episodes = vec![(9, "1")];
    let engine = fixture.start_in_fallback().await;

    for query in ["film", "a film"] {
        let shows = engine.search(query, SUB).await.unwrap();
        assert_eq!(shows[0].anilist_id, Some(AnilistId(9)));
        let address = &shows[0].source_ref;
        let episodes = engine.episodes(shows[0].anilist_id, address, Mode::Sub);
        assert_eq!(episodes.await.unwrap(), [episode("1")]);
        assert_eq!(fixture.source.started(), [format!("fallback {query}")]);
    }
}

#[tokio::test]
async fn a_film_in_the_place_of_a_series_is_not_its_episode_list() {
    let fixture = Fixture::new().await;
    let engine = with_known_shows(&fixture).await;
    {
        let mut site = fixture.site();
        site.shows.insert(1, (9, "A Film"));
        site.own_episodes = vec![(9, "1")];
    }
    let address = engine.source_ref(SECOND, Mode::Sub).await.unwrap();

    let episodes = engine.refresh_episodes(None, &address, Mode::Sub).await;

    assert_eq!(episodes.unwrap().len(), 3);
    assert_eq!(
        fixture.source.started(),
        [
            "fallback -S 2 Second Show",
            "fallback Second Show",
            "fallback -S 3 Second Show"
        ]
    );
}

#[tokio::test]
async fn a_lookup_that_did_not_reach_the_source_does_not_count() {
    let fixture = Fixture::new().await;
    let engine = fixture.start().await;
    engine.search("show", SUB).await.unwrap();
    let engine = fixture.start_in_fallback().await;
    let reports = engine.reach();
    let offline = "Connection error: could not fetch https://example.invalid/a (no HTTP response)";
    for (message, expected) in [
        (offline, "engine.network"),
        ("Program curl not found", "engine.dependency_missing"),
        (offline, "engine.network"),
        (offline, "engine.network"),
    ] {
        fixture.site().broken = Some(message);
        assert_eq!(code(engine.source_ref(SECOND, Mode::Sub).await), expected);
        // The missing program says nothing about the network.
        assert!(!*reports.borrow());
    }
    fixture.site().broken = None;
    assert_eq!(code(engine.source_ref(SECOND, Mode::Sub).await), "ok");
    assert!(*reports.borrow());
}

#[tokio::test]
async fn an_empty_answer_replaces_no_list_and_is_not_kept() {
    let fixture = Fixture::new().await;
    let engine = fixture.start().await;
    let shows = engine.search("show", SUB).await.unwrap();
    let show = &shows[1].source_ref;
    assert_eq!(
        engine.episodes(None, show, Mode::Sub).await.unwrap().len(),
        3
    );
    fixture.site().episodes = "";
    let missing = engine.resolve(None, show, &episode("3"), Mode::Sub).await;
    assert_eq!(missing, Err(EngineError::InvalidEpisode));
    fixture.source.started();
    assert_eq!(
        engine.episodes(None, show, Mode::Sub).await.unwrap().len(),
        3
    );
    assert_eq!(fixture.source.started(), [""; 0]);

    // A search with one result, which the script follows to its missing episodes.
    {
        let mut site = fixture.site();
        site.bridge_fits = false;
        site.shows = vec![(7, "Coming Soon")];
    }
    let shows = engine.search("soon", SUB).await.unwrap();
    fixture.site().episodes = "1 2";
    let list = engine.episodes(None, &shows[0].source_ref, Mode::Sub).await;
    assert_eq!(list.unwrap().len(), 2);
}

#[tokio::test]
async fn another_pack_asks_for_the_episodes_again() {
    let mut fixture = Fixture::new().await;
    let engine = fixture.start().await;
    let shows = engine.search("show", SUB).await.unwrap();
    let show = &shows[0].source_ref;
    engine.episodes(None, show, Mode::Sub).await.unwrap();

    fixture.bundled.id = "2-made-up-1".into();
    fixture.write_resource(SCRIPT, BRIDGE);
    fixture.site().episodes = "1 2 3 4 5";
    let engine = fixture.start().await;
    fixture.source.started();

    // Neither shown nor used to check a number.
    let gone = engine.resolve(None, show, &episode("2.5"), Mode::Sub).await;
    assert_eq!(gone, Err(EngineError::InvalidEpisode));
    assert_eq!(
        engine.episodes(None, show, Mode::Sub).await.unwrap().len(),
        5
    );
    assert_eq!(
        fixture.source.started(),
        ["bridge episodes token-1 sub"],
        "asked once"
    );
}

#[tokio::test]
async fn a_shifted_search_is_dropped_however_it_was_typed() {
    let fixture = Fixture::new().await;
    let engine = fixture.start_in_fallback().await;
    let shows = engine.search("-show", SUB).await.unwrap();
    fixture.site().shows.insert(0, (9, "New Show"));
    engine
        .resolve(None, &shows[1].source_ref, &episode("1"), Mode::Sub)
        .await
        .unwrap();

    let again = engine.search("-show", SUB).await.unwrap();

    assert_eq!(titles(&again)[0], "New Show");
}

#[tokio::test]
async fn one_failed_play_is_one_failure_of_one_show() {
    let fixture = Fixture::new().await;
    let engine = fixture.start_in_fallback().await;
    let shows = engine.search("show", SUB).await.unwrap();
    {
        let mut site = fixture.site();
        site.shows.insert(0, (9, "New Show"));
        site.broken_search = Some(REFUSED);
    }
    let banner = engine.banner();
    let play = async |show: usize| {
        let show = &shows[show].source_ref;
        let result = engine.resolve(None, show, &episode("1"), Mode::Sub).await;
        assert_eq!(code(result), "engine.http_status");
    };

    play(1).await;
    let rows = fixture.database.health(2).await.unwrap();
    assert_eq!([&*rows[0].op, &*rows[1].op], ["resolve", "search"]);
    assert_eq!(rows[0].show_key, rows[1].show_key);
    play(2).await;
    assert!(!*banner.borrow(), "two failures");
    play(1).await;
    assert!(*banner.borrow(), "three failures of two shows");
}
