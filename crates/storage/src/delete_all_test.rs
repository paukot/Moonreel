// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything here is below a temporary folder that stands for the whole computer. The canary
//! is a file of the user outside every folder of Moonreel's, and it has to be there after
//! every test.

use std::fs;
use std::path::PathBuf;

use moonreel_common::paths::AppPaths;
use tempfile::TempDir;

use super::{DeleteAll, MARKER};

const ID: &str = "dev.moonreel.client";

/// The names Moonreel gives in its data folder, so what goes from it also where it is shared.
const PACK: &str = "engine/packs/1.0.0-1";
const TOOL: &str = "tools/yt-dlp/2026.01.01";
const DATA: [&str; 7] = [
    "moonreel.db",
    "moonreel.db-wal",
    "moonreel.db.bak-3",
    "moonreel.db.damaged-7",
    "engine",
    "tools",
    "logs",
];

/// A picture's place in the cache: the hash of its address, below its first two digits.
fn picture() -> String {
    format!("images/ab/ab{}", "0".repeat(62))
}

struct Computer {
    folder: TempDir,
    home: PathBuf,
}

impl Computer {
    fn new() -> Self {
        let folder = TempDir::new().unwrap();
        // The system's folder for temporary files may be a link, and the tests compare paths.
        let base = fs::canonicalize(folder.path()).unwrap();
        let computer = Self {
            folder,
            home: base.join("home"),
        };
        computer.file("canary");
        computer.file("home/own.txt");
        computer.file("home/Videos/Moonreel/Show/Episode 1.mkv");
        computer.data_folder(&format!("home/.local/share/{ID}"));
        computer.file(&data("localstorage/page.db"));
        computer.file(&format!("home/.cache/{ID}/{}", picture()));
        computer.file(&format!("home/.cache/{ID}/moonreel-scratch/left"));
        computer.file(&format!("home/.config/{ID}/.window-state.json"));
        #[cfg(unix)]
        computer.socket("run/moonreel/mpv-12-0.sock");
        computer.file("run/other/socket");
        computer
    }

    fn base(&self) -> PathBuf {
        fs::canonicalize(self.folder.path()).unwrap()
    }

    fn at(&self, path: &str) -> PathBuf {
        self.base().join(path)
    }

    fn file(&self, path: &str) -> PathBuf {
        let file = self.at(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, path).unwrap();
        file
    }

    /// What Moonreel writes in its data folder, at a folder of the given name.
    fn data_folder(&self, root: &str) {
        for file in [
            "moonreel.db",
            "moonreel.db-wal",
            "moonreel.db.bak-3",
            "moonreel.db.damaged-7",
            "logs/moonreel.log.2026-01-01",
        ] {
            self.file(&format!("{root}/{file}"));
        }
        let pack = format!("{root}/{PACK}");
        for file in ["ani-cli", "moonreel-bridge.sh"] {
            self.file(&format!("{pack}/{file}"));
        }
        fs::write(
            self.at(&pack).join("pack.json"),
            r#"{"id":"1.0.0-1","ani_cli_version":"1.0.0","ani_cli_sha256":"00",
                "provider":"made-up","origin":"signed","installed_at":"2026-01-01"}"#,
        )
        .unwrap();
        // One that was being made.
        self.file(&format!("{root}/engine/packs/.new-abc/ani-cli"));
        self.file(&format!("{root}/{TOOL}/files/yt-dlp"));
        fs::write(
            self.at(root).join(TOOL).join("installed.json"),
            r#"{"version":"2026.01.01","sha256":"00","bin":[]}"#,
        )
        .unwrap();
        self.file(&format!(
            "{root}/tools/.partial/moonreel-Abc123/new/files/yt-dlp"
        ));
    }

    #[cfg(unix)]
    fn socket(&self, path: &str) {
        let socket = self.at(path);
        fs::create_dir_all(socket.parent().unwrap()).unwrap();
        // Its file stays when the listener is gone.
        drop(std::os::unix::net::UnixListener::bind(socket).unwrap());
    }

    fn there(&self, path: &str) -> bool {
        fs::symlink_metadata(self.at(path)).is_ok()
    }

    fn data(&self) -> PathBuf {
        self.home.join(".local/share").join(ID)
    }

    fn paths(&self) -> AppPaths {
        let data = self.data();
        let logs = data.join("logs");
        AppPaths::new(
            data,
            self.home.join(".cache").join(ID),
            logs,
            self.home.join("Videos"),
        )
        .with_system_folders(
            Some(self.home.join(".config").join(ID)),
            Some(&self.at("run")),
        )
    }

    fn untouched(&self) {
        for path in [
            "canary",
            "home/own.txt",
            "home/Videos/Moonreel/Show/Episode 1.mkv",
            "run/other/socket",
        ] {
            assert!(self.there(path), "{path} is gone");
        }
    }
}

fn deletion<'a>(computer: &'a Computer, paths: &'a AppPaths) -> DeleteAll<'a> {
    DeleteAll {
        paths,
        identifier: ID,
        home: Some(&computer.home),
    }
}

fn data(path: &str) -> String {
    format!("home/.local/share/{ID}/{path}")
}

/// Asks for the deletion and carries it out. Nothing is left over.
fn delete(computer: &Computer, paths: &AppPaths, protected: &[&str]) {
    let deletion = deletion(computer, paths);
    let protected = protected.iter().map(|path| computer.at(path)).collect();
    deletion.mark(protected).unwrap();
    assert_eq!(deletion.at_exit(), Some(Vec::new()));
}

#[test]
fn everything_of_moonreels_goes_and_nothing_else() {
    let computer = Computer::new();

    delete(&computer, &computer.paths(), &["home/Videos/Moonreel"]);

    for gone in [
        format!("home/.local/share/{ID}"),
        format!("home/.cache/{ID}"),
        format!("home/.config/{ID}"),
        "run/moonreel".to_owned(),
    ] {
        assert!(!computer.there(&gone), "{gone} is still there");
    }
    assert!(computer.there("home/.local/share"));
    computer.untouched();
}

#[test]
fn nothing_happens_without_having_been_asked() {
    let computer = Computer::new();
    let paths = computer.paths();

    assert_eq!(deletion(&computer, &paths).at_exit(), None);
    assert_eq!(deletion(&computer, &paths).at_start(), None);

    assert!(computer.there(&data("moonreel.db")));
    computer.untouched();
}

#[test]
fn a_marker_that_cannot_be_read_deletes_nothing() {
    let computer = Computer::new();
    let paths = computer.paths();
    computer.file(&data(MARKER));

    assert_eq!(deletion(&computer, &paths).at_start(), Some(Vec::new()));

    assert!(computer.there(&data("moonreel.db")));
    assert!(!computer.there(&data(MARKER)));
    computer.untouched();
}

#[test]
fn folders_of_the_user_inside_moonreels_own_stay() {
    let computer = Computer::new();
    computer.file(&data("downloads/Show/Episode 2.mkv"));
    computer.file(&data("engine/kept/Episode 3.mkv"));
    computer.file(&format!("home/.cache/{ID}/temporary/moonreel-1/part"));
    let temporary = format!("home/.cache/{ID}/temporary");

    delete(
        &computer,
        &computer.paths(),
        &[&data("downloads"), &data("engine/kept"), &temporary],
    );

    assert!(computer.there(&data("downloads/Show/Episode 2.mkv")));
    // The whole entry that holds it, as the guard does not look further down.
    assert!(computer.there(&data("engine/kept/Episode 3.mkv")));
    assert!(computer.there(&temporary));
    assert!(!computer.there(&data("moonreel.db")));
    assert!(!computer.there(&data("tools")));
    computer.untouched();
}

#[test]
fn where_a_folder_of_the_user_holds_moonreels_only_known_names_go() {
    let computer = Computer::new();
    computer.file(&data("Show/Episode 2.mkv"));

    delete(&computer, &computer.paths(), &["home/.local/share"]);

    for known in DATA {
        assert!(!computer.there(&data(known)), "{known} is still there");
    }
    assert!(computer.there(&data("Show/Episode 2.mkv")));
    assert!(computer.there(&data("localstorage/page.db")));
    computer.untouched();
}

#[test]
fn inside_a_folder_that_is_shared_only_what_has_moonreels_shape_goes() {
    let computer = Computer::new();
    let picture = picture();
    let cache = format!("home/.cache/{ID}");
    let mine = [
        data("engine/notes.txt"),
        data("engine/packs/holiday/holiday.jpg"),
        data("engine/packs/holiday/ani-cli"),
        data(&format!("{PACK}/holiday.jpg")),
        data("tools/other"),
        data("tools/other-tool/1.0/program"),
        data("tools/.partial/mine/new/file"),
        data("logs/other.log"),
        data("logs/moonreel.logo.png"),
        data("secrets.json"),
        format!("{cache}/scratch/notes.txt"),
        format!("{cache}/images/holiday.jpg"),
        format!("{cache}/images/ab/holiday.jpg"),
        format!("{cache}/images/cd/ab{}", "0".repeat(62)),
    ];
    for file in &mine {
        computer.file(file);
    }
    computer.file(&format!("{cache}/moonreel-scratch/run-1/capture"));

    delete(&computer, &computer.paths(), &["home"]);

    for file in &mine {
        assert!(computer.there(file), "{file} is gone");
    }
    for gone in [
        data("moonreel.db"),
        data("logs/moonreel.log.2026-01-01"),
        data(&format!("{PACK}/pack.json")),
        data("engine/packs/.new-abc"),
        data(TOOL),
        data("tools/yt-dlp"),
        data("tools/.partial/moonreel-Abc123"),
        format!("{cache}/{picture}"),
        format!("{cache}/moonreel-scratch"),
    ] {
        assert!(!computer.there(&gone), "{gone} is still there");
    }
    computer.untouched();
}

#[cfg(unix)]
#[test]
fn in_the_folder_of_the_sockets_only_moonreels_sockets_go() {
    let computer = Computer::new();
    computer.socket("run/moonreel/other.sock");
    let mine = [
        computer.file("run/moonreel/notes.txt"),
        // Named as one, and none.
        computer.file("run/moonreel/mpv-99-0.sock"),
        computer.file("run/moonreel/kept/file"),
    ];

    delete(&computer, &computer.paths(), &[]);

    for file in mine {
        assert!(file.exists(), "{}", file.display());
    }
    assert!(computer.there("run/moonreel/other.sock"));
    assert!(!computer.there("run/moonreel/mpv-12-0.sock"));
    computer.untouched();
}

#[test]
fn a_folder_that_is_not_moonreels_own_is_left() {
    let computer = Computer::new();
    let elsewhere = computer.at("elsewhere");
    let roots = [
        computer.home.clone(),
        computer.base(),
        PathBuf::from("/"),
        computer.home.join("Videos"),
        PathBuf::from("relative/dev.moonreel.client"),
    ];
    for root in roots {
        let paths = AppPaths::new(
            root.clone(),
            elsewhere.clone(),
            elsewhere.clone(),
            elsewhere.clone(),
        );
        let deletion = deletion(&computer, &paths);
        assert!(deletion.mark(Vec::new()).is_err(), "{}", root.display());
        // Also with a marker that someone else has put there.
        if root.starts_with(computer.base()) {
            fs::write(root.join(MARKER), r#"{"protected":[]}"#).unwrap();
            deletion.at_start();
        }
        computer.untouched();
    }
}

#[cfg(unix)]
mod links {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

    #[test]
    fn a_link_is_removed_and_never_followed() {
        let computer = Computer::new();
        computer.file("outside/file");
        symlink(computer.at("outside"), computer.at(&data("to-folder"))).unwrap();
        symlink(computer.at("canary"), computer.at(&data("engine/to-file"))).unwrap();

        delete(&computer, &computer.paths(), &[]);

        assert!(!computer.there(&format!("home/.local/share/{ID}")));
        assert!(computer.there("outside/file"));
        assert!(computer.there("canary"));
    }

    #[test]
    fn only_what_is_named_as_moonreels_goes_from_a_folder_that_is_a_link() {
        let computer = Computer::new();
        let picture = picture();
        let cache = computer.home.join(".cache").join(ID);
        for folder in [computer.data(), cache.clone()] {
            fs::remove_dir_all(folder).unwrap();
        }
        // One folder of a drive for both, with what else is on it.
        symlink(computer.at("drive"), computer.data()).unwrap();
        symlink(computer.at("drive"), &cache).unwrap();
        computer.data_folder("drive");
        computer.file(&format!("drive/{picture}"));
        computer.file("drive/moonreel-scratch/run-1/capture");
        let mine = [
            "drive/scratch/notes.txt",
            "drive/secrets.json",
            "drive/logs/moonreel.logo.png",
            "drive/holiday.jpg",
            "drive/other-app/settings",
            "drive/images/holiday.jpg",
            "drive/tools/other",
            "drive/logs/other.log",
        ];
        for file in mine {
            computer.file(file);
        }

        delete(&computer, &computer.paths(), &[]);

        for file in mine {
            assert!(computer.there(file), "{file} is gone");
        }
        for gone in DATA {
            if !["tools", "logs"].contains(&gone) {
                assert!(!computer.there(&format!("drive/{gone}")), "{gone}");
            }
        }
        for gone in [
            "drive/tools/yt-dlp",
            "drive/tools/.partial",
            "drive/logs/moonreel.log.2026-01-01",
            "drive/moonreel-scratch",
        ] {
            assert!(!computer.there(gone), "{gone} is still there");
        }
        assert!(!computer.there(&format!("drive/{picture}")));
        assert!(computer.there(&format!("home/.local/share/{ID}")));
        computer.untouched();
    }

    #[test]
    fn a_data_folder_that_cannot_be_written_is_refused_before_anything_is_done() {
        let computer = Computer::new();
        let folder = computer.data();
        let set = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
        set(0o500);
        // Whoever may write anywhere cannot be kept from it.
        if fs::write(folder.join("probe"), "").is_ok() {
            set(0o700);
            return;
        }
        let paths = computer.paths();
        let deletion = deletion(&computer, &paths);

        let asked = deletion.may_mark();
        set(0o700);

        assert!(asked.is_err());
        let count = || fs::read_dir(&folder).unwrap().count();
        let before = count();
        deletion.may_mark().unwrap();
        assert_eq!(count(), before);
    }

    #[test]
    fn a_file_inside_moonreels_folders_is_known_for_it() {
        let computer = Computer::new();
        let paths = computer.paths();
        let deletion = deletion(&computer, &paths);
        symlink(computer.data(), computer.at("home/shortcut")).unwrap();

        for inside in [
            data("export.zip"),
            data("logs/export.zip"),
            data("new folder/export.zip"),
            format!("home/.cache/{ID}/export.zip"),
            format!("home/.config/{ID}/export.zip"),
            "home/shortcut/export.zip".to_owned(),
        ] {
            assert!(deletion.holds(&computer.at(&inside)), "{inside}");
        }
        for outside in ["home/export.zip", "home/Videos/export.zip", "export.zip"] {
            assert!(!deletion.holds(&computer.at(outside)), "{outside}");
        }
    }

    #[test]
    fn a_link_that_leads_to_no_file_yet_is_followed_as_a_write_follows_it() {
        let computer = Computer::new();
        let paths = computer.paths();
        let deletion = deletion(&computer, &paths);
        // As an earlier deletion leaves it, and relative to the link's own folder.
        symlink(
            computer.at(&data("gone.json")),
            computer.at("home/whole.json"),
        )
        .unwrap();
        let relative = format!(".local/share/{ID}/gone.json");
        symlink(relative, computer.at("home/short.json")).unwrap();
        symlink("whole.json", computer.at("home/twice.json")).unwrap();
        symlink("elsewhere.json", computer.at("home/away.json")).unwrap();

        for link in ["home/whole.json", "home/short.json", "home/twice.json"] {
            assert!(deletion.holds(&computer.at(link)), "{link}");
        }
        assert!(!deletion.holds(&computer.at("home/away.json")));
    }

    #[test]
    fn a_folder_that_is_a_link_to_the_home_folder_is_left() {
        let computer = Computer::new();
        fs::remove_dir_all(computer.data()).unwrap();
        symlink(&computer.home, computer.data()).unwrap();
        let paths = computer.paths();

        assert!(deletion(&computer, &paths).mark(Vec::new()).is_err());

        computer.untouched();
    }

    #[test]
    fn a_download_folder_that_is_reached_through_a_link_stays() {
        let computer = Computer::new();
        computer.file(&data("media/Episode 2.mkv"));
        symlink(computer.at(&data("media")), computer.at("home/my-videos")).unwrap();

        delete(&computer, &computer.paths(), &["home/my-videos"]);

        assert!(computer.there(&data("media/Episode 2.mkv")));
        computer.untouched();
    }

    #[test]
    fn what_could_not_go_is_tried_once_more_at_the_next_start() {
        let computer = Computer::new();
        let locked = computer.at(&data(PACK));
        let set = |mode| fs::set_permissions(&locked, fs::Permissions::from_mode(mode)).unwrap();
        set(0o500);
        // Whoever may write anywhere cannot be kept from deleting.
        if fs::write(locked.join("probe"), "").is_ok() {
            set(0o700);
            return;
        }
        let paths = computer.paths();
        let deletion = deletion(&computer, &paths);
        deletion.mark(Vec::new()).unwrap();

        let left = deletion.at_exit().unwrap();

        assert_eq!(left.len(), 1, "{left:?}");
        assert!(computer.there(&data(MARKER)));
        assert!(!computer.there(&data("moonreel.db")));

        // The last try ends the matter, whatever it could not remove.
        let left = deletion.at_start().unwrap();
        set(0o700);
        assert_eq!(left.len(), 1, "{left:?}");
        assert!(!computer.there(&data(MARKER)));
        assert_eq!(deletion.at_start(), None);
        computer.untouched();
    }

    #[test]
    fn a_link_is_not_a_marker() {
        let computer = Computer::new();
        let marker = computer.file("outside/marker");
        fs::write(&marker, r#"{"protected":[]}"#).unwrap();
        symlink(&marker, computer.at(&data(MARKER))).unwrap();
        let paths = computer.paths();

        assert_eq!(deletion(&computer, &paths).at_start(), None);

        assert!(computer.there(&data("moonreel.db")));
    }
}

#[test]
fn a_run_for_testing_deletes_its_own_folder_and_no_other() {
    let computer = Computer::new();
    let root = computer.at("run-data");
    computer.file("run-data/moonreel.db");
    computer.file("run-data/cache/images/ab");
    let under = |name: &str| root.join(name);
    let paths =
        AppPaths::new(root.clone(), under("cache"), under("logs"), under("videos")).for_testing();

    delete(&computer, &paths, &[]);

    assert!(!computer.there("run-data"));
    for kept in [
        data("moonreel.db"),
        format!("home/.cache/{ID}/{}", picture()),
        format!("home/.config/{ID}/.window-state.json"),
    ] {
        assert!(computer.there(&kept), "{kept} is gone");
    }
    // Only Unix has a folder of sockets.
    if cfg!(unix) {
        assert!(computer.there("run/moonreel"), "the sockets are gone");
    }
    computer.untouched();
}
