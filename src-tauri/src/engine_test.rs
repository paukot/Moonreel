// SPDX-License-Identifier: GPL-3.0-or-later
//! The engine as the host puts it together. The packs are made up: a script of
//! `engine/fixtures/` beside the real bridge.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use moonreel_common::paths::AppPaths;
use moonreel_engine::env::EngineEnv;
use moonreel_storage::settings::SettingsDefaults;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tauri::async_runtime::block_on;
use tempfile::TempDir;
use tokio::sync::watch;

use super::{Places, check_env, forward, health_banner, inherited};
use crate::commands::app::bootstrap;
use crate::commands::engine::search;
use crate::logging::Logging;
use crate::overrides::Overrides;
use crate::state::{AppState, Told};

const ID: &str = "5.2.4-e2e-1";

/// A program that answers with `answer`, as one that is asked for its version does.
#[cfg(unix)]
pub(crate) fn program(path: PathBuf, answer: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;

    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, format!("#!/bin/sh\necho {answer}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn engine_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../engine")
}

/// A script of `engine/fixtures/fake-ani-cli/`, and the bridge of this build.
pub(crate) fn scripts(name: &str) -> (String, String) {
    let folder = engine_folder().join("fixtures/fake-ani-cli").join(name);
    let script = fs::read_to_string(folder.join("ani-cli"))
        .unwrap()
        .replace("@CLIP@", "http://127.0.0.1:1/clip.mp4");
    let pin = fs::read_to_string(engine_folder().join("manifest/bundled.json")).unwrap();
    let pin: Value = serde_json::from_str(&pin).unwrap();
    let bridge = engine_folder()
        .join("..")
        .join(pin["bridge"]["path"].as_str().unwrap());
    (script, fs::read_to_string(bridge).unwrap())
}

/// Writes the test pack into `<root>/<ID>` and returns that folder. `edit` changes what
/// `pack.json` says.
pub(crate) fn fake_pack(root: &Path, edit: impl FnOnce(&mut Value)) -> PathBuf {
    fake_pack_of("e2e", root, edit)
}

/// The same with another script of `engine/fixtures/fake-ani-cli/`.
pub(crate) fn fake_pack_of(script: &str, root: &Path, edit: impl FnOnce(&mut Value)) -> PathBuf {
    let folder = root.join(ID);
    fs::create_dir_all(&folder).unwrap();
    let (script, bridge) = scripts(script);
    let hash = |text: &str| hex::encode(Sha256::digest(text));
    let mut description = json!({
        "id": ID, "ani_cli_version": "5.2.4",
        "ani_cli_commit": "0000000000000000000000000000000000000000",
        "ani_cli_sha256": hash(&script), "provider": "e2e", "bridge_protocol": 1,
        "bridge_sha256": hash(&bridge), "mode_scope": "links", "min_app_version": "0.1.0",
        "origin": "bundled", "installed_at": "2026-12-26T00:00:00Z"
    });
    edit(&mut description);
    fs::write(folder.join("ani-cli"), script).unwrap();
    fs::write(folder.join("moonreel-bridge.sh"), bridge).unwrap();
    fs::write(folder.join("pack.json"), description.to_string()).unwrap();
    folder
}

pub(crate) struct Host {
    folder: TempDir,
}

impl Host {
    pub(crate) fn new() -> Self {
        Self {
            folder: TempDir::new().unwrap(),
        }
    }

    pub(crate) fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    pub(crate) fn overrides(&self, pack: Option<PathBuf>) -> Overrides {
        Overrides {
            data: Some(self.path("data")),
            pack,
            ..Overrides::default()
        }
    }

    /// A search path with the programs the engine runs and no player, so that a test neither
    /// finds nor starts one of the machine's, also not to ask for its version.
    fn search_path(&self) -> OsString {
        let folder = self.path("bin");
        fs::create_dir_all(&folder).unwrap();
        #[cfg(unix)]
        {
            let machine = std::env::var_os("PATH").unwrap_or_default();
            for name in ["sh", "sed", "grep", "curl"] {
                let mut found = std::env::split_paths(&machine).map(|one| one.join(name));
                let link = folder.join(name);
                if let Some(program) = found.find(|program| program.is_file())
                    && !link.exists()
                {
                    std::os::unix::fs::symlink(program, link).unwrap();
                }
            }
        }
        folder.into()
    }

    /// The host with its services. An `e2e` build has them only with a made-up pack, which a
    /// normal build passes over.
    pub(crate) fn start_with_services(&self) -> AppState {
        let pack = fake_pack(&self.path("fake"), |_| {});
        self.start(&self.overrides(Some(pack)))
    }

    /// The host after its start, with an app that brings no pack of its own.
    pub(crate) fn start(&self, overrides: &Overrides) -> AppState {
        self.start_telling(overrides).0
    }

    /// With what the services tell the page.
    pub(crate) fn start_telling(&self, overrides: &Overrides) -> (AppState, Option<Told>) {
        let overrides = &Overrides {
            search_path: Some(self.search_path()),
            ..overrides.clone()
        };
        let paths = AppPaths::new(
            self.path("data"),
            self.path("cache"),
            self.path("logs"),
            self.path("videos"),
        );
        paths.create().unwrap();
        let logging = Logging::start(paths.logs(), None);
        // As the app has it: a reset refuses a default that is not a full path.
        let defaults = SettingsDefaults {
            downloads_folder: paths.default_downloads().to_string_lossy().into_owned(),
            pre_release: true,
        };
        let database = paths.database();
        let mut state = block_on(AppState::open(&database, defaults, "1.2.3".into(), logging));
        state.start_catalog(paths.images(), overrides);
        state.start_updater(overrides);
        state.start_history(self.path("ani-hsts"));
        if let Ok(catalog) = state.catalog() {
            // A test asks nobody.
            catalog.set_http(None);
        }
        let places = Places {
            paths,
            home: self.path("home"),
            runtime: Some(self.path("run")),
            resources: self.path("resources"),
        };
        let told = block_on(state.start_services(places, overrides));
        (state, told)
    }

    fn installed_packs(&self) -> usize {
        fs::read_dir(self.path("data/engine/packs")).map_or(0, Iterator::count)
    }
}

fn code_of_a_search(state: &AppState) -> String {
    let opts = serde_json::from_value(json!({ "mode": "sub", "exact": false })).unwrap();
    block_on(search(state, "one piece", opts)).unwrap_err().code
}

#[cfg(unix)]
#[test]
fn the_programs_of_an_image_are_none_of_the_system() {
    let vars = [
        ("APPDIR", "/tmp/.mount_moon"),
        ("PATH", "/tmp/.mount_moon/usr/bin:/usr/bin"),
        ("LANG", "de_DE.UTF-8"),
    ];

    let inherited = inherited(vars.map(|(name, value)| (name.into(), value.into())));

    assert_eq!(inherited["PATH"], "/usr/bin");
    assert_eq!(inherited["LANG"], "de_DE.UTF-8");
    assert!(!inherited.contains_key("APPDIR"));
}

#[test]
fn without_a_pack_the_app_starts_and_says_so() {
    let host = Host::new();

    let state = host.start(&Overrides::default());

    assert_eq!(code_of_a_search(&state), "engine.no_pack");
    let answer = serde_json::to_value(bootstrap(&state)).unwrap();
    assert_eq!(answer["engine"]["pack"], Value::Null);
}

#[test]
fn without_a_database_the_engine_commands_give_the_reason() {
    let host = Host::new();
    fs::create_dir_all(host.path("data")).unwrap();
    fs::write(host.path("data/moonreel.db"), "rubbish ".repeat(200)).unwrap();

    let state = host.start(&Overrides::default());

    assert_eq!(code_of_a_search(&state), "storage.corrupt");
}

#[test]
fn the_banner_is_raised_with_a_code_and_cleared_with_nothing() {
    let raised = serde_json::to_value(health_banner(true)).unwrap();

    assert_eq!(
        raised,
        json!({ "level": "warning", "code": "engine.source_changed" })
    );
    assert_eq!(
        serde_json::to_value(health_banner(false)).unwrap(),
        Value::Null
    );
}

#[test]
fn every_later_change_is_handed_on() {
    let (changes, receiver) = watch::channel(1);
    let seen = std::sync::Mutex::new(Vec::new());

    block_on(async {
        let forwarding = forward(receiver, |value| seen.lock().unwrap().push(*value));
        let changing = async {
            changes.send(2).unwrap();
            drop(changes);
        };
        tokio::join!(forwarding, changing);
    });

    assert_eq!(*seen.lock().unwrap(), [2]);
}

#[cfg(not(feature = "e2e"))]
#[test]
fn a_normal_build_runs_no_pack_from_a_test_folder() {
    let host = Host::new();
    let pack = fake_pack(&host.path("fake"), |_| {});

    let state = host.start(&host.overrides(Some(pack)));

    assert_eq!(code_of_a_search(&state), "engine.no_pack");
    assert_eq!(host.installed_packs(), 0);
}

/// An `e2e` build runs a made-up pack and nothing else (docs/15-testing.md, End-to-end).
#[cfg(feature = "e2e")]
mod e2e {
    use moonreel_catalog::{Rematch, ResultGuess};
    use moonreel_common::ids::{AnilistId, EpisodeNumber, LocalId, Mode, QualityPref, SourceShow};
    use moonreel_engine::pack::{Bundled, PackInfo};
    use moonreel_engine::{EngineMode, WantedShow};
    use moonreel_player::{PlaybackRequest, PlayerState, StartAt};
    use moonreel_storage::StoredSource;

    use super::*;
    use crate::commands::catalog::{identify, open_result, rematch};
    use crate::commands::engine::{episodes, self_test};
    use crate::engine::is_a_test_pack;
    use crate::identity::Change;

    #[test]
    fn without_a_test_pack_there_is_no_player() {
        let host = Host::new();

        let state = host.start(&Overrides::default());

        assert_eq!(state.player().err().unwrap().code, "engine.no_pack");
    }

    /// Has a version, and ends at once when it should play.
    #[cfg(unix)]
    fn fake_mpv(host: &Host) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;

        let mpv = host.path("my mpv");
        fs::write(&mpv, "#!/bin/sh\necho 'mpv 0.99.0'\n").unwrap();
        fs::set_permissions(&mpv, fs::Permissions::from_mode(0o700)).unwrap();
        mpv
    }

    #[cfg(unix)]
    fn choose_mpv(state: &AppState, mpv: &Path) {
        let store = state.settings_store().unwrap();
        block_on(store.set("players.mpv_path", &json!(mpv))).unwrap();
        block_on(state.apply_settings());
    }

    #[cfg(unix)]
    #[test]
    fn a_chosen_mpv_is_used_at_once() {
        let host = Host::new();
        let pack = fake_pack(&host.path("fake"), |_| {});
        let state = host.start(&host.overrides(Some(pack)));
        let mpv = fake_mpv(&host);
        // Whatever is installed here is known by now.
        block_on(state.player().unwrap().backends());

        choose_mpv(&state, &mpv);

        let backends = block_on(state.player().unwrap().backends());
        assert_eq!(backends[0].version.as_deref(), Some("0.99.0"));
        assert_eq!(backends[0].path.as_deref(), mpv.to_str());
        assert!(backends[1..].iter().all(|one| !one.available));
    }

    #[cfg(unix)]
    #[test]
    fn nothing_starts_once_the_app_has_ended() {
        let host = Host::new();
        let pack = fake_pack(&host.path("fake"), |_| {});
        let state = host.start(&host.overrides(Some(pack)));

        block_on(state.close());

        assert_eq!(code_of_a_search(&state), "engine.cancelled");
    }

    /// The script runs need a POSIX shell, which not every Windows machine has on its path.
    #[cfg(unix)]
    #[test]
    fn the_test_pack_answers_search_episodes_and_the_self_test() {
        let host = Host::new();
        let pack = fake_pack(&host.path("fake"), |_| {});

        let state = host.start(&host.overrides(Some(pack)));

        let status = state.engine_status();
        assert_eq!(status.pack.as_deref(), Some(ID));
        assert_eq!(status.mode, Some(EngineMode::Bridge));
        let opts = serde_json::from_value(json!({ "mode": "sub", "exact": true })).unwrap();
        let shows = block_on(search(&state, "one piece", opts)).unwrap();
        assert_eq!(shows[0].title, "one piece");
        let show = WantedShow::Anilist(AnilistId(1));
        for refresh in [false, true] {
            let list = block_on(episodes(&state, show, Mode::Sub, refresh)).unwrap();
            let numbers: Vec<_> = list.iter().map(|number| number.0.as_str()).collect();
            assert_eq!(numbers, ["1", "2", "3"]);
        }
        let used = state.engine().unwrap().source_used();
        let report = serde_json::to_value(block_on(self_test(&state)).unwrap()).unwrap();
        // It counts as the user's own use of the source.
        assert!(used.has_changed().unwrap());
        assert_eq!(report["mode"], "bridge");
        let steps = report["steps"].as_array().unwrap();
        assert_eq!(steps.len(), 3);
        assert!(
            steps.iter().all(|step| step.get("error").is_none()),
            "{report}"
        );
        let answer = serde_json::to_value(bootstrap(&state)).unwrap();
        assert_eq!(answer["engine"]["mode"], "bridge");
    }

    #[test]
    fn without_a_fake_pack_nothing_is_installed_or_run() {
        let host = Host::new();
        // What a normal build would install from here is not looked at.
        fake_pack(&host.path("resources"), |_| {});

        let state = host.start(&host.overrides(None));

        // No engine at all, so there is nothing that could install or run a pack.
        assert!(state.engine().is_err());
        assert_eq!(code_of_a_search(&state), "engine.no_pack");
        assert_eq!(host.installed_packs(), 0);
    }

    #[test]
    fn a_pack_is_not_run_without_a_data_folder_of_its_own() {
        let host = Host::new();
        let pack = fake_pack(&host.path("fake"), |_| {});
        let overrides = Overrides {
            pack: Some(pack),
            ..Overrides::default()
        };

        let state = host.start(&overrides);

        assert_eq!(code_of_a_search(&state), "engine.no_pack");
        assert_eq!(host.installed_packs(), 0);
    }

    #[test]
    fn a_folder_that_is_not_a_test_pack_is_refused() {
        let host = Host::new();
        let missing = host.path("fake/nothing");
        let real = fake_pack(&host.path("real"), |description| {
            description["provider"] = "another".into();
        });
        let tampered = fake_pack(&host.path("tampered"), |_| {});
        fs::write(tampered.join("ani-cli"), "#!/bin/sh\n").unwrap();

        for pack in [missing, real, tampered] {
            let state = host.start(&host.overrides(Some(pack.clone())));

            assert_eq!(code_of_a_search(&state), "engine.no_pack", "{pack:?}");
            assert_eq!(host.installed_packs(), 0);
        }
    }

    #[test]
    fn the_script_of_this_build_is_never_a_test_pack() {
        let real = Bundled::read().unwrap();
        let folder = TempDir::new().unwrap();
        let pack = fake_pack(folder.path(), |_| {});
        let text = fs::read_to_string(pack.join("pack.json")).unwrap();
        let mut info: PackInfo = serde_json::from_str(&text).unwrap();
        assert!(is_a_test_pack(&info, &real));

        info.ani_cli_sha256 = real.ani_cli.sha256.clone();

        assert!(!is_a_test_pack(&info, &real));
    }

    /// Results without an AniList ID, and a pack whose runs name the true one: 41 for the
    /// first result of a search.
    #[cfg(unix)]
    struct Unnamed {
        _host: Host,
        state: AppState,
        told: Told,
        shown: SourceShow,
    }

    #[cfg(unix)]
    impl Unnamed {
        const TRUE_ID: AnilistId = AnilistId(41);

        fn new() -> Self {
            let host = Host::new();
            // The bridge finds nothing to load in it, and the engine goes over by itself.
            let pack = fake_pack_of("fallback", &host.path("fake"), |_| {});
            let (state, told) = host.start_telling(&host.overrides(Some(pack)));
            choose_mpv(&state, &fake_mpv(&host));
            let opts = serde_json::from_value(json!({ "mode": "sub", "exact": false })).unwrap();
            let shown = block_on(search(&state, "Lantern", opts)).unwrap().remove(0);
            assert_eq!(state.engine_status().mode, Some(EngineMode::Fallback));
            assert_eq!((shown.title.as_str(), shown.anilist_id), ("Lantern", None));
            Self {
                _host: host,
                state,
                told: told.unwrap(),
                shown,
            }
        }

        fn local(&self) -> LocalId {
            self.shown.local_id.unwrap()
        }

        fn open_as(&self, id: AnilistId) {
            let guess = ResultGuess {
                anilist_id: id,
                confidence: 0.95,
                tentative: false,
            };
            let opened = block_on(open_result(&self.state, &self.shown, guess));
            assert_eq!(opened.unwrap(), WantedShow::Anilist(id));
        }

        fn source_of(&self, id: AnilistId) -> Option<StoredSource> {
            block_on(self.state.database().unwrap().source_of(id, "e2e")).unwrap()
        }

        /// Plays the first episode until its player has ended, which is after the resolve.
        fn play(&self, show: WantedShow) -> Option<AnilistId> {
            let player = self.state.player().unwrap();
            let mut snapshots = player.snapshots();
            player.play(PlaybackRequest {
                show,
                title: "Lantern".into(),
                episode: EpisodeNumber("1".into()),
                mode: Mode::Sub,
                quality: QualityPref::Best,
                start: StartAt::Beginning,
                backend: None,
                queue: Vec::new(),
            });
            block_on(async {
                let ended = snapshots
                    .wait_for(|shown| {
                        shown
                            .as_ref()
                            .is_some_and(|now| now.state == PlayerState::Error)
                    })
                    .await
                    .unwrap();
                ended.as_ref().unwrap().anilist_id
            })
        }
    }

    #[cfg(unix)]
    #[test]
    fn playing_a_guessed_show_confirms_its_id() {
        let host = Unnamed::new();
        host.open_as(Unnamed::TRUE_ID);
        assert!(!host.source_of(Unnamed::TRUE_ID).unwrap().verified);

        let played = host.play(WantedShow::Anilist(Unnamed::TRUE_ID));

        assert_eq!(played, Some(Unnamed::TRUE_ID));
        assert!(host.source_of(Unnamed::TRUE_ID).unwrap().verified);
    }

    #[cfg(unix)]
    #[test]
    fn playing_a_wrongly_guessed_show_corrects_it_everywhere() {
        let mut host = Unnamed::new();
        let wrong = AnilistId(7);
        host.open_as(wrong);

        host.play(WantedShow::Anilist(wrong));

        let changes = &mut host.told.changes;
        let mut told = Vec::new();
        while !matches!(told.last(), Some(Change::Toast(_))) {
            told.push(block_on(changes.recv()).unwrap());
        }
        let Some(Change::Toast(toast)) = told.pop() else {
            unreachable!()
        };
        assert_eq!(
            told,
            [Change::Library(wrong), Change::Library(Unnamed::TRUE_ID)]
        );
        assert_eq!(
            serde_json::to_value(toast).unwrap(),
            json!({ "code": "catalog.matched", "params": { "title": "Lantern" }, "level": "info" })
        );
        assert!(host.source_of(Unnamed::TRUE_ID).unwrap().verified);
        assert_eq!(host.source_of(wrong), None);
        let player = host.state.player().unwrap().snapshot().unwrap();
        assert_eq!(player.anilist_id, Some(Unnamed::TRUE_ID));
    }

    #[cfg(unix)]
    #[test]
    fn a_show_without_an_id_is_identified_by_one_resolve() {
        let host = Unnamed::new();

        let id = block_on(identify(&host.state, host.local())).unwrap();

        assert_eq!(id, Unnamed::TRUE_ID);
        assert!(host.source_of(id).unwrap().verified);
    }

    #[cfg(unix)]
    #[test]
    fn a_match_chosen_by_hand_is_told_and_stays() {
        let mut host = Unnamed::new();
        let chosen = AnilistId(7);

        let local = WantedShow::Local(host.local());
        let opened = block_on(rematch(&host.state, local, Rematch::Anilist(chosen))).unwrap();

        assert_eq!(opened, WantedShow::Anilist(chosen));
        let changes = &mut host.told.changes;
        assert_eq!(block_on(changes.recv()), Some(Change::Library(chosen)));
        host.play(opened);
        assert!(host.source_of(chosen).unwrap().manual);
    }
}

#[test]
fn a_version_check_gets_only_what_it_needs() {
    let env = EngineEnv {
        inherited: BTreeMap::from([
            ("XDG_DATA_HOME".into(), "/elsewhere".into()),
            ("OF_THE_USER".into(), "x".into()),
            (
                "https_proxy".into(),
                "http://name:secret@example.invalid".into(),
            ),
        ]),
        proxy: "http://name:secret@example.invalid".into(),
        ..EngineEnv::default()
    };

    let checks = check_env(&env).unwrap();

    assert!(checks.contains(&("XDG_DATA_HOME".into(), "/elsewhere".into())));
    let mut names: Vec<_> = checks
        .iter()
        .filter_map(|(name, _)| name.to_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["HOME", "PATH", "TEMP", "TMPDIR", "XDG_DATA_HOME"]);
}
