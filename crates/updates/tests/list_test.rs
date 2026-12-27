// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_common::pack::ModeScope;
use moonreel_updates::testing::{ThrowawayKeys, list, pack};
use moonreel_updates::{AppVersion, Archive, EntryState, Keys, SignedBy, SignedList, UpdatesError};
use serde_json::{Value, json};

const SHA256: &str = "ca978112ca1bbdcafac231b39a23dc4da786eff8147c4e72b9807785afee48bb";
const SERVER: &str = "https://files.example.com";

fn app(version: &str) -> AppVersion {
    AppVersion::parse(version).unwrap()
}

fn read(list: &Value) -> Result<SignedList, UpdatesError> {
    let keys = ThrowawayKeys::default();
    keys.keys().open(&keys.sign(SignedBy::Current, list))
}

fn entry(id: &str) -> Value {
    pack(id, SERVER, b"a", Some(b"b"))
}

fn with(mut value: Value, path: &str, new: Value) -> Value {
    let (parent, key) = path.rsplit_once('/').unwrap();
    value.pointer_mut(parent).unwrap()[key] = new;
    value
}

#[test]
fn a_list_signed_by_either_key_counts() {
    let keys = ThrowawayKeys::default();
    for key in [SignedBy::Current, SignedBy::Spare] {
        let signed = keys.sign(key, &list(7, &[entry("a")]));
        let read = keys.keys().open(&signed).unwrap();
        assert_eq!(read.signed_by, key);
        assert_eq!(read.manifest.sequence, 7);
        assert_eq!(read.manifest.packs[0].id, "a");
    }
}

#[test]
fn anything_else_does_not() {
    let (keys, stranger) = (ThrowawayKeys::default(), ThrowawayKeys::default());
    let (old, new) = (list(1, &[]), list(2, &[]));
    let signed = keys.sign(SignedBy::Current, &new);
    let is_refused = |keys: &Keys, signed: &[u8]| {
        matches!(keys.open(signed), Err(UpdatesError::SignatureInvalid))
    };
    let trusted = keys.keys();
    assert!(trusted.open(&signed).is_ok());

    assert!(is_refused(&stranger.keys(), &signed), "another key");
    assert!(is_refused(&Keys::new("", ""), &signed), "no key");
    let mut changed = signed.clone();
    *changed.last_mut().unwrap() ^= 1;
    assert!(is_refused(&trusted, &changed), "a changed byte");
    let mut longer = signed.clone();
    longer.push(b'\n');
    assert!(is_refused(&trusted, &longer), "one byte more");
    assert!(is_refused(&trusted, &signed[..signed.len() - 1]), "cut");
    let old_signature =
        keys.signature(SignedBy::Current, &serde_json::to_vec_pretty(&old).unwrap());
    let mixed = [
        old_signature.as_bytes(),
        b"\n",
        &serde_json::to_vec_pretty(&new).unwrap(),
    ];
    assert!(is_refused(&trusted, &mixed.concat()), "of another list");
    let comment = String::from_utf8(signed.clone()).unwrap();
    let comment = comment.replacen("trusted comment: test", "trusted comment: best", 1);
    assert_ne!(comment.as_bytes(), signed);
    assert!(
        is_refused(&trusted, comment.as_bytes()),
        "a changed comment"
    );
    let bare = serde_json::to_vec_pretty(&new).unwrap();
    for bytes in [
        &b""[..],
        b"\n\n",
        b"\n\n\n\n",
        b"<html>\n\n</html>",
        &bare,
        &[0xff; 99],
    ] {
        assert!(is_refused(&trusted, bytes), "no signature");
    }
}

#[test]
fn what_replaces_what() {
    let keys = ThrowawayKeys::default();
    let of = |key, sequence| {
        let signed = keys.sign(key, &list(sequence, &[]));
        keys.keys().open(&signed).unwrap()
    };
    let (current, spare) = (SignedBy::Current, SignedBy::Spare);
    let highest = (1 << 53) - 1;
    // The list in use, the one that is offered, and whether it is new, or refused.
    let rows = [
        (Some((current, 5)), (current, 6), Ok(true)),
        (Some((current, 5)), (current, 5), Ok(false)),
        (
            Some((current, 5)),
            (current, 4),
            Err("updates.manifest_rollback"),
        ),
        (Some((current, highest)), (spare, 5), Ok(true)),
        (Some((spare, 5)), (spare, 6), Ok(true)),
        (
            Some((spare, 5)),
            (spare, 4),
            Err("updates.manifest_rollback"),
        ),
        (
            Some((spare, 5)),
            (current, highest),
            Err("updates.signature_invalid"),
        ),
        // The lowest number of the build is 3.
        (None, (current, 3), Ok(true)),
        (None, (current, 2), Err("updates.manifest_rollback")),
        (
            Some((current, 5)),
            (spare, 2),
            Err("updates.manifest_rollback"),
        ),
    ];
    for (kept, (key, sequence), expected) in rows {
        let kept = kept.map(|(key, sequence)| of(key, sequence));
        let found = of(key, sequence).replaces(kept.as_ref(), 3);
        let found = found.map_err(|error| moonreel_common::error::CommandError::from(error).code);
        assert_eq!(found, expected.map_err(Into::into), "{key:?} {sequence}");
    }
}

#[test]
fn a_list_of_another_kind_is_not_read() {
    let good = list(1, &[]);
    for bad in [
        with(good.clone(), "/schema", json!(2)),
        with(good.clone(), "/schema", json!("1")),
        with(good.clone(), "/sequence", json!(-1)),
        with(good.clone(), "/sequence", json!(1_u64 << 53)),
        with(good.clone(), "/generated_at", json!("yesterday")),
        with(good.clone(), "/packs", json!({})),
        json!([]),
        json!("text"),
    ] {
        let found = read(&bad);
        assert!(
            matches!(found, Err(UpdatesError::ManifestUnsupported(_))),
            "{bad}"
        );
    }
    // Something new beside what is known is no reason to refuse it.
    assert!(read(&with(good, "/new", json!(1))).is_ok());
}

#[test]
fn an_entry_is_read_in_full() {
    let entry = with(entry("9.9.9-made-up-1"), "/max_app_version", json!("0.5.0"));
    let list = read(&list(1, &[entry])).unwrap();
    let pack = list.manifest.pack("9.9.9-made-up-1").unwrap();

    assert_eq!(pack.state, EntryState::Current);
    assert_eq!(pack.released_at, 1_796_083_200);
    assert_eq!(pack.mode_scope, ModeScope::Links);
    assert_eq!((pack.script.size, pack.script.sha256.as_str()), (1, SHA256));
    assert_eq!(pack.bridge.as_ref().unwrap().protocol, 1);
    for (version, fits) in [
        ("0.0.9", false),
        ("0.1.0", true),
        ("0.1.0-beta.1", true),
        ("0.5.0+build", true),
        ("0.5.1", false),
        ("1.0.0", false),
    ] {
        assert_eq!(pack.apps.fits(app(version)), fits, "{version}");
    }
    for bad in ["", "1", "1.2", "1.2.3.4", "1.2.x", "-1.2.3"] {
        assert_eq!(AppVersion::parse(bad), None, "{bad:?}");
    }
}

#[test]
fn a_bad_entry_is_left_out_alone() {
    let changes = [
        ("/id", json!("../x")),
        ("/id", json!("untested-012345678901")),
        ("/state", json!("new")),
        ("/released_at", json!("soon")),
        ("/min_app_version", json!("1")),
        ("/ani_cli_commit", json!("master")),
        ("/provider", json!("a/b")),
        ("/mode_scope", json!("some")),
        ("/selftest_title", json!(" ")),
        ("/ani_cli/urls", json!([])),
        ("/ani_cli/urls", json!(["ani-cli"])),
        ("/ani_cli/sha256", json!("AB")),
        ("/ani_cli/size", json!(0)),
        ("/ani_cli/size", json!(2_000_000)),
        ("/bridge/size", json!(-1)),
        ("/bridge/protocol", json!("1")),
    ];
    for (path, value) in changes {
        let bad = with(entry("bad"), path, value.clone());
        let list = read(&list(1, &[bad, json!(7), entry("good")])).unwrap();
        let ids: Vec<_> = list.manifest.packs.iter().map(|pack| &pack.id).collect();
        assert_eq!(ids, ["good"], "{path} {value}");
    }
}

#[test]
fn a_withdrawn_pack_is_never_overlooked() {
    let revoked = |id: &str, sha256: &str| json!({ "id": id, "state": "revoked", "ani_cli": { "sha256": sha256 } });
    let other = "0".repeat(64);
    let mut newer = entry("same-script");
    newer["ani_cli"]["sha256"] = json!(SHA256);
    let list = read(&list(
        1,
        &[
            entry("twice"),
            revoked("twice", &other),
            // Only its bridge was bad.
            revoked("old-bridge", SHA256),
            newer,
            json!({ "id": "bare", "state": "revoked" }),
        ],
    ))
    .unwrap()
    .manifest;

    for id in ["twice", "old-bridge", "bare"] {
        assert!(list.is_revoked(id), "{id}");
        assert!(list.pack(id).is_none(), "{id}");
    }
    assert!(list.is_revoked_script(&other));
    assert!(!list.is_revoked_script(SHA256));

    let engine = list.for_engine(app("0.1.0"));
    let ids: Vec<_> = engine.packs.iter().map(|pack| &pack.id).collect();
    assert_eq!(ids, ["same-script"]);
    assert_eq!(engine.revoked, ["twice", "old-bridge", "bare"]);
    assert_eq!(engine.revoked_scripts, [other]);
    assert!(list.for_engine(app("0.0.1")).packs.is_empty());
}

#[test]
fn tools_are_found_by_system() {
    let tool = json!({
        "version": "9.1-20261130", "os": "linux", "arch": "x86_64",
        "urls": ["https://tools.example.com/ffmpeg.tar.xz"], "sha256": SHA256, "size": 100,
        "archive": "tar.xz", "unpacked_size": 300,
        "keep": ["top/bin/ffmpeg", "top/lib/lib", "top/doc/"],
        "bin": [{ "name": "ffmpeg", "path": "top/bin/ffmpeg" }],
    });
    let one_file = json!({
        "version": "1", "os": "windows", "arch": "x86_64",
        "urls": ["https://tools.example.com/yt-dlp.exe"], "sha256": SHA256, "size": 100,
        "archive": "none", "bin": [{ "name": "yt-dlp", "path": "yt-dlp.exe" }],
    });
    let arm = with(tool.clone(), "/arch", json!("aarch64"));
    let mut bad: Vec<Value> = [
        ("/archive", json!("rar")),
        ("/version", json!("a/b")),
        ("/unpacked_size", json!(null)),
        ("/unpacked_size", json!(2_u64 << 30)),
        ("/keep", json!([])),
        ("/keep", json!(["../x"])),
        ("/keep", json!(["/"])),
        ("/bin", json!([])),
        ("/bin", json!([{ "name": "ffmpeg", "path": "../ffmpeg" }])),
        ("/bin", json!([{ "name": "", "path": "ffmpeg" }])),
        ("/size", json!(0)),
    ]
    .map(|(path, value)| with(arm.clone(), path, value))
    .into();
    bad.push(tool.clone());
    let mut full = list(1, &[entry("a")]);
    full["tools"] = json!({ "ffmpeg": bad, "yt-dlp": [one_file] });
    let list = read(&full).unwrap().manifest;

    let found = list.tool("ffmpeg", "linux", "x86_64").unwrap();
    assert_eq!(found.archive, Archive::TarXz);
    assert_eq!(found.unpacked_size, 300);
    assert_eq!(found.keep.as_ref().unwrap().len(), 3);
    assert_eq!(found.bin[0].path, "top/bin/ffmpeg");
    assert_eq!(list.tool("ffmpeg", "linux", "aarch64"), None);
    let found = list.tool("yt-dlp", "windows", "x86_64").unwrap();
    assert_eq!((found.unpacked_size, &found.keep), (100, &None));
    let hosts: Vec<_> = list.hosts().into_iter().collect();
    assert_eq!(hosts, ["files.example.com", "tools.example.com"]);
}

#[test]
fn a_message_is_shown_while_it_counts() {
    let message = |id: &str| json!({ "id": id, "level": "info", "text": { "en": "x", "pl": "y" } });
    let mut full = list(1, &[]);
    full["messages"] = json!([
        message("always"),
        with(message("over"), "/until", json!("1970-01-01T00:01:40Z")),
        with(message("newer-app"), "/min_app_version", json!("2.0.0")),
        with(message("bad-level"), "/level", json!("warn")),
        with(message("no-english"), "/text", json!({ "pl": "y" })),
        with(
            message("too-long"),
            "/text",
            json!({ "en": "x".repeat(301) })
        ),
    ]);
    let list = read(&full).unwrap().manifest;
    let ids = |version, now| -> Vec<String> {
        let messages = list.messages(app(version), now).into_iter();
        messages.map(|message| message.id).collect()
    };
    assert_eq!(ids("1.0.0", 99), ["always", "over"]);
    assert_eq!(ids("1.0.0", 100), ["always"]);
    assert_eq!(ids("2.0.0", 100), ["always", "newer-app"]);
}

#[test]
fn the_unchecked_script_comes_from_upstream_only() {
    let upstream = "https://raw.githubusercontent.com/pystardust/ani-cli/";
    let read = |url: String| {
        let mut full = list(1, &[]);
        full["upstream"] = json!({ "untested_url": url });
        read(&full).unwrap().manifest.untested_url
    };
    assert!(read(format!("{upstream}master/ani-cli")).is_some());
    for bad in [
        "https://example.com/ani-cli".to_owned(),
        format!("{upstream}../../someone/else/ani-cli"),
        format!("{upstream}%2e%2e/%2e%2e/someone/else/ani-cli"),
    ] {
        assert_eq!(read(bad.clone()), None, "{bad}");
    }
}

/// The list that the project publishes, as its builder (`engine/manifest/build.mjs`) writes it.
#[test]
fn every_entry_of_the_projects_own_list_can_be_read() {
    let source = include_str!("../../../engine/manifest/manifest.source.json");
    let mut source: Value = serde_json::from_str(source).unwrap();
    source["schema"] = json!(1);
    source["sequence"] = json!(1);
    source["generated_at"] = json!("2026-12-01T00:00:00Z");

    let manifest = read(&source).unwrap().manifest;
    let packs = source["packs"].as_array().unwrap();
    assert!(!packs.is_empty());
    for pack in packs {
        let id = pack["id"].as_str().unwrap();
        assert!(manifest.pack(id).is_some(), "{id}");
    }
    for (name, entries) in source["tools"].as_object().unwrap() {
        for tool in entries.as_array().unwrap() {
            let system = |key: &str| tool[key].as_str().unwrap();
            let (os, arch) = (system("os"), system("arch"));
            assert!(
                manifest.tool(name, os, arch).is_some(),
                "{name} {os} {arch}"
            );
        }
    }
    assert!(manifest.untested_url.is_some());
}
