// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use moonreel_common::error::{CommandError, ErrorParam};
use moonreel_common::install_kind::InstallKind;
use moonreel_tools::discovery::{Discovery, Tool};
use moonreel_tools::process::Processes;
use moonreel_tools::setup::{Setup, SetupParts, SetupTool, ToolOrigin, ToolPlace, ToolStatus};
use tempfile::TempDir;

struct World {
    folder: TempDir,
    setup: Arc<Setup>,
}

impl World {
    /// With `bin` as the only folder of programs.
    fn new(wants_flatpak: bool, user: &[(Tool, &str)]) -> Self {
        let folder = TempDir::new().unwrap();
        let bin = folder.path().join("bin");
        fs::create_dir(&bin).unwrap();
        let user: HashMap<Tool, PathBuf> = user
            .iter()
            .map(|(tool, name)| (*tool, folder.path().join(name)))
            .collect();
        let discovery = Discovery::new(
            Processes::default(),
            bin.into_os_string(),
            Vec::new(),
            folder.path().join("checks"),
            user,
        );
        let setup = Setup::open(SetupParts {
            discovery: Arc::new(discovery),
            kind: InstallKind::Appimage,
            wants_flatpak: Box::new(move || wants_flatpak),
        });
        Self { folder, setup }
    }

    /// Writes a program that does `does`, and adds its name to `starts` per run.
    fn program(&self, path: &str, does: &str) -> PathBuf {
        let path = self.folder.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let name = path.file_name().unwrap().to_str().unwrap();
        let starts = self.folder.path().join("starts");
        let script = format!("#!/bin/sh\necho {name} >> '{}'\n{does}\n", starts.display());
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    fn started(&self) -> Vec<String> {
        let text = fs::read_to_string(self.folder.path().join("starts")).unwrap_or_default();
        let mut names: Vec<_> = text.lines().map(str::to_owned).collect();
        names.sort();
        names
    }

    async fn status(&self, tool: SetupTool) -> ToolStatus {
        let status = self.setup.status(false).await;
        status.tools.into_iter().find(|one| one.id == tool).unwrap()
    }
}

fn text<'a>(error: &'a CommandError, name: &str) -> Option<&'a str> {
    match error.params.get(name)? {
        ErrorParam::Text(text) => Some(text),
        ErrorParam::Number(_) => None,
    }
}

fn shown(path: &Path) -> Option<String> {
    Some(path.display().to_string())
}

#[tokio::test]
async fn the_status_lists_every_tool_with_where_it_is() {
    let world = World::new(false, &[(Tool::Vlc, "own/vlc")]);
    let mpv = world.program("bin/mpv", "echo mpv v0.34.0");
    let vlc = world.program("own/vlc", "echo VLC media player 3.0.21");
    let ffmpeg = world.program("bin/ffmpeg", "echo ffmpeg version 7.1");

    let status = world.setup.status(false).await;

    assert_eq!(status.install_kind, InstallKind::Appimage);
    let ids: Vec<_> = status.tools.iter().map(|tool| tool.id).collect();
    assert_eq!(ids, SetupTool::ALL);
    let of = |id: SetupTool| status.tools.iter().find(|tool| tool.id == id).unwrap();
    let old = of(SetupTool::Mpv);
    assert_eq!(old.place, ToolPlace::TooOld);
    assert_eq!(old.version.as_deref(), Some("0.34.0"));
    assert_eq!(old.minimum.as_deref(), Some("0.35.0"));
    assert_eq!(
        (&old.path, old.origin),
        (&shown(&mpv), Some(ToolOrigin::System))
    );
    let chosen = of(SetupTool::Vlc);
    assert_eq!(chosen.place, ToolPlace::Found);
    assert_eq!(
        (&chosen.path, chosen.origin),
        (&shown(&vlc), Some(ToolOrigin::User))
    );
    assert_eq!(chosen.user_path, shown(&vlc));
    let missing = of(SetupTool::Syncplay);
    assert_eq!(missing.place, ToolPlace::Missing);
    assert_eq!(
        (&missing.path, missing.origin, &missing.version),
        (&None, None, &None)
    );
    let found = of(SetupTool::Ffmpeg);
    assert_eq!(found.place, ToolPlace::Found);
    assert_eq!(
        (&found.path, found.user_path.as_ref()),
        (&shown(&ffmpeg), None)
    );
}

/// Also not one that did not work: a page reads the status more than once.
#[tokio::test]
async fn the_status_starts_nothing_twice_unless_it_is_to_look_again() {
    for wants_flatpak in [false, true] {
        let world = World::new(wants_flatpak, &[]);
        world.program("bin/mpv", "echo mpv v0.34.0");
        world.program("bin/flatpak", "exit 1");
        world.program("bin/ffmpeg", "exit 1");
        let changed = world.setup.changed();

        world.setup.status(false).await;
        let once = if wants_flatpak {
            vec!["ffmpeg", "flatpak"]
        } else {
            vec!["ffmpeg", "flatpak", "mpv"]
        };
        assert_eq!(world.started(), once);
        world.setup.status(false).await;
        assert_eq!(world.started(), once);
        assert!(!changed.has_changed().unwrap());

        world.setup.status(true).await;
        assert_eq!(world.started().len(), 2 * once.len());
        assert!(changed.has_changed().unwrap());
    }
}

#[tokio::test]
async fn mpv_from_a_flatpak_is_said_to_be_one() {
    let world = World::new(true, &[]);
    let flatpak = world.program("bin/flatpak", "echo mpv v0.40.0");

    let mpv = world.status(SetupTool::Mpv).await;

    assert_eq!(mpv.place, ToolPlace::Found);
    assert_eq!(
        (mpv.path, mpv.origin),
        (shown(&flatpak), Some(ToolOrigin::Flatpak))
    );
}

#[tokio::test]
async fn a_chosen_file_has_to_work_as_that_tool() {
    let world = World::new(false, &[]);
    let good = world.program("own/mpv", "echo mpv v0.40.0");
    let old = world.program("own/old-mpv", "echo mpv 0.34.1");
    let other = world.program("own/other", "echo 1.2.3");
    let ffmpeg = world.program("own/ffmpeg", "echo ffmpeg version 7.1");
    let setup = &world.setup;

    assert!(setup.check_chosen(SetupTool::Mpv, &good).await.is_ok());

    let too_old = setup.check_chosen(SetupTool::Mpv, &old).await.unwrap_err();
    let too_old = CommandError::from(too_old);
    assert_eq!(too_old.code, "setup.version_too_old");
    assert_eq!(text(&too_old, "tool"), Some("mpv"));
    assert_eq!(text(&too_old, "found"), Some("0.34.1"));
    assert_eq!(text(&too_old, "needed"), Some("0.35.0"));

    for (tool, path) in [
        (SetupTool::Mpv, other.as_path()),
        (SetupTool::Vlc, good.as_path()),
        (SetupTool::Syncplay, Path::new("/nowhere/syncplay")),
        // Always the one of the search path.
        (SetupTool::Ffmpeg, ffmpeg.as_path()),
    ] {
        let refused = setup.check_chosen(tool, path).await.unwrap_err();
        let refused = CommandError::from(refused);
        assert_eq!(refused.code, "setup.path_invalid", "{tool:?}");
        assert_eq!(text(&refused, "tool"), Some(tool.name()));
    }
}
