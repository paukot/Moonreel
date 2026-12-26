// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

//! The parsers against what each supported ani-cli version really printed.

use std::fmt::Debug;
use std::fs;
use std::path::{Path, PathBuf};

use moonreel_common::ids::Mode;
use moonreel_engine::EngineError;
use moonreel_engine::bridge_parser::{ParseError, episodes, links, search, selftest};
use moonreel_engine::messages::{Meaning, Run, known_message};
use moonreel_engine::pack::Bundled;
use serde_json::Value;
use sha2::{Digest, Sha256};

fn engine_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engine")
}

fn recorded(name: &str) -> String {
    let folder = engine_folder().join("fixtures/outputs/5.2.4");
    fs::read_to_string(folder.join(name)).unwrap()
}

/// Reads any answer of the bridge, by the operation its header names.
fn read(text: &str) -> Result<Box<dyn Debug>, ParseError> {
    let operation = text.split('\t').nth(2).unwrap();
    Ok(match operation {
        "selftest" => Box::new(selftest(text)?),
        "search" => Box::new(search(text, "recorded")?),
        "episodes" => Box::new(episodes(text)?),
        _ => Box::new(links(text)?),
    })
}

fn answers() -> Vec<(String, String)> {
    let folder = engine_folder().join("fixtures/outputs");
    let mut found = Vec::new();
    for version in fs::read_dir(folder).unwrap() {
        for file in fs::read_dir(version.unwrap().path()).unwrap() {
            let path = file.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if name.starts_with("bridge-") {
                found.push((name, fs::read_to_string(path).unwrap()));
            }
        }
    }
    assert!(!found.is_empty());
    found
}

#[test]
fn reads_the_recorded_selftest() {
    insta::assert_debug_snapshot!(selftest(&recorded("bridge-selftest-ok.tsv")).unwrap());
}

#[test]
fn reads_the_recorded_search() {
    let shows = search(&recorded("bridge-search-ok.tsv"), "recorded").unwrap();
    let lines: Vec<_> = shows
        .iter()
        .map(|show| {
            let ids = (show.anilist_id.map(|id| id.0), show.mal_id.map(|id| id.0));
            format!("{ids:?} {}", show.title)
        })
        .collect();
    insta::assert_snapshot!(lines.join("\n"));
}

#[test]
fn reads_the_recorded_episodes() {
    let list = episodes(&recorded("bridge-episodes-ok.tsv")).unwrap();
    let ends = (&list[0].0, &list[list.len() - 1].0);
    insta::assert_debug_snapshot!((list.len(), ends));
}

#[test]
fn reads_the_recorded_links() {
    for name in ["ok", "dub", "absent"] {
        let list = links(&recorded(&format!("bridge-links-{name}.tsv"))).unwrap();
        let lines: Vec<_> = list
            .iter()
            .map(|link| {
                assert!(link.url.starts_with("https://example.invalid/"));
                format!(
                    "{} {} hls={} referer={} audio={} subtitle={}",
                    link.quality,
                    link.server,
                    link.hls,
                    link.referer.is_some(),
                    link.audio_url.is_some(),
                    link.subtitle_url.is_some()
                )
            })
            .collect();
        insta::assert_snapshot!(format!("recorded_links_{name}"), lines.join("\n"));
    }
}

#[test]
fn damage_to_any_recorded_answer_is_noticed() {
    for (name, text) in answers() {
        let lines: Vec<_> = text.lines().collect();
        for kept in 1..lines.len() {
            let cut = lines[..kept].join("\n");
            let error = read(&cut).err();
            assert_eq!(error, Some(ParseError::NoTrailer(kept - 1)), "{name}");
        }
        let mut one_less = lines.clone();
        one_less.remove(1);
        let error = read(&one_less.join("\n")).err();
        assert!(
            matches!(error, Some(ParseError::WrongCount { .. })),
            "{name}: {error:?}"
        );
    }
}

#[test]
fn noise_and_windows_line_ends_change_no_recorded_answer() {
    let noise = "upstream says something\n".repeat(2 * 1024 * 1024 / 24);
    for (name, text) in answers() {
        let expected = format!("{:?}", read(&text).unwrap());
        let windows = text.replace('\n', "\r\n");
        assert_eq!(format!("{:?}", read(&windows).unwrap()), expected, "{name}");
        let (header, rest) = text.split_once('\n').unwrap();
        let noisy = format!("{header}\n{noise}{rest}");
        assert_eq!(format!("{:?}", read(&noisy).unwrap()), expected, "{name}");
    }
}

#[test]
fn understands_the_recorded_messages() {
    let run = |selected, captured| Run {
        mode: Mode::Sub,
        selected,
        captured,
    };
    let captured = Some(Meaning::ListCaptured);
    for (name, run, expected) in [
        ("search", run(false, true), captured.clone()),
        ("episodes", run(true, true), captured.clone()),
        ("single", run(false, true), captured),
        (
            "beyond-count",
            run(true, false),
            Some(Meaning::Error(EngineError::ResultShifted)),
        ),
    ] {
        let text = recorded(&format!("stderr-fallback-{name}.txt"));
        assert_eq!(known_message(&text, run), expected, "{name}");
    }
}

#[test]
fn the_pinned_bridge_is_the_one_in_the_repository() {
    let root = engine_folder().join("..");
    let text = fs::read_to_string(root.join("engine/manifest/bundled.json")).unwrap();
    let pinned: Value = serde_json::from_str(&text).unwrap();
    let bridge = fs::read(root.join(pinned["bridge"]["path"].as_str().unwrap())).unwrap();

    let sha256 = hex::encode(Sha256::digest(&bridge));
    assert_eq!(pinned["bridge"]["sha256"], *sha256);
    assert_eq!(pinned["bridge"]["size"], bridge.len());
    assert_eq!(
        Bundled::read().unwrap().trusted().bridge_sha256,
        Some(sha256)
    );
}
