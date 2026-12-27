// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref};
use moonreel_downloads::job::JobState;
use moonreel_downloads::{DownloadCommand, DownloadItem, DownloadTarget};
use moonreel_storage::settings::SubtitleHandling;
use tauri::async_runtime::block_on;

use crate::engine::engine_test::Host;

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
