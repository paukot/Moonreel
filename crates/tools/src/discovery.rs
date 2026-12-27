// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the programs are (docs/11-platforms-and-packaging.md, Discovery). For each tool the
//! first copy that passes its version check wins: the user's own path, then `PATH`, then
//! Moonreel's own copy.

use std::collections::{HashMap, HashSet};
use std::env::{join_paths, split_paths};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

use crate::managed::{ManagedTool, Store};
use crate::process::{Arg, Process, Processes};
use crate::version::Version;

const VERSION_TIMEOUT: Duration = Duration::from_secs(5);
const VERSION_OUTPUT_LIMIT: usize = 64 * 1024;
/// The ID of mpv as a Flatpak.
pub const FLATPAK_MPV: &str = "io.mpv.Mpv";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    Sh,
    Sed,
    Grep,
    Curl,
    CurlImpersonate,
    Mpv,
    /// mpv from a Flatpak. What is found is the `flatpak` program that runs it.
    FlatpakMpv,
    /// The mpv that the AppImage carries, under the path of [`Discovery::with_bundled_mpv`].
    BundledMpv,
    Vlc,
    Syncplay,
    YtDlp,
    Ffmpeg,
    /// Always the one beside the ffmpeg in use. Only a new copy of ffmpeg is asked for it.
    Ffprobe,
}

impl Tool {
    /// The names it can have on `PATH`, best first.
    pub fn names(self) -> &'static [&'static str] {
        match self {
            Self::Sh => &["sh"],
            Self::Sed => &["sed"],
            Self::Grep => &["grep"],
            Self::Curl => &["curl"],
            // The order of ani-cli 5.2.4.
            Self::CurlImpersonate => &[
                "curl_firefox135",
                "curl_chrome136",
                "curl_chrome116",
                "curl_ff117",
            ],
            Self::Mpv => &["mpv"],
            Self::FlatpakMpv => &["flatpak"],
            // It is not looked for on `PATH`.
            Self::BundledMpv => &[],
            Self::Vlc => &["vlc"],
            Self::Syncplay => &["syncplay"],
            Self::YtDlp => &["yt-dlp"],
            Self::Ffmpeg => &["ffmpeg"],
            Self::Ffprobe => &["ffprobe"],
        }
    }

    /// The oldest version that will do.
    pub fn minimum(self) -> Option<Version> {
        self.check()?.minimum
    }

    /// What a version check calls it with.
    fn version_args(self) -> &'static [&'static str] {
        match self {
            // Asks the mpv in the sandbox, which fails when it is not installed.
            Self::FlatpakMpv => &["run", FLATPAK_MPV, "--version"],
            Self::Ffmpeg | Self::Ffprobe => &["-version"],
            _ => &["--version"],
        }
    }

    /// None for a tool that is not asked: dash has no `--version`, BusyBox answers with an
    /// apology, and Syncplay is a graphical program whose answer is not known.
    fn check(self) -> Option<Check> {
        match self {
            Self::Sh | Self::Sed | Self::Grep | Self::Syncplay => None,
            Self::Curl | Self::CurlImpersonate => Some(Check {
                minimum: None,
                answer: Answer::Any,
            }),
            Self::Vlc => Some(Check {
                minimum: None,
                answer: Answer::Named("vlc"),
            }),
            Self::Mpv | Self::FlatpakMpv | Self::BundledMpv => Some(Check {
                minimum: Some(Version(0, 35, 0)),
                answer: Answer::Named("mpv"),
            }),
            Self::YtDlp => Some(Check {
                minimum: Some(Version(2024, 1, 1)),
                answer: Answer::Version,
            }),
            Self::Ffmpeg => Some(Check {
                minimum: Some(Version(5, 0, 0)),
                answer: Answer::Named("ffmpeg"),
            }),
            Self::Ffprobe => Some(Check {
                minimum: Some(Version(5, 0, 0)),
                answer: Answer::Named("ffprobe"),
            }),
        }
    }
}

struct Check {
    minimum: Option<Version>,
    answer: Answer,
}

/// What a program says that is the wanted one. A file is chosen by hand, and many other
/// programs answer with a number too.
enum Answer {
    Any,
    /// The first line starts with it, in any case.
    Named(&'static str),
    /// The first line is a version and nothing else.
    Version,
}

impl Answer {
    fn is_given(&self, output: &str) -> bool {
        match self {
            Self::Any => true,
            Self::Named(name) => {
                let start = output.as_bytes().get(..name.len());
                start.is_some_and(|start| start.eq_ignore_ascii_case(name.as_bytes()))
            }
            Self::Version => {
                let line = output.lines().next().unwrap_or_default().trim();
                line.starts_with(|first: char| first.is_ascii_digit())
                    && !line.contains(char::is_whitespace)
                    && Version::find(line).is_some()
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The path from the settings.
    User,
    System,
    /// Installed by Moonreel.
    Managed,
    /// Carried inside the app.
    Bundled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub path: PathBuf,
    pub origin: Origin,
    /// None for a tool that is not asked, and for a build whose answer holds no number.
    pub version: Option<Version>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolState {
    Found(Found),
    /// Only copies below the minimum. This is the first of them.
    TooOld {
        found: Found,
        minimum: Version,
    },
    Missing,
}

impl ToolState {
    pub fn path(&self) -> Option<&PathBuf> {
        match self {
            Self::Found(found) => Some(&found.path),
            Self::TooOld { .. } | Self::Missing => None,
        }
    }
}

/// Finds tools and remembers the answers until [`Discovery::refresh`].
pub struct Discovery {
    processes: Processes,
    search_path: OsString,
    /// What a version check runs with.
    env: Vec<(OsString, OsString)>,
    /// Not the user's: a version check has no business in their folders. Made when missing.
    folder: PathBuf,
    managed: Option<Store>,
    bundled_mpv: Option<PathBuf>,
    state: Mutex<State>,
}

struct State {
    user_paths: HashMap<Tool, PathBuf>,
    /// Tools of which only a copy of the system may be used.
    system_only: HashSet<Tool>,
    known: HashMap<Tool, ToolState>,
}

impl Discovery {
    pub fn new(
        processes: Processes,
        search_path: OsString,
        env: Vec<(OsString, OsString)>,
        folder: PathBuf,
        user_paths: HashMap<Tool, PathBuf>,
    ) -> Self {
        Self {
            processes,
            search_path,
            env,
            folder,
            managed: None,
            bundled_mpv: None,
            state: Mutex::new(State {
                user_paths,
                system_only: HashSet::new(),
                known: HashMap::new(),
            }),
        }
    }

    /// Also looks among the copies in `store`.
    pub fn with_managed(mut self, store: Store) -> Self {
        self.managed = Some(store);
        self
    }

    /// Takes the mpv at `path` when [`Discovery::mpv`] finds no other.
    pub fn with_bundled_mpv(mut self, path: PathBuf) -> Self {
        self.bundled_mpv = Some(path);
        self
    }

    pub async fn find(&self, tool: Tool) -> ToolState {
        // Held during the check, so that two callers do not run it twice.
        let mut state = self.state.lock().await;
        // A program that was found and has since gone is looked for again.
        let still_holds = |known: &&ToolState| match tool {
            Tool::CurlImpersonate => self.is_still_first(known),
            _ => known.path().is_none_or(|path| path.is_file()),
        };
        if let Some(known) = state.known.get(&tool).filter(still_holds) {
            return known.clone();
        }
        let folder = tokio::fs::create_dir_all(&self.folder).await;
        let is_system_only = state.system_only.contains(&tool);
        let user_path = state.user_paths.get(&tool).filter(|_| !is_system_only);
        let found = self.look_for(tool, user_path, !is_system_only).await;
        tracing::info!(?tool, state = ?found, "looked for a tool");
        match folder {
            Ok(()) => {
                state.known.insert(tool, found.clone());
            }
            // Then no version check could run, which says nothing about the tool.
            Err(error) => tracing::warn!(%error, "the folder for version checks is missing"),
        }
        found
    }

    /// As [`Self::find`], but looks once more where the tool was not: it may have been installed
    /// since.
    pub async fn look(&self, tool: Tool) -> ToolState {
        let state = self.find(tool).await;
        if state.path().is_some() {
            return state;
        }
        self.forget(tool).await;
        self.find(tool).await
    }

    /// The mpv a file is given to, and whether it is the Flatpak one: that one when the
    /// settings ask for it, or when there is no other. The one inside the app comes after both.
    /// `once_more`: as [`Self::look`], where it would otherwise be as [`Self::find`].
    pub async fn mpv(&self, wants_flatpak: bool, once_more: bool) -> (ToolState, bool) {
        let state_of = async |tool| {
            if once_more {
                self.look(tool).await
            } else {
                self.find(tool).await
            }
        };
        if wants_flatpak {
            return (state_of(Tool::FlatpakMpv).await, true);
        }
        let own = state_of(Tool::Mpv).await;
        if own.path().is_some() {
            return (own, false);
        }
        let flatpak = state_of(Tool::FlatpakMpv).await;
        if flatpak.path().is_some() {
            return (flatpak, true);
        }
        let bundled = state_of(Tool::BundledMpv).await;
        if bundled.path().is_some() {
            (bundled, false)
        } else {
            (own, false)
        }
    }

    /// Takes the paths from the settings. A new one makes every answer an old one.
    pub async fn set_user_paths(&self, user_paths: HashMap<Tool, PathBuf>) {
        if self.state.lock().await.user_paths != user_paths {
            self.refresh(user_paths).await;
        }
    }

    /// Passes over the path of the settings and Moonreel's own copy of a tool.
    pub async fn set_system_only(&self, tool: Tool, is_on: bool) {
        let mut state = self.state.lock().await;
        let has_changed = if is_on {
            state.system_only.insert(tool)
        } else {
            state.system_only.remove(&tool)
        };
        if has_changed {
            state.known.remove(&tool);
        }
    }

    /// The path from the settings, whether or not it works.
    pub async fn user_path(&self, tool: Tool) -> Option<PathBuf> {
        self.state.lock().await.user_paths.get(&tool).cloned()
    }

    /// Whether the file at `path` can be `tool`.
    pub async fn accepts(&self, tool: Tool, path: &Path) -> bool {
        matches!(self.judge(tool, path).await, ToolState::Found(_))
    }

    /// What the file at `path` is as `tool`: checked as discovery checks a path of the settings,
    /// and nothing else is looked at.
    pub async fn judge(&self, tool: Tool, path: &Path) -> ToolState {
        // A tool without a version check is not run here, so it has to be runnable at least.
        if tool.check().is_none() && which::which(path).is_err() {
            return ToolState::Missing;
        }
        if let Err(error) = tokio::fs::create_dir_all(&self.folder).await {
            tracing::warn!(%error, "the folder for version checks is missing");
        }
        let state = self.check(tool, path.to_owned(), Origin::User).await;
        state.unwrap_or(ToolState::Missing)
    }

    /// Whether `program` can be run as it is written: a file that can be executed, or the name
    /// of one on the search path.
    pub fn is_program(&self, program: &str) -> bool {
        let path = Path::new(program);
        // A relative path would be read from another folder by whatever starts it.
        let is_whole = path.is_absolute() || path.components().count() == 1;
        is_whole && which::which_in(path, Some(&self.search_path), &self.folder).is_ok()
    }

    /// Forgets one answer, for a tool that may have been installed or replaced since.
    pub async fn forget(&self, tool: Tool) {
        self.state.lock().await.known.remove(&tool);
    }

    /// Forgets every answer and keeps the paths of the settings.
    pub async fn look_again(&self) {
        self.state.lock().await.known.clear();
    }

    /// Forgets every answer. For the Tools page, a changed path and a tool that did not start.
    pub async fn refresh(&self, user_paths: HashMap<Tool, PathBuf>) {
        let mut state = self.state.lock().await;
        state.user_paths = user_paths;
        state.known.clear();
    }

    async fn look_for(
        &self,
        tool: Tool,
        user_path: Option<&PathBuf>,
        with_managed: bool,
    ) -> ToolState {
        let mut too_old = None;
        let user = user_path.map(|path| (path.clone(), Origin::User));
        let managed = if with_managed {
            self.managed_copy(tool).await
        } else {
            None
        };
        let is_curl_impersonate = tool == Tool::CurlImpersonate;
        let first = self.first_on_path(None).filter(|_| is_curl_impersonate);
        let system: Vec<_> = if is_curl_impersonate {
            first.iter().cloned().collect()
        } else {
            self.on_path(tool).collect()
        };
        let system = system.into_iter().map(|path| (path, Origin::System));
        let bundled = self.bundled_mpv.clone();
        let bundled = bundled.filter(|_| tool == Tool::BundledMpv);
        let bundled = bundled.map(|path| (path, Origin::Bundled));
        let copies = user.into_iter().chain(system).chain(managed).chain(bundled);
        for (path, origin) in copies {
            let is_brought = is_curl_impersonate && origin != Origin::System;
            if is_brought && !self.would_be_first(&path) {
                tracing::warn!(?origin, "ani-cli would not use this curl-impersonate");
                continue;
            }
            match self.check(tool, path, origin).await {
                Some(found @ ToolState::Found(_)) => return found,
                Some(old) => {
                    too_old.get_or_insert(old);
                }
                None => {}
            }
        }
        // The script does not ask whether it works.
        if let Some(path) = first {
            return ToolState::Found(Found {
                path,
                origin: Origin::System,
                version: None,
            });
        }
        too_old.unwrap_or(ToolState::Missing)
    }

    /// The curl-impersonate that ani-cli takes when the folder `brought` comes first on `PATH`:
    /// it looks for one name in every folder before it looks for the next name.
    pub fn first_on_path(&self, brought: Option<&Path>) -> Option<PathBuf> {
        let users = split_paths(&self.search_path).filter(|folder| !folder.as_os_str().is_empty());
        let folders = brought.map(Path::to_owned).into_iter().chain(users);
        // Not every folder can be in a `PATH`.
        let path = join_paths(folders).ok()?;
        let mut names = Tool::CurlImpersonate.names().iter();
        names.find_map(|name| which::which_in(name, Some(&path), &self.folder).ok())
    }

    /// Whether ani-cli takes the curl-impersonate at `path` once its folder is brought along.
    fn would_be_first(&self, path: &Path) -> bool {
        let first = self.first_on_path(path.parent());
        first.is_some_and(|first| is_same_program(&first, path))
    }

    fn is_still_first(&self, known: &ToolState) -> bool {
        match known {
            ToolState::Found(found) if found.origin == Origin::System => {
                self.first_on_path(None).as_ref() == Some(&found.path)
            }
            ToolState::Found(found) => self.would_be_first(&found.path),
            ToolState::TooOld { .. } | ToolState::Missing => self.first_on_path(None).is_none(),
        }
    }

    /// What the file at `path` is. None when it does not work.
    async fn check(&self, tool: Tool, path: PathBuf, origin: Origin) -> Option<ToolState> {
        let Some(check) = tool.check() else {
            let is_there = origin == Origin::System || path.is_file();
            let found = Found {
                path,
                origin,
                version: None,
            };
            return is_there.then_some(ToolState::Found(found));
        };
        let version = self.version_of(tool, &path).await?;
        let found = Found {
            path,
            origin,
            version,
        };
        Some(match (check.minimum, version) {
            (Some(minimum), Some(version)) if version < minimum => {
                ToolState::TooOld { found, minimum }
            }
            // A development build may name a commit instead of a number.
            _ => ToolState::Found(found),
        })
    }

    async fn managed_copy(&self, tool: Tool) -> Option<(PathBuf, Origin)> {
        let (store, owner) = (self.managed.clone()?, ManagedTool::with(tool)?);
        let read = move || store.installed(owner)?.program(tool);
        let path = tokio::task::spawn_blocking(read).await.ok()??;
        Some((path, Origin::Managed))
    }

    fn on_path(&self, tool: Tool) -> impl Iterator<Item = PathBuf> {
        tool.names()
            .iter()
            .filter_map(|name| {
                which::which_in_all(name, Some(&self.search_path), &self.folder).ok()
            })
            .flatten()
    }

    /// The outer None means that the program does not work.
    async fn version_of(&self, tool: Tool, path: &Path) -> Option<Option<Version>> {
        let process = Process {
            program: path.to_owned(),
            args: tool.version_args().iter().map(Arg::plain).collect(),
            env: self.env.clone(),
            folder: self.folder.clone(),
            timeout: VERSION_TIMEOUT,
            output_limit: VERSION_OUTPUT_LIMIT,
        };
        match self.processes.run(process, &CancellationToken::new()).await {
            Ok(output) if output.code == Some(0) => {
                let answer = String::from_utf8_lossy(&output.stdout);
                if !tool
                    .check()
                    .is_some_and(|check| check.answer.is_given(&answer))
                {
                    tracing::warn!(path = %path.display(), "the program is another one");
                    return None;
                }
                Some(Version::find(&answer))
            }
            Ok(output) => {
                tracing::warn!(path = %path.display(), code = ?output.code, "a version check failed");
                None
            }
            Err(error) => {
                tracing::warn!(path = %path.display(), %error, "a version check failed");
                None
            }
        }
    }
}

/// The search writes the extension of a program in its own way on Windows.
pub(crate) fn is_same_program(one: &Path, other: &Path) -> bool {
    one.parent() == other.parent() && one.file_stem() == other.file_stem()
}
