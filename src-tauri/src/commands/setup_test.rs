// SPDX-License-Identifier: GPL-3.0-or-later
//! The host with its own tools, on a machine that has none but the made-up ones.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use moonreel_common::error::CommandError;
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref};
use moonreel_downloads::{DownloadCommand, DownloadItem, DownloadTarget};
use moonreel_engine::EngineStatus;
use moonreel_storage::settings::{Backend, SubtitleHandling};
use moonreel_tools::managed::ManagedTool;
use moonreel_tools::setup::{SetupTool, ToolOrigin, ToolPlace, ToolStatus};
use serde_json::json;
use tauri::async_runtime::block_on;

use super::{SetupRecord, accept_notice, clear_path, finish, record, remove, use_path};
use crate::engine::engine_test::Host;
use crate::state::AppState;

fn program(path: PathBuf, answer: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;

    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, format!("#!/bin/sh\necho {answer}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn status(state: &AppState, id: SetupTool) -> ToolStatus {
    let status = block_on(state.setup().unwrap().status(false));
    status.tools.into_iter().find(|tool| tool.id == id).unwrap()
}

fn choose(state: &AppState, tool: SetupTool, path: &Path) -> Result<String, CommandError> {
    block_on(use_path(state, tool, path))
}

/// Without keys, as every build is until there are real ones.
#[test]
fn the_page_is_told_that_nothing_can_be_installed_and_why() {
    let host = Host::new();
    let state = host.start_with_services();

    let answer = block_on(state.setup().unwrap().status(true));
    let answer = serde_json::to_value(answer).unwrap();
    assert_eq!(answer["list"], json!({ "state": "untrusted" }));
    let tools = answer["tools"].as_array().unwrap();
    let yt_dlp = tools.iter().find(|tool| tool["id"] == "yt_dlp").unwrap();
    assert_eq!(yt_dlp["place"], "missing");
    let reason = if cfg!(feature = "managed-downloads") {
        "untrusted"
    } else {
        "disabled"
    };
    assert_eq!(yt_dlp["no_download"], reason);

    let refused = state.setup().unwrap().install(ManagedTool::YtDlp);
    let expected = if cfg!(feature = "managed-downloads") {
        "setup.no_list"
    } else {
        "setup.unsupported_platform"
    };
    assert_eq!(CommandError::from(refused.unwrap_err()).code, expected);
    block_on(state.close());
}

#[test]
fn a_file_is_chosen_only_if_it_does_all_the_tool_is_for() {
    let host = Host::new();
    let state = host.start_with_services();
    let refused = |tool, path: &Path| {
        let error = choose(&state, tool, path).unwrap_err();
        assert_eq!(error.code, "setup.path_invalid", "{path:?}");
    };

    let yt_dlp = program(host.path("own/yt-dlp"), "2026.12.12");
    choose(&state, SetupTool::YtDlp, &yt_dlp).unwrap();
    let found = status(&state, SetupTool::YtDlp);
    assert_eq!(found.origin, Some(ToolOrigin::User));
    assert_eq!(found.user_path, Some(yt_dlp.display().to_string()));

    let ffmpeg = program(host.path("own/ffmpeg"), "ffmpeg version 8.0");
    refused(SetupTool::Ffmpeg, &ffmpeg);
    program(host.path("own/ffprobe"), "ffprobe version 8.0");
    choose(&state, SetupTool::Ffmpeg, &ffmpeg).unwrap();
    refused(SetupTool::Ffmpeg, &yt_dlp);
    let old = program(host.path("old/ffmpeg"), "ffmpeg version 4.4.2");
    program(host.path("old/ffprobe"), "ffprobe version 4.4.2");
    let error = choose(&state, SetupTool::Ffmpeg, &old).unwrap_err();
    let error = serde_json::to_value(error).unwrap();
    assert_eq!(error["code"], "setup.version_too_old");
    let params = json!({ "tool": "ffmpeg", "found": "4.4.2", "needed": "5.0.0" });
    assert_eq!(error["params"], params);
    assert_eq!(status(&state, SetupTool::Ffmpeg).place, ToolPlace::Found);

    refused(SetupTool::Curl, &program(host.path("own/curl"), "curl 8.0"));

    // One that has gone is still named, so that it can be cleared.
    std::fs::remove_file(&yt_dlp).unwrap();
    let gone = status(&state, SetupTool::YtDlp);
    assert_eq!(gone.place, ToolPlace::Missing);
    assert!(gone.user_path.is_some());
    block_on(clear_path(&state, SetupTool::YtDlp)).unwrap();
    assert_eq!(status(&state, SetupTool::YtDlp).user_path, None);
    block_on(state.close());
}

/// The setup and the Tools page take the row of the player from this: Syncplay plays through
/// another player, and a play does not fall back to it.
#[test]
fn syncplay_is_not_what_a_play_would_use_unless_it_was_picked() {
    let host = Host::new();
    let state = host.start_with_services();
    let syncplay = program(host.path("own/syncplay"), "Syncplay 1.7");
    choose(&state, SetupTool::Syncplay, &syncplay).unwrap();
    let used = || {
        let backends = block_on(state.player().unwrap().backends());
        backends.iter().find(|one| one.used).map(|one| one.backend)
    };

    assert_eq!(used(), None);
    let store = state.settings_store().unwrap();
    let key = "playback.default_backend";
    block_on(store.set_from_page(key, &json!("syncplay"))).unwrap();
    assert_eq!(used(), Some(Backend::Syncplay));
    block_on(state.close());
}

#[test]
fn the_status_names_the_mpv_that_the_player_would_start() {
    let host = Host::new();
    let state = host.start_with_services();
    let own = program(host.path("bin/mpv"), "mpv v0.41.0");
    let flatpak = program(host.path("bin/flatpak"), "mpv v0.42.0");
    let used = || {
        let mpv = status(&state, SetupTool::Mpv);
        (mpv.path.map(PathBuf::from), mpv.origin)
    };
    assert_eq!(used(), (Some(own), Some(ToolOrigin::System)));

    let store = state.settings_store().unwrap();
    block_on(store.set_from_page("players.mpv_flatpak", &json!(true))).unwrap();
    assert_eq!(used(), (Some(flatpak.clone()), Some(ToolOrigin::Flatpak)));

    // The player starts no other one then.
    std::fs::remove_file(flatpak).unwrap();
    assert_eq!(used(), (None, None));
    block_on(state.close());
}

#[test]
fn looking_again_also_corrects_what_the_engine_page_shows() {
    let host = Host::new();
    let state = host.start_with_services();
    let mut told = state.engine().unwrap().status_changes();
    let installed = program(host.path("bin/curl_chrome136"), "curl 8.0");

    block_on(state.setup().unwrap().status(true));

    let shows_it = |status: &EngineStatus| status.curl.as_ref() == Some(&installed);
    block_on(told.wait_for(shows_it)).unwrap();
    block_on(state.close());
}

#[test]
fn a_chosen_curl_impersonate_is_what_the_engine_uses_unless_it_is_off() {
    let host = Host::new();
    let state = host.start_with_services();
    let other = program(host.path("own/curl-impersonate"), "curl 8.0");
    let error = choose(&state, SetupTool::CurlImpersonate, &other).unwrap_err();
    assert_eq!(error.code, "setup.path_invalid", "the script finds no such");
    let unusable = program(host.path("a:b/curl_chrome136"), "curl 8.0");
    choose(&state, SetupTool::CurlImpersonate, &unusable).unwrap_err();

    let better = program(host.path("bin/curl_firefox135"), "curl 8.0");
    let loser = program(host.path("own/curl_chrome116"), "curl 8.0");
    let error = choose(&state, SetupTool::CurlImpersonate, &loser).unwrap_err();
    let error = serde_json::to_value(error).unwrap();
    assert_eq!(error["code"], "setup.other_first");
    let params = json!({ "tool": "curl-impersonate", "path": better });
    assert_eq!(error["params"], params);
    std::fs::remove_file(better).unwrap();

    let chosen = program(host.path("own/curl_chrome136"), "curl 8.0");
    choose(&state, SetupTool::CurlImpersonate, &chosen).unwrap();
    assert_eq!(state.engine_status().curl, Some(chosen.clone()));

    let store = state.settings_store().unwrap();
    let set = |mode: &str| {
        block_on(store.set_from_page("engine.use_curl_impersonate", &json!(mode))).unwrap();
        block_on(state.apply_settings());
    };
    set("off");
    assert_ne!(state.engine_status().curl, Some(chosen.clone()));
    block_on(state.close());

    // Also from the start on.
    let state = host.start_with_services();
    assert_ne!(state.engine_status().curl, Some(chosen));
    block_on(state.close());
}

/// The queue is never told to begin here, so that no program is started.
#[test]
fn a_tool_is_not_removed_while_downloads_wait_for_it() {
    let host = Host::new();
    let state = host.start_with_services();
    let downloads = state.downloads().unwrap();
    let item = DownloadItem {
        anilist_id: AnilistId(7),
        episode: EpisodeNumber("2".into()),
        mode: Mode::Sub,
        quality: QualityPref::Best,
        subtitles: SubtitleHandling::Embed,
    };
    let added = block_on(downloads.enqueue(vec![item])).unwrap().added;

    let error = block_on(remove(&state, ManagedTool::Ffmpeg)).unwrap_err();
    assert_eq!(error.code, "setup.in_use");
    block_on(remove(&state, ManagedTool::CurlImpersonate)).unwrap();
    let target = DownloadTarget::Job(added[0].id);
    block_on(downloads.command(target, DownloadCommand::Pause)).unwrap();
    block_on(remove(&state, ManagedTool::Ffmpeg)).unwrap();
    block_on(state.close());
}

/// Only an `e2e` build trusts a key made in a test.
#[cfg(all(feature = "e2e", feature = "managed-downloads"))]
#[test]
fn a_tool_comes_from_the_server_of_the_test_and_is_used_until_it_is_removed() {
    use moonreel_tools::setup::SetupPhase;
    use moonreel_updates::SignedBy;
    use moonreel_updates::testing::{ThrowawayKeys, list};
    use sha2::{Digest, Sha256};
    use wiremock::matchers::path;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use crate::engine::engine_test::fake_pack;
    use crate::overrides::Overrides;

    let host = Host::new();
    let keys = ThrowawayKeys::default();
    let server = block_on(MockServer::start());
    let file = "#!/bin/sh\necho 2026.12.12\n";
    let mut signed = list(1, &[]);
    signed["tools"] = json!({ "yt-dlp": [{
        "version": "2026.12.12", "os": std::env::consts::OS, "arch": std::env::consts::ARCH,
        "urls": [format!("{}/yt-dlp", server.uri())],
        "sha256": hex::encode(Sha256::digest(file)), "size": file.len(),
        "archive": "none", "unpacked_size": file.len(),
        "bin": [{ "name": "yt-dlp", "path": "yt-dlp" }],
    }] });
    let files = [
        (
            "/engine-manifest.signed",
            keys.sign(SignedBy::Current, &signed),
        ),
        ("/yt-dlp", file.into()),
    ];
    for (place, bytes) in files {
        let answer = ResponseTemplate::new(200).set_body_bytes(bytes);
        block_on(
            Mock::given(path(place))
                .respond_with(answer)
                .expect(1)
                .mount(&server),
        );
    }
    let pack = fake_pack(&host.path("fake"), |_| {});
    let (state, told) = host.start_telling(&Overrides {
        manifest: Some(*server.address()),
        manifest_key: Some(keys.line(SignedBy::Current)),
        ..host.overrides(Some(pack))
    });
    let mut told = told.unwrap().setup;
    block_on(state.updates().unwrap().refresh_list()).unwrap();

    // A command runs on the runtime too.
    block_on(async { state.setup().unwrap().install(ManagedTool::YtDlp) }).unwrap();
    let mut last = block_on(told.recv()).unwrap();
    while !matches!(last.phase, SetupPhase::Done | SetupPhase::Failed) {
        last = block_on(told.recv()).unwrap();
    }
    assert_eq!(last.error, None);
    let own = status(&state, SetupTool::YtDlp);
    assert_eq!(own.origin, Some(ToolOrigin::Managed));
    assert!(
        own.path
            .unwrap()
            .starts_with(host.path("data/tools").to_str().unwrap())
    );

    block_on(remove(&state, ManagedTool::YtDlp)).unwrap();
    assert_eq!(status(&state, SetupTool::YtDlp).place, ToolPlace::Missing);
    let left = std::fs::read_dir(host.path("data/tools/yt-dlp")).unwrap();
    assert_eq!(left.count(), 0);
    block_on(state.close());
}

#[test]
fn the_first_run_is_recorded_and_no_reset_forgets_it() {
    let host = Host::new();
    let state = host.start_with_services();
    assert_eq!(record(&state), SetupRecord::default());

    let accepted = block_on(accept_notice(&state)).unwrap();
    assert!(accepted.notice_accepted && !accepted.completed);
    let store = state.settings_store().unwrap();
    let when = store.internal().notice_accepted_at;
    block_on(accept_notice(&state)).unwrap();
    assert_eq!(store.internal().notice_accepted_at, when);

    let done = block_on(finish(&state, true)).unwrap();
    assert!(done.completed && done.anicli_import_offered);

    block_on(store.reset(None)).unwrap();
    assert_eq!(record(&state), done);
    // The page's own way of writing settings reaches none of it.
    let refused = block_on(store.set_from_page("setup.completed", &json!(false)));
    assert!(refused.is_err());
}
