// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref};
use moonreel_downloads::job::JobState;
use moonreel_downloads::{DownloadCommand, DownloadItem, DownloadTarget};
use moonreel_storage::settings::SubtitleHandling;
use tauri::async_runtime::block_on;

use crate::engine::engine_test::Host;
#[cfg(unix)]
use crate::engine::engine_test::program;

/// The queue is never told to begin here, so that no program is started.
#[test]
fn a_download_is_still_there_after_a_restart() {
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
    let target = DownloadTarget::Job(added[0].id);
    block_on(downloads.command(target, DownloadCommand::Pause)).unwrap();
    block_on(state.close());

    let state = host.start_with_services();
    let list = block_on(state.downloads().unwrap().list()).unwrap();
    assert_eq!(list.jobs.len(), 1);
    assert_eq!(list.jobs[0].status.state, JobState::Paused);
    assert_eq!(list.jobs[0].episode, EpisodeNumber("2".into()));
    block_on(state.close());
}

/// The host is asked how much room there is, and what is missing.
#[test]
fn an_estimate_names_the_tool_without_which_nothing_works() {
    let host = Host::new();
    let state = host.start_with_services();
    let item = DownloadItem {
        anilist_id: AnilistId(7),
        episode: EpisodeNumber("2".into()),
        mode: Mode::Sub,
        quality: QualityPref::Height(720),
        subtitles: SubtitleHandling::Embed,
    };
    let (downloads, discovery) = (state.downloads().unwrap(), state.discovery().unwrap());
    let found = block_on(crate::downloads::estimate(downloads, discovery, &[item]));
    let found = serde_json::to_value(found).unwrap();
    assert_eq!(found["needed_bytes"], 320_000_000);
    assert!(found["free_bytes"].is_u64(), "{found}");
    assert_eq!(found["tools_missing"]["code"], "downloads.tool_missing");
    assert_eq!(found["tools_missing"]["params"]["tool"], "ffmpeg");
    // There is none at all, so the command of this system would bring one.
    let has_command = block_on(moonreel_tools::distro::install_command()).is_some();
    assert_eq!(
        found["tools_missing"]["params"]["command"].is_string(),
        has_command
    );
    block_on(state.close());
}

/// The package that is there is the newest the system has, so its command changes nothing.
#[cfg(unix)]
#[test]
fn an_estimate_gives_no_command_for_an_ffmpeg_that_is_too_old() {
    let host = Host::new();
    program(host.path("bin/ffmpeg"), "ffmpeg version 4.4.2");
    program(host.path("bin/ffprobe"), "ffprobe version 4.4.2");
    let state = host.start_with_services();

    let (downloads, discovery) = (state.downloads().unwrap(), state.discovery().unwrap());
    let found = block_on(crate::downloads::estimate(downloads, discovery, &[]));
    let found = serde_json::to_value(found).unwrap();

    assert_eq!(found["tools_missing"]["code"], "downloads.tool_missing");
    assert_eq!(
        found["tools_missing"]["params"],
        serde_json::json!({ "tool": "ffmpeg", "reason": "too_old", "needed": "5.0.0" })
    );
    block_on(state.close());
}
