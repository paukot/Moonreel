// SPDX-License-Identifier: GPL-3.0-or-later
//! The bundle goes into a public report. These tests put everything private that the app can
//! meet into a data folder and a log, build the archive, and search every file of it.

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref};
use moonreel_common::paths::AppPaths;
use moonreel_storage::NewDownload;
use moonreel_storage::settings::{SettingsDefaults, SubtitleHandling};
use moonreel_tools::process::{Arg, Process, Processes};
use serde_json::json;
use tauri::async_runtime::block_on;
use tempfile::TempDir;
use zip::ZipArchive;

use super::bundle;
use crate::folders::Folders;
use crate::logging::Logging;
use crate::state::AppState;

const TITLE: &str = "Planted Show Title";

/// A full path as the system that runs the test writes it.
fn full(path: &str) -> String {
    if cfg!(windows) {
        format!("C:{}", path.replace('/', "\\"))
    } else {
        path.to_owned()
    }
}

fn folders(root: &Path) -> Folders {
    let home = root.join("home").join("al");
    let data = home
        .join(".local")
        .join("share")
        .join("dev.moonreel.client");
    let paths = AppPaths::new(
        data.clone(),
        home.join(".cache").join("dev.moonreel.client"),
        data.join("logs"),
        home.join("Videos"),
    );
    paths.create().unwrap();
    Folders {
        paths,
        home: Some(home),
        identifier: "dev.moonreel.client".into(),
    }
}

fn open(folders: &Folders, logs: &Path) -> AppState {
    let defaults = SettingsDefaults {
        downloads_folder: folders
            .paths
            .default_downloads()
            .to_string_lossy()
            .into_owned(),
        pre_release: true,
    };
    let logging = Logging::start(logs, folders.home.as_deref());
    let database = folders.paths.database();
    block_on(AppState::open(&database, defaults, "1.2.3".into(), logging))
}

/// A run of the app that leaves private things in the settings, the database and the log.
fn plant(folders: &Folders) {
    let state = open(folders, folders.paths.logs());
    let store = state.settings_store().unwrap();
    for (key, value) in [
        (
            "network.proxy",
            json!("socks5://proxyuser:hunter22@proxy.corp.lan:1080"),
        ),
        (
            "players.mpv_extra_args",
            json!(["--http-header-fields=Cookie: usersecret"]),
        ),
        (
            "players.custom_command",
            json!([full("/srv/tools/myplayer"), "--key=usersecret", "{url}"]),
        ),
        (
            "players.mpv_path",
            json!(full("/run/media/pat/Stick/bin/mpv")),
        ),
        (
            "downloads.folder",
            json!(full("/run/media/pat/Stick/Anime")),
        ),
        ("trackers.mal_client_id", json!("plantedclientid")),
        ("advanced.log_level", json!("debug")),
    ] {
        block_on(store.set(key, &value)).unwrap();
    }
    block_on(state.apply_settings());
    let database = state.database().unwrap();
    block_on(database.remember_search("hidden longing", 100)).unwrap();
    let job = NewDownload {
        anilist_id: AnilistId(4242),
        title: TITLE.into(),
        episode: EpisodeNumber("1".into()),
        mode: Mode::Sub,
        quality: QualityPref::Best,
        subtitles: SubtitleHandling::Embed,
        temp_dir: full("/run/media/pat/Stick/tmp"),
        target_path: full(&format!("/run/media/pat/Stick/Anime/{TITLE}/1.mp4")),
    };
    block_on(database.add_downloads(&[job], 100)).unwrap();

    // As the engine and the download tools start programs: one that the system has, that takes
    // any arguments and ends at once.
    let (program, first): (PathBuf, &[&str]) = if cfg!(windows) {
        // A copy in Moonreel's own folder, as its own tools are: the export keeps such a path,
        // and with it the arguments that follow on the line.
        let shell = folders.paths.data().join("cmd.exe");
        std::fs::copy(std::env::var_os("ComSpec").unwrap(), &shell).unwrap();
        (shell, &["/D", "/C", "rem"])
    } else {
        ("/bin/sh".into(), &["-c", "true"])
    };
    let planted = [
        Arg::Query("hidden longing".into()),
        Arg::Title(TITLE.into()),
        Arg::Title("sourceshowid99".into()),
        Arg::User("--proxy=usersecret".into()),
        Arg::Stream("https://cdn.streamy.to/v/plantedpath.m3u8?sig=plantedsig".into()),
    ];
    let process = Process {
        program,
        args: first
            .iter()
            .map(|&one| Arg::plain(one))
            .chain(planted)
            .collect(),
        env: Vec::new(),
        folder: folders.paths.data().to_owned(),
        timeout: Duration::from_secs(10),
        output_limit: 1024,
    };
    let processes = Processes::default();
    block_on(processes.run(process, &Default::default())).unwrap();

    let home = folders.home.as_ref().unwrap();
    let file = home
        .join("Private Folder")
        .join(format!("{TITLE} - 01.mkv"));
    tracing::warn!("GET https://cdn.streamy.to/v/plantedpath/a.ts?token=plantedtoken failed");
    tracing::warn!("curl: (6) Could not resolve host: api.sourceplace.to");
    tracing::warn!("curl: (7) Failed to connect to proxy.corp.lan port 1080");
    tracing::warn!("Authorization: Bearer plantedbearer");
    tracing::warn!("cannot write '{}': denied", file.display());
    tracing::warn!(path = ?Path::new(&full("/home/bob/secret-plan/a.mkv")), "a file stays");
    tracing::warn!(title = TITLE, "a download keeps its old name");
    tracing::warn!("no results for hidden longing");
    block_on(state.close());
}

fn entries(archive: Vec<u8>) -> Vec<(String, String)> {
    let mut archive = ZipArchive::new(Cursor::new(archive)).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut entry = archive.by_index(index).unwrap();
            let name = entry.name().unwrap().into_owned();
            let mut text = String::new();
            entry.read_to_string(&mut text).unwrap();
            (name, text)
        })
        .collect()
}

/// What may never be in any file of the bundle.
const PRIVATE: [&str; 27] = [
    "hidden longing",
    "hidden+longing",
    "hunter22",
    "proxyuser",
    "corp.lan",
    "envpass",
    "envuser",
    "env.proxy",
    "streamy",
    "plantedpath",
    "plantedsig",
    "sourceplace",
    "plantedtoken",
    "plantedbearer",
    "usersecret",
    "plantedclientid",
    "/run/media",
    "Stick",
    "Private Folder",
    "/home/bob",
    "secret-plan",
    "srv/tools",
    "home/al",
    "4242,",
    "episode\"",
    "show_key",
    "target_path",
];

fn private_variables(name: &str) -> Option<String> {
    match name {
        "all_proxy" => Some("http://envuser:envpass@env.proxy.lan:3128".into()),
        "LANG" => Some("en_GB.UTF-8".into()),
        _ => None,
    }
}

#[test]
fn nothing_private_is_in_any_file_of_the_bundle() {
    let root = TempDir::new().unwrap();
    let folders = folders(root.path());
    plant(&folders);
    // Written after the run, as a line from before the redactor would be.
    let old = folders.paths.logs().join("moonreel.log.2000-01-01");
    std::fs::write(&old, "old line https://cdn.streamy.to/a/plantedpath\n").unwrap();
    let state = open(&folders, &root.path().join("other-logs"));

    for remove_titles in [true, false] {
        let archive = block_on(bundle(&state, &folders, remove_titles, &private_variables));
        let files = entries(archive.unwrap());
        let names: Vec<&str> = files.iter().map(|(name, _)| &**name).collect();
        for expected in [
            "summary.txt",
            "engine.json",
            "tools.json",
            "players.json",
            "settings.json",
            "downloads.json",
            "trackers.json",
        ] {
            assert!(names.contains(&expected), "{expected} in {names:?}");
        }
        assert_eq!(names.iter().filter(|n| n.starts_with("logs/")).count(), 2);

        for (name, text) in &files {
            // Windows writes a path with `\`, which `Debug` and JSON double.
            let slashed = text.replace("\\\\", "/").replace('\\', "/");
            for private in PRIVATE {
                let found = text.contains(private) || slashed.contains(private);
                assert!(!found, "{private} in {name}: {text}");
            }
            // Titles stay only where the user left them: in the logs.
            if remove_titles || !name.starts_with("logs/") {
                assert!(!text.contains(TITLE), "a title in {name}: {text}");
                assert!(!text.contains("sourceshowid99"), "an ID in {name}: {text}");
            }
        }
        let file = |wanted: &str| &files.iter().find(|(name, _)| name == wanted).unwrap().1;
        let log: String = files
            .iter()
            .filter(|(name, _)| name.starts_with("logs/"))
            .map(|(_, text)| &**text)
            .collect();
        // What helps with a report is still there.
        assert!(log.contains("starting a program"), "{log}");
        assert!(log.contains("args=["), "{log}");
        assert!(log.contains("<query>"), "{log}");
        assert!(log.contains("https://<host>/v"), "{log}");
        assert_eq!(log.contains(TITLE), !remove_titles, "{log}");
        assert!(file("summary.txt").contains("Moonreel: 1.2.3"));
        assert!(file("summary.txt").contains("System locale: en_GB.UTF-8"));
        assert!(file("settings.json").contains("set (socks5, with sign-in)"));
        assert!(file("downloads.json").contains("\"queued\""));
    }
}

#[test]
fn a_damaged_database_still_gives_a_bundle() {
    let root = TempDir::new().unwrap();
    let folders = folders(root.path());
    std::fs::write(folders.paths.database(), "rubbish ".repeat(200)).unwrap();
    let state = open(&folders, folders.paths.logs());

    let files = entries(block_on(bundle(&state, &folders, true, &|_| None)).unwrap());

    let file = |wanted: &str| &files.iter().find(|(name, _)| name == wanted).unwrap().1;
    assert!(file("summary.txt").contains("Data: storage.corrupt"));
    assert!(file("downloads.json").contains("\"unavailable\": \"storage.corrupt\""));
    assert!(file("settings.json").contains("\"ui.theme\": \"dark\""));
}
