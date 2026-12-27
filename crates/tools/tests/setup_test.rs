// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(unix, feature = "managed"))]
#![allow(clippy::unwrap_used, clippy::panic)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use flate2::Compression;
use flate2::write::GzEncoder;
use moonreel_common::error::{CommandError, ErrorParam};
use moonreel_common::http::HttpClient;
use moonreel_common::install_kind::InstallKind;
use moonreel_common::pack::{ModeScope, PackInfo, PackOrigin};
use moonreel_storage::Database;
use moonreel_storage::settings::{SettingsDefaults, SettingsStore};
use moonreel_tools::discovery::Discovery;
use moonreel_tools::managed::{ManagedTool, Store};
use moonreel_tools::process::Processes;
use moonreel_tools::setup::{
    NoDownload, Setup, SetupParts, SetupPhase, SetupProgress, SetupProgresses, SetupTool, ToolList,
    ToolOrigin, ToolPlace, ToolStatus,
};
use moonreel_updates::testing::{ThrowawayKeys, list};
use moonreel_updates::{AppVersion, Bundled, Keys, SignedBy, Updates, UpdatesParts};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const YT_DLP: ManagedTool = ManagedTool::YtDlp;
const VERSION: &str = "2026.12.12";
const LIST: &str = "/engine-manifest.signed";

/// What the server on this machine has, and what it was asked for.
#[derive(Clone, Default)]
struct Files {
    files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Files {
    async fn serve(self) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap().to_string();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let files = self.clone();
                tokio::spawn(async move {
                    let mut request = vec![0; 4096];
                    let read = stream.read(&mut request).await.unwrap_or(0);
                    let request = String::from_utf8_lossy(&request[..read]).into_owned();
                    let path = request.split(' ').nth(1).unwrap_or_default().to_owned();
                    files.asked.lock().unwrap().push(path.clone());
                    let file = files.files.lock().unwrap().get(&path).cloned();
                    let (status, body) = match file {
                        Some(body) => ("200 OK", body),
                        None => ("404 Not Found", Vec::new()),
                    };
                    let size = body.len();
                    let head = format!(
                        "HTTP/1.1 {status}\r\ncontent-length: {size}\r\nconnection: close\r\n\r\n"
                    );
                    // One that begins and never goes on.
                    let is_stuck = path.starts_with("/stuck");
                    let sent = if is_stuck { &body[..1] } else { &body[..] };
                    // The other side hangs up on some of these.
                    let _ = stream.write_all(head.as_bytes()).await;
                    let _ = stream.write_all(sent).await;
                    if is_stuck {
                        std::future::pending::<()>().await;
                    }
                });
            }
        });
        address
    }
}

struct World {
    folder: TempDir,
    address: String,
    files: Files,
    signing: ThrowawayKeys,
    sequence: u64,
    setup: Arc<Setup>,
    told: SetupProgresses,
    updates: Arc<Updates>,
}

impl World {
    async fn new() -> Self {
        Self::with(|_| {}, false).await
    }

    async fn with(change: impl FnOnce(&mut SetupParts), without_keys: bool) -> Self {
        let folder = TempDir::new().unwrap();
        let files = Files::default();
        let address = files.clone().serve().await;
        let signing = ThrowawayKeys::default();
        let database = Database::open(&folder.path().join("test.db")).await;
        let database = database.unwrap();
        let defaults = SettingsDefaults {
            downloads_folder: "/videos".into(),
            pre_release: false,
        };
        let settings = SettingsStore::load(database.clone(), defaults).await;
        let keys = if without_keys {
            Keys::new("", "")
        } else {
            signing.keys()
        };
        let (updates, _) = Updates::open(UpdatesParts {
            database,
            settings: Arc::new(settings.unwrap()),
            packs: folder.path().join("packs"),
            bundled: Bundled {
                info: bundled(),
                released_at: 0,
            },
            app: AppVersion::parse("0.1.0").unwrap(),
            keys,
            places: vec![format!("http://{address}{LIST}")],
            lowest_sequence: 1,
            upstream: None,
            http: Some(HttpClient::only_for_tests(&address).unwrap()),
        })
        .await;
        let store = Store::new(folder.path().join("tools"));
        let bin = folder.path().join("bin");
        let discovery = Discovery::new(
            Processes::default(),
            bin.into(),
            Vec::new(),
            folder.path().join("scratch"),
            HashMap::new(),
        );
        let mut parts = SetupParts {
            updates: updates.clone(),
            discovery: Arc::new(discovery.with_managed(store.clone())),
            store,
            kind: InstallKind::System,
            wants_flatpak: Box::new(|| false),
            free_space: |_| Ok(u64::MAX),
        };
        change(&mut parts);
        let (setup, told) = Setup::open(parts).await;
        Self {
            folder,
            address,
            files,
            signing,
            sequence: 0,
            setup,
            told,
            updates,
        }
    }

    /// Puts the file on the server and gives the entry for it.
    fn entry(&self, place: &str, version: &str, programs: &[(&str, &str)]) -> Value {
        let (bytes, unpacked) = archive(programs);
        let entry = json!({
            "version": version,
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "urls": [format!("http://{}{place}", self.address)],
            "sha256": hex::encode(Sha256::digest(&bytes)),
            "size": bytes.len(),
            "archive": "tar.gz",
            "unpacked_size": unpacked,
            "bin": programs
                .iter()
                .map(|(name, _)| json!({ "name": name, "path": format!("top/{name}") }))
                .collect::<Vec<_>>(),
        });
        self.serve(place, bytes);
        entry
    }

    fn serve(&self, place: &str, bytes: Vec<u8>) {
        self.files.files.lock().unwrap().insert(place.into(), bytes);
    }

    fn publish(&mut self, tool: ManagedTool, entry: &Value) {
        self.sequence += 1;
        let mut list = list(self.sequence, &[]);
        list["tools"] = json!({ tool.name(): [entry] });
        let signed = self.signing.sign(SignedBy::Current, &list);
        self.serve(LIST, signed);
    }

    /// A list with one yt-dlp that works.
    fn publish_yt_dlp(&mut self, version: &str) {
        let place = format!("/{version}");
        let answer = format!("echo {version}");
        let entry = self.entry(&place, version, &[("yt-dlp", &answer)]);
        self.publish(YT_DLP, &entry);
    }

    fn asked(&self) -> Vec<String> {
        self.files.asked.lock().unwrap().clone()
    }

    /// Everything told until an installation has ended.
    async fn until_the_end(&mut self) -> Vec<SetupProgress> {
        let mut told = Vec::new();
        loop {
            let progress = self.told.recv().await.unwrap();
            told.push(progress.clone());
            use SetupPhase::{Cancelled, Done, Failed};
            if matches!(progress.phase, Done | Failed | Cancelled) {
                return told;
            }
        }
    }

    async fn install(&mut self, tool: ManagedTool) -> SetupProgress {
        self.setup.install(tool).unwrap();
        self.until_the_end().await.pop().unwrap()
    }

    async fn status(&self, id: SetupTool) -> ToolStatus {
        let status = self.setup.status(false).await;
        status.tools.into_iter().find(|tool| tool.id == id).unwrap()
    }

    fn copies(&self, tool: &str) -> Vec<String> {
        let folder = self.folder.path().join("tools").join(tool);
        let mut names: Vec<_> = std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn program(&self) -> PathBuf {
        let version = self.folder.path().join("tools/yt-dlp").join(VERSION);
        version.join("files/top/yt-dlp")
    }
}

fn bundled() -> PackInfo {
    PackInfo {
        id: "1.0.0-made-up-1".into(),
        ani_cli_version: "1.0.0".into(),
        ani_cli_commit: None,
        ani_cli_sha256: String::new(),
        provider: "made-up".into(),
        bridge_protocol: None,
        bridge_sha256: None,
        mode_scope: ModeScope::All,
        min_app_version: None,
        origin: PackOrigin::Bundled,
        installed_at: String::new(),
    }
}

/// Programs that do what the lines say, and how large they are unpacked.
fn archive(programs: &[(&str, &str)]) -> (Vec<u8>, usize) {
    let mut builder = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
    let mut unpacked = 0;
    for (name, line) in programs {
        let script = format!("#!/bin/sh\n{line}\n");
        let mut header = tar::Header::new_gnu();
        header.set_size(script.len() as u64);
        header.set_mode(0o644);
        let name = format!("top/{name}");
        builder
            .append_data(&mut header, name, script.as_bytes())
            .unwrap();
        unpacked += script.len();
    }
    let bytes = builder.into_inner().unwrap().finish().unwrap();
    (bytes, unpacked)
}

fn reason(error: &CommandError) -> Option<&str> {
    match error.params.get("reason")? {
        ErrorParam::Text(reason) => Some(reason),
        ErrorParam::Number(_) => None,
    }
}

#[tokio::test]
async fn a_tool_of_the_list_is_installed_and_then_found() {
    let mut world = World::new().await;
    world.publish_yt_dlp(VERSION);
    world.updates.refresh_list().await.unwrap();
    let before = world.status(SetupTool::YtDlp).await;
    assert_eq!(before.place, ToolPlace::Missing);
    let download = before.download.unwrap();
    assert_eq!(download.version, VERSION);
    let mut changed = world.setup.changed();
    changed.borrow_and_update();

    world.setup.install(YT_DLP).unwrap();
    let told = world.until_the_end().await;

    let mut phases: Vec<_> = told.iter().map(|progress| progress.phase).collect();
    phases.dedup();
    use SetupPhase::{Done, Downloading, Preparing, Testing, Unpacking};
    assert_eq!(phases, [Preparing, Downloading, Unpacking, Testing, Done]);
    let last = told.last().unwrap();
    assert_eq!((last.received, last.total), (download.size, download.size));
    assert!(changed.has_changed().unwrap());

    let after = world.status(SetupTool::YtDlp).await;
    assert_eq!(after.place, ToolPlace::Found);
    assert_eq!(after.origin, Some(ToolOrigin::Managed));
    assert_eq!(after.path, Some(world.program().display().to_string()));
    assert_eq!(after.managed.unwrap().version, VERSION);
    assert!(!after.update && after.installing.is_none() && after.failed.is_none());
    assert!(world.copies(".partial").is_empty());
}

#[tokio::test]
async fn the_status_asks_nobody_and_says_what_it_does_not_know() {
    let mut world = World::new().await;
    world.publish_yt_dlp(VERSION);

    let status = world.setup.status(true).await;
    assert_eq!(status.list, ToolList::Loading);
    assert_eq!(status.takes_flatpak, cfg!(target_os = "linux"));
    let reasons: HashMap<_, _> = status
        .tools
        .iter()
        .map(|tool| (tool.id, tool.no_download.unwrap()))
        .collect();
    assert_eq!(reasons[&SetupTool::YtDlp], NoDownload::NoList);
    let of_mpv = if cfg!(target_os = "linux") {
        NoDownload::PackageManager
    } else {
        NoDownload::NotOffered
    };
    assert_eq!(reasons[&SetupTool::Mpv], of_mpv);
    assert_eq!(reasons[&SetupTool::Sh], NoDownload::NotOffered);
    assert!(world.asked().is_empty());

    world.updates.refresh_list().await.unwrap();
    assert_eq!(world.setup.status(false).await.list, ToolList::Ready);
    let ffmpeg = world.status(SetupTool::Ffmpeg).await;
    assert_eq!(ffmpeg.no_download, Some(NoDownload::NotListed));
}

/// Also not one that did not work: a page reads the status after every step of an installation.
#[tokio::test]
async fn the_status_starts_nothing_twice_unless_it_is_to_look_again() {
    use std::os::unix::fs::PermissionsExt;
    for wants_flatpak in [false, true] {
        let world = World::with(
            |parts| parts.wants_flatpak = Box::new(move || wants_flatpak),
            false,
        )
        .await;
        let bin = world.folder.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        let starts = world.folder.path().join("starts");
        for (name, does) in [
            ("mpv", "echo mpv v0.34.0"),
            ("flatpak", "exit 1"),
            ("yt-dlp", "echo 2023.01.01"),
            ("curl_chrome136", "exit 1"),
        ] {
            let path = bin.join(name);
            let script = format!("#!/bin/sh\necho {name} >> '{}'\n{does}\n", starts.display());
            std::fs::write(&path, script).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let started = || {
            let text = std::fs::read_to_string(&starts).unwrap();
            let mut names: Vec<_> = text.lines().map(str::to_owned).collect();
            names.sort();
            names
        };

        world.setup.status(false).await;
        let once = if wants_flatpak {
            vec!["curl_chrome136", "flatpak", "yt-dlp"]
        } else {
            vec!["curl_chrome136", "flatpak", "mpv", "yt-dlp"]
        };
        assert_eq!(started(), once);
        world.setup.status(false).await;
        assert_eq!(started(), once);

        world.setup.status(true).await;
        assert_eq!(started().len(), 2 * once.len());
    }
}

#[tokio::test]
async fn a_build_without_keys_says_so_and_asks_nobody() {
    let world = World::with(|_| {}, true).await;
    let error: CommandError = world.setup.install(YT_DLP).unwrap_err().into();
    assert_eq!(error.code, "setup.no_list");
    let status = world.setup.status(false).await;
    assert_eq!(status.list, ToolList::Untrusted);
    let yt_dlp = world.status(SetupTool::YtDlp).await;
    assert_eq!(yt_dlp.no_download, Some(NoDownload::Untrusted));
    assert!(world.asked().is_empty());
}

#[tokio::test]
async fn a_missing_list_is_fetched_first() {
    let mut world = World::new().await;
    let failed = world.install(YT_DLP).await;
    assert_eq!(failed.error.unwrap().code, "setup.list_unavailable");
    let status = world.setup.status(false).await;
    assert!(matches!(status.list, ToolList::Unavailable { .. }));

    world.publish_yt_dlp(VERSION);
    assert_eq!(world.install(YT_DLP).await.phase, SetupPhase::Done);
    assert!(world.status(SetupTool::YtDlp).await.failed.is_none());
}

#[tokio::test]
async fn what_goes_wrong_is_told_and_leaves_nothing_behind() {
    let good = &[("yt-dlp", "echo 2026.12.12")];
    let world = World::new().await;
    let entry = |place: &str, line: &str| world.entry(place, VERSION, &[("yt-dlp", line)]);
    let with = |place: &str, field: &str, value: Value| {
        let mut entry = world.entry(place, VERSION, good);
        entry[field] = value;
        entry
    };
    let other_file = entry("/other", "echo 2026.12.12");
    world.serve(
        "/other",
        vec![0; other_file["size"].as_u64().unwrap() as usize],
    );
    let mut gone = entry("/gone", "echo 2026.12.12");
    gone["urls"] = json!([format!("http://{}/nowhere", world.address)]);
    let cases = [
        ("gone", gone, "setup.download_failed", None),
        ("another file", other_file, "setup.checksum_mismatch", None),
        (
            "larger than listed",
            with("/large", "unpacked_size", json!(5)),
            "setup.extract_failed",
            Some("archive"),
        ),
        (
            "smaller than listed",
            with("/small", "unpacked_size", json!(5000)),
            "setup.extract_failed",
            Some("archive"),
        ),
        (
            "no archive of that kind",
            with("/kind", "archive", json!("zip")),
            "setup.extract_failed",
            Some("archive"),
        ),
        (
            "does not start",
            entry("/broken", "exit 1"),
            "setup.not_working",
            None,
        ),
        (
            "too old",
            entry("/old", "echo 2020.01.01"),
            "setup.not_working",
            None,
        ),
        (
            "for another system",
            with("/system", "os", json!("plan9")),
            "setup.unsupported_platform",
            None,
        ),
        (
            "for nothing this version unpacks",
            with("/seven", "archive", json!("7z")),
            "setup.unsupported_platform",
            None,
        ),
    ];
    let mut world = world;
    for (name, entry, code, because) in cases {
        world.publish(YT_DLP, &entry);
        world.updates.refresh_list().await.unwrap();

        let last = world.install(YT_DLP).await;

        assert_eq!(last.phase, SetupPhase::Failed, "{name}");
        let error = last.error.unwrap();
        assert_eq!((&*error.code, reason(&error)), (code, because), "{name}");
        let status = world.status(SetupTool::YtDlp).await;
        assert_eq!(status.failed, Some(error), "{name}");
        assert_eq!(status.place, ToolPlace::Missing, "{name}");
        assert!(world.copies("yt-dlp").is_empty(), "{name}");
        assert!(world.copies(".partial").is_empty(), "{name}");
    }
}

#[tokio::test]
async fn nothing_is_downloaded_without_room_for_it() {
    let mut world = World::with(|parts| parts.free_space = |_| Ok(1000), false).await;
    world.publish_yt_dlp(VERSION);

    let error = world.install(YT_DLP).await.error.unwrap();

    assert_eq!(error.code, "setup.extract_failed");
    assert_eq!(reason(&error), Some("disk_full"));
    assert_eq!(error.params["free"], ErrorParam::Number(1000.0));
    assert_eq!(world.asked(), [LIST]);
}

#[tokio::test]
async fn an_ffmpeg_without_a_working_ffprobe_is_not_installed() {
    const FFMPEG: ManagedTool = ManagedTool::Ffmpeg;
    let mut world = World::new().await;
    let ffmpeg = ("ffmpeg", "echo ffmpeg version n9.1-7-gb19b76de55");
    let alone = world.entry("/alone", "9.1-1", &[ffmpeg]);
    let broken = world.entry("/broken", "9.1-2", &[ffmpeg, ("ffprobe", "exit 127")]);
    let whole = ("ffprobe", "echo ffprobe version n9.1-7-gb19b76de55");
    let whole = world.entry("/whole", "9.1-3", &[ffmpeg, whole]);
    for (entry, phase) in [
        (alone, SetupPhase::Failed),
        (broken, SetupPhase::Failed),
        (whole, SetupPhase::Done),
    ] {
        world.publish(FFMPEG, &entry);
        world.updates.refresh_list().await.unwrap();
        assert_eq!(world.install(FFMPEG).await.phase, phase);
    }
    let status = world.status(SetupTool::Ffmpeg).await;
    assert_eq!(status.version.as_deref(), Some("9.1.0"));
}

#[tokio::test]
async fn a_copy_that_works_is_not_downloaded_again_and_a_broken_one_is() {
    let mut world = World::new().await;
    world.publish_yt_dlp(VERSION);
    world.install(YT_DLP).await;
    let once = world.asked();

    assert_eq!(world.install(YT_DLP).await.phase, SetupPhase::Done);
    assert_eq!(world.asked(), once);

    std::fs::write(world.program(), "#!/bin/sh\nexit 1\n").unwrap();
    assert_eq!(world.install(YT_DLP).await.phase, SetupPhase::Done);
    assert_eq!(world.asked().len(), once.len() + 1);
    let status = world.status(SetupTool::YtDlp).await;
    assert_eq!(status.place, ToolPlace::Found);
}

#[tokio::test]
async fn a_newer_version_waits_for_a_click_and_the_old_one_stays_until_the_next_start() {
    let mut world = World::new().await;
    world.publish_yt_dlp(VERSION);
    world.install(YT_DLP).await;

    world.publish_yt_dlp("2027.01.20");
    world.updates.refresh_list().await.unwrap();
    let status = world.status(SetupTool::YtDlp).await;
    assert!(status.update);
    assert_eq!(status.managed.unwrap().version, VERSION);

    world.install(YT_DLP).await;
    let status = world.status(SetupTool::YtDlp).await;
    assert_eq!(status.version.as_deref(), Some("2027.1.20"));
    assert!(!status.update);
    assert_eq!(world.copies("yt-dlp"), [VERSION, "2027.01.20"]);
}

/// An installation whose download has begun and never ends.
async fn stuck() -> World {
    let mut world = World::new().await;
    let entry = world.entry("/stuck", VERSION, &[("yt-dlp", "echo 2026.12.12")]);
    world.publish(YT_DLP, &entry);
    world.setup.install(YT_DLP).unwrap();
    while world.told.recv().await.unwrap().phase != SetupPhase::Downloading {}
    world
}

#[tokio::test]
async fn a_second_click_joins_the_installation_that_runs() {
    let mut world = stuck().await;
    world.setup.install(YT_DLP).unwrap();
    let running = world.status(SetupTool::YtDlp).await.installing.unwrap();
    assert_eq!(running.phase, SetupPhase::Downloading);

    world.setup.cancel(YT_DLP);

    let told = world.until_the_end().await;
    let last = told.last().unwrap();
    assert_eq!((last.phase, &last.error), (SetupPhase::Cancelled, &None));
    assert!(told.iter().all(|one| one.phase != SetupPhase::Preparing));
    let status = world.status(SetupTool::YtDlp).await;
    assert!(status.installing.is_none() && status.failed.is_none());
    assert!(world.copies(".partial").is_empty());
}

#[tokio::test]
async fn it_can_begin_again_as_soon_as_the_end_was_told() {
    let mut world = stuck().await;
    world.setup.cancel(YT_DLP);
    world.until_the_end().await;
    world.setup.install(YT_DLP).unwrap();
    let first = world.told.recv().await.unwrap();
    assert_eq!(first.phase, SetupPhase::Preparing);
}

#[tokio::test]
async fn the_end_of_the_app_ends_an_installation() {
    let mut world = stuck().await;
    world.setup.close().await;
    let told = world.until_the_end().await;
    assert_eq!(told.last().unwrap().phase, SetupPhase::Cancelled);
    assert!(world.copies(".partial").is_empty());
    world.setup.install(YT_DLP).unwrap();
    assert!(world.told.try_recv().is_err());
}

#[tokio::test]
async fn removing_waits_for_the_downloads_and_ends_an_installation() {
    let mut world = World::new().await;
    world.publish_yt_dlp(VERSION);
    world.install(YT_DLP).await;

    let refused: CommandError = world.setup.remove(YT_DLP, true).await.unwrap_err().into();
    assert_eq!(refused.code, "setup.in_use");
    assert!(world.program().is_file());
    let curl = ManagedTool::CurlImpersonate;
    world.setup.remove(curl, true).await.unwrap();

    world.setup.remove(YT_DLP, false).await.unwrap();
    assert!(world.copies("yt-dlp").is_empty());
    let status = world.status(SetupTool::YtDlp).await;
    assert_eq!(status.place, ToolPlace::Missing);
    assert!(status.managed.is_none());

    let world = stuck().await;
    world.setup.remove(YT_DLP, false).await.unwrap();
    assert!(world.status(SetupTool::YtDlp).await.installing.is_none());
}
