// SPDX-License-Identifier: GPL-3.0-or-later

//! The engine manifest (docs/12-updates.md, The manifest). The whole has to be readable; an
//! entry that is not is left out with a log line, so that one mistake or one new idea does not
//! take the rest away.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use jiff::Timestamp;
use moonreel_common::pack::{ListedPack, ModeScope, PackList};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;
use url::Url;

use crate::download::Wanted;
use crate::error::UpdatesError;
use crate::names::{is_folder_name, is_inner_path};
use crate::version::AppVersion;

const SCHEMA: u64 = 1;
/// The largest whole number that JavaScript, which writes the list, can count to.
const LARGEST_SEQUENCE: u64 = (1 << 53) - 1;
const LARGEST_SCRIPT: u64 = 1024 * 1024;
const LARGEST_TOOL: u64 = 1024 * 1024 * 1024;
const LONGEST_MESSAGE: usize = 300;
const UPSTREAM: &str = "https://raw.githubusercontent.com/pystardust/ani-cli/";
/// The IDs of the packs a user fetches past this list.
const UNTESTED: &str = "untested-";

#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    pub sequence: u64,
    /// Unix seconds, like every time here.
    pub generated_at: i64,
    pub packs: Vec<PackEntry>,
    /// Each withdrawn ID, and its script's SHA-256 where the entry could be read that far.
    revoked: Vec<(String, Option<String>)>,
    tools: Vec<ToolEntry>,
    /// Where the escape hatch fetches from.
    pub untested_url: Option<Url>,
    messages: Vec<Message>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryState {
    Current,
    /// Can still be installed, to be pinned.
    Superseded,
    /// Must not run.
    Revoked,
}

/// The app versions something is for, both ends included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppRange {
    pub min: Option<AppVersion>,
    pub max: Option<AppVersion>,
}

impl AppRange {
    pub fn fits(&self, app: AppVersion) -> bool {
        self.min.is_none_or(|min| min <= app) && self.max.is_none_or(|max| app <= max)
    }

    fn read(min: Option<&str>, max: Option<&str>) -> Result<Self, String> {
        let read = |text: Option<&str>| match text {
            None => Ok(None),
            Some(text) => match AppVersion::parse(text) {
                Some(version) => Ok(Some(version)),
                None => Err(format!("{text:?} is not an app version")),
            },
        };
        Ok(Self {
            min: read(min)?,
            max: read(max)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PackEntry {
    pub id: String,
    pub state: EntryState,
    pub released_at: i64,
    pub apps: AppRange,
    pub ani_cli_version: String,
    pub ani_cli_commit: String,
    pub provider: String,
    pub mode_scope: ModeScope,
    pub script: Wanted,
    /// None for a pack that runs in fallback mode only.
    pub bridge: Option<BridgeEntry>,
    pub selftest_title: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BridgeEntry {
    pub protocol: u32,
    pub file: Wanted,
}

/// One tool for one system (docs/11-platforms-and-packaging.md, Managed installs).
#[derive(Debug, Clone, PartialEq)]
pub struct ToolEntry {
    pub name: String,
    /// Also the name of its folder. Versions have no order: another one than the installed
    /// one is an update.
    pub version: String,
    pub os: String,
    pub arch: String,
    pub file: Wanted,
    pub archive: Archive,
    /// What of the archive is written, as beginnings of paths in it. None: everything.
    pub keep: Option<Vec<String>>,
    /// Exactly the bytes that are written.
    pub unpacked_size: u64,
    pub bin: Vec<Program>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Archive {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "zip")]
    Zip,
    #[serde(rename = "tar.gz")]
    TarGz,
    #[serde(rename = "tar.xz")]
    TarXz,
    #[serde(rename = "7z")]
    SevenZ,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Program {
    pub name: String,
    pub path: String,
}

/// A short notice from the project, shown as a banner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "ProjectMessage")]
pub struct Message {
    pub id: String,
    pub level: MessageLevel,
    /// By language tag. English is always there.
    pub text: BTreeMap<String, String>,
    pub until: Option<i64>,
    #[serde(skip)]
    #[ts(skip)]
    pub(crate) apps: AppRange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum MessageLevel {
    Info,
    Warning,
}

impl Manifest {
    /// Only for a list whose signature was checked.
    pub(crate) fn read(json: &[u8]) -> Result<Self, UpdatesError> {
        let unsupported = |what: String| UpdatesError::ManifestUnsupported(what);
        let value: Value =
            serde_json::from_slice(json).map_err(|error| unsupported(error.to_string()))?;
        let schema = value.get("schema").and_then(Value::as_u64);
        if schema != Some(SCHEMA) {
            return Err(unsupported(format!("schema {schema:?}")));
        }
        let raw: RawManifest = parse(value).map_err(unsupported)?;
        if raw.sequence > LARGEST_SEQUENCE {
            return Err(unsupported(format!("sequence {}", raw.sequence)));
        }

        let revoked = revoked(&raw.packs);
        let mut seen: HashSet<String> = HashSet::new();
        let packs = readable("pack", raw.packs, read_pack)
            .into_iter()
            .filter(|pack| {
                // One word against a pack outweighs any other for it.
                let is_revoked = revoked.iter().any(|(id, _)| *id == pack.id);
                (pack.state == EntryState::Revoked) == is_revoked && seen.insert(pack.id.clone())
            })
            .collect();
        let tools = raw
            .tools
            .into_iter()
            .flat_map(|(name, entries)| readable("tool", entries, |entry| read_tool(&name, entry)))
            .collect();
        let untested_url = raw
            .upstream
            .and_then(|upstream| upstream.untested_url)
            .filter(|url| url.starts_with(UPSTREAM))
            .and_then(|url| Url::parse(&url).ok())
            // Also once `..` in it is worked out.
            .filter(|url| url.as_str().starts_with(UPSTREAM));
        Ok(Self {
            sequence: raw.sequence,
            generated_at: read_time(&raw.generated_at).map_err(unsupported)?,
            packs,
            revoked,
            tools,
            untested_url,
            messages: readable("message", raw.messages, read_message),
        })
    }

    pub fn pack(&self, id: &str) -> Option<&PackEntry> {
        self.packs.iter().find(|pack| pack.id == id)
    }

    pub fn is_revoked(&self, id: &str) -> bool {
        self.revoked.iter().any(|(revoked, _)| revoked == id)
    }

    pub(crate) fn revoked_ids(&self) -> impl Iterator<Item = &str> {
        self.revoked.iter().map(|(id, _)| id.as_str())
    }

    /// Whether a script was withdrawn, whatever pack it is in. One that a pack of the list
    /// still uses was not: then it was the bridge that was bad.
    pub fn is_revoked_script(&self, sha256: &str) -> bool {
        let is_used =
            |pack: &PackEntry| pack.state != EntryState::Revoked && pack.script.sha256 == sha256;
        let withdrawn = |(_, script): &(String, Option<String>)| script.as_deref() == Some(sha256);
        self.revoked.iter().any(withdrawn) && !self.packs.iter().any(is_used)
    }

    /// What the engine may run in this version of the app.
    pub fn for_engine(&self, app: AppVersion) -> PackList {
        let may_run = |pack: &&PackEntry| pack.state != EntryState::Revoked && pack.apps.fits(app);
        let scripts = self.revoked.iter().filter_map(|(_, script)| script.clone());
        PackList {
            packs: self
                .packs
                .iter()
                .filter(may_run)
                .map(|pack| ListedPack {
                    id: pack.id.clone(),
                    ani_cli_sha256: pack.script.sha256.clone(),
                    bridge_sha256: pack
                        .bridge
                        .as_ref()
                        .map(|bridge| bridge.file.sha256.clone()),
                    selftest_title: pack.selftest_title.clone(),
                })
                .collect(),
            revoked: self.revoked.iter().map(|(id, _)| id.clone()).collect(),
            revoked_scripts: scripts
                .filter(|script| self.is_revoked_script(script))
                .collect(),
        }
    }

    /// The tool for a system, named as `std::env::consts` names it.
    pub fn tool(&self, name: &str, os: &str, arch: &str) -> Option<&ToolEntry> {
        self.tools
            .iter()
            .find(|tool| tool.name == name && tool.os == os && tool.arch == arch)
    }

    /// The hosts of every file in the list, for [`HttpClient::also_allowing`].
    ///
    /// [`HttpClient::also_allowing`]: moonreel_common::http::HttpClient::also_allowing
    pub fn hosts(&self) -> BTreeSet<String> {
        let packs = self.packs.iter().flat_map(|pack| {
            let bridge = pack.bridge.as_ref().map(|bridge| &bridge.file);
            std::iter::once(&pack.script).chain(bridge)
        });
        packs
            .chain(self.tools.iter().map(|tool| &tool.file))
            .flat_map(|file| &file.urls)
            .filter_map(|url| url.host_str().map(Into::into))
            .collect()
    }

    /// The messages for this version of the app that are not over.
    pub fn messages(&self, app: AppVersion, now: i64) -> Vec<Message> {
        self.messages
            .iter()
            .filter(|message| message.apps.fits(app) && message.until.is_none_or(|end| now < end))
            .cloned()
            .collect()
    }
}

#[derive(Deserialize)]
struct RawManifest {
    sequence: u64,
    generated_at: String,
    packs: Vec<Value>,
    #[serde(default)]
    tools: BTreeMap<String, Vec<Value>>,
    #[serde(default)]
    upstream: Option<RawUpstream>,
    #[serde(default)]
    messages: Vec<Value>,
}

#[derive(Deserialize)]
struct RawUpstream {
    untested_url: Option<String>,
}

#[derive(Deserialize)]
struct RawPack {
    id: String,
    state: EntryState,
    released_at: String,
    min_app_version: Option<String>,
    max_app_version: Option<String>,
    ani_cli_version: String,
    ani_cli_commit: String,
    provider: String,
    #[serde(default)]
    mode_scope: ModeScope,
    ani_cli: RawFile,
    bridge: Option<RawBridge>,
    selftest_title: String,
}

#[derive(Deserialize)]
struct RawFile {
    urls: Vec<String>,
    sha256: String,
    size: u64,
}

#[derive(Deserialize)]
struct RawBridge {
    protocol: u32,
    #[serde(flatten)]
    file: RawFile,
}

#[derive(Deserialize)]
struct RawTool {
    version: String,
    os: String,
    arch: String,
    #[serde(flatten)]
    file: RawFile,
    archive: Archive,
    keep: Option<Vec<String>>,
    unpacked_size: Option<u64>,
    bin: Vec<Program>,
}

#[derive(Deserialize)]
struct RawMessage {
    id: String,
    level: MessageLevel,
    min_app_version: Option<String>,
    max_app_version: Option<String>,
    text: BTreeMap<String, String>,
    until: Option<String>,
}

/// Read on their own and first: whatever else is wrong with an entry, `revoked` counts.
fn revoked(entries: &[Value]) -> Vec<(String, Option<String>)> {
    let text = |value: Option<&Value>| value.and_then(Value::as_str).map(str::to_owned);
    entries
        .iter()
        .filter(|entry| entry.get("state").and_then(Value::as_str) == Some("revoked"))
        .filter_map(|entry| {
            Some((
                text(entry.get("id"))?,
                text(entry.pointer("/ani_cli/sha256")),
            ))
        })
        .collect()
}

fn parse<T: DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|error| error.to_string())
}

fn readable<T>(
    kind: &str,
    entries: Vec<Value>,
    read: impl Fn(Value) -> Result<T, String>,
) -> Vec<T> {
    let read = |entry: Value| {
        let name = ["id", "version"]
            .iter()
            .find_map(|key| entry.get(key)?.as_str().map(str::to_owned))
            .unwrap_or_default();
        read(entry)
            .inspect_err(|error| {
                tracing::warn!(kind, ?name, %error, "an entry of the engine manifest is left out");
            })
            .ok()
    };
    entries.into_iter().filter_map(read).collect()
}

fn read_pack(entry: Value) -> Result<PackEntry, String> {
    let raw: RawPack = parse(entry)?;
    for name in [&raw.id, &raw.ani_cli_version, &raw.provider] {
        folder_name(name)?;
    }
    if raw.id.starts_with(UNTESTED) {
        return Err("the ID of an untested pack".into());
    }
    if raw.ani_cli_commit.len() != 40 || !is_hex(&raw.ani_cli_commit) {
        return Err("ani_cli_commit is not a commit".into());
    }
    if raw.selftest_title.trim().is_empty() {
        return Err("no selftest_title".into());
    }
    let bridge = match raw.bridge {
        None => None,
        Some(bridge) => Some(BridgeEntry {
            protocol: bridge.protocol,
            file: file(bridge.file, LARGEST_SCRIPT)?,
        }),
    };
    Ok(PackEntry {
        released_at: read_time(&raw.released_at)?,
        apps: AppRange::read(
            raw.min_app_version.as_deref(),
            raw.max_app_version.as_deref(),
        )?,
        script: file(raw.ani_cli, LARGEST_SCRIPT)?,
        bridge,
        id: raw.id,
        state: raw.state,
        ani_cli_version: raw.ani_cli_version,
        ani_cli_commit: raw.ani_cli_commit,
        provider: raw.provider,
        mode_scope: raw.mode_scope,
        selftest_title: raw.selftest_title,
    })
}

fn read_tool(name: &str, entry: Value) -> Result<ToolEntry, String> {
    let raw: RawTool = parse(entry)?;
    for name in [name, &raw.version] {
        folder_name(name)?;
    }
    let file = file(raw.file, LARGEST_TOOL)?;
    let unpacked_size = match (raw.archive, raw.unpacked_size) {
        (Archive::None, None) => file.size,
        (Archive::None, Some(size)) if size != file.size => {
            return Err("unpacked_size of a file that is not packed".into());
        }
        (_, Some(size)) if (1..=LARGEST_TOOL).contains(&size) => size,
        (_, size) => return Err(format!("unpacked_size {size:?}")),
    };
    let programs = raw.bin.iter().map(|program| program.path.as_str());
    // A beginning can end in the middle of a name, or with the slash after a folder.
    let kept = raw.keep.iter().flatten();
    let kept = kept.map(|path| path.strip_suffix('/').unwrap_or(path));
    if let Some(path) = programs.chain(kept).find(|path| !is_inner_path(path)) {
        return Err(format!("the path {path:?}"));
    }
    if raw.bin.is_empty() || raw.bin.iter().any(|program| !is_inner_path(&program.name)) {
        return Err("no usable name in bin".into());
    }
    if raw.keep.as_ref().is_some_and(Vec::is_empty) {
        return Err("keep names nothing".into());
    }
    Ok(ToolEntry {
        name: name.into(),
        version: raw.version,
        os: raw.os,
        arch: raw.arch,
        file,
        archive: raw.archive,
        keep: raw.keep,
        unpacked_size,
        bin: raw.bin,
    })
}

fn read_message(entry: Value) -> Result<Message, String> {
    let raw: RawMessage = parse(entry)?;
    if !raw.text.contains_key("en") {
        return Err("no English text".into());
    }
    if raw
        .text
        .values()
        .any(|text| text.chars().count() > LONGEST_MESSAGE)
    {
        return Err("too long".into());
    }
    Ok(Message {
        until: raw.until.as_deref().map(read_time).transpose()?,
        apps: AppRange::read(
            raw.min_app_version.as_deref(),
            raw.max_app_version.as_deref(),
        )?,
        id: raw.id,
        level: raw.level,
        text: raw.text,
    })
}

fn folder_name(name: &str) -> Result<(), String> {
    if is_folder_name(name) {
        Ok(())
    } else {
        Err(format!("the name {name:?}"))
    }
}

fn file(raw: RawFile, largest: u64) -> Result<Wanted, String> {
    if raw.urls.is_empty() {
        return Err("a file without an address".into());
    }
    if raw.sha256.len() != 64 || !is_hex(&raw.sha256) {
        return Err("sha256 is not a checksum".into());
    }
    if !(1..=largest).contains(&raw.size) {
        return Err(format!("size {}", raw.size));
    }
    let urls = raw.urls.iter().map(|url| Url::parse(url));
    Ok(Wanted {
        // Which of them may be reached is the client's to say.
        urls: urls
            .collect::<Result<_, _>>()
            .map_err(|error| error.to_string())?,
        sha256: raw.sha256,
        size: raw.size,
    })
}

fn is_hex(text: &str) -> bool {
    text.bytes()
        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Unix seconds of a time as the list writes it: RFC 3339.
pub fn read_time(text: &str) -> Result<i64, String> {
    text.parse::<Timestamp>()
        .map(Timestamp::as_second)
        .map_err(|error| format!("{text:?}: {error}"))
}
