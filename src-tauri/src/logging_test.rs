// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use moonreel_storage::settings::LogLevel;
use tempfile::TempDir;

use crate::logging::{LogEntry, Logging, entries};

/// Runs `write` with a log of its own and returns the one file it made.
fn logged(write: impl FnOnce(&Logging)) -> (String, String) {
    let folder = TempDir::new().unwrap();
    let (subscriber, logging) = Logging::build(folder.path(), Some(Path::new("/home/al")));
    tracing::subscriber::with_default(subscriber, || write(&logging));
    logging.stop();

    let files: Vec<_> = std::fs::read_dir(folder.path())
        .unwrap()
        .map(|entry| entry.unwrap())
        .collect();
    assert_eq!(files.len(), 1);
    (
        files[0].file_name().into_string().unwrap(),
        std::fs::read_to_string(files[0].path()).unwrap(),
    )
}

#[test]
fn the_file_is_named_after_the_day() {
    let (name, _) = logged(|_| tracing::info!("hello"));
    let day = name.strip_prefix("moonreel.log.").unwrap();
    assert_eq!(day.len(), "2026-12-26".len(), "{name}");
}

#[test]
fn every_line_is_redacted() {
    let (_, text) = logged(|_| {
        tracing::info!(
            url = "https://cdn.example/v/a.m3u8?sig=secret",
            path = ?Path::new("/home/al/file"),
            "open socks5://me:secret@proxy.example"
        );
    });
    assert!(text.contains("https://cdn.example/v/…"), "{text}");
    assert!(text.contains("~/file"), "{text}");
    assert!(!text.contains("secret"), "{text}");
}

#[test]
fn the_level_can_change_and_libraries_stay_quiet() {
    let (_, text) = logged(|logging| {
        tracing::debug!("one");
        tracing::info!("two");
        logging.set_level(LogLevel::Debug);
        tracing::debug!("three");
        tracing::info!(target: "sqlx", "four");
        tracing::warn!(target: "sqlx", "five");
        logging.set_level(LogLevel::Error);
        tracing::warn!("six");
        tracing::error!("seven");
    });
    let seen: Vec<_> = ["one", "two", "three", "four", "five", "six", "seven"]
        .into_iter()
        .filter(|word| text.contains(word))
        .collect();
    assert_eq!(seen, ["two", "three", "five", "seven"], "{text}");
}

#[test]
fn a_missing_folder_is_not_fatal() {
    let folder = TempDir::new().unwrap();
    let file = folder.path().join("file");
    std::fs::write(&file, "").unwrap();
    let (subscriber, logging) = Logging::build(&file.join("logs"), None);
    tracing::subscriber::with_default(subscriber, || tracing::error!("nowhere to go"));
    logging.stop();
}

#[test]
fn entries_are_newest_first_with_their_following_lines() {
    let folder = TempDir::new().unwrap();
    let write = |name: &str, text: &str| std::fs::write(folder.path().join(name), text).unwrap();
    write(
        "moonreel.log.2026-02-28",
        "2026-02-28T23:00:00.000000Z  INFO moonreel::older: not read\n",
    );
    write(
        "moonreel.log.2026-03-01",
        "2026-03-01T10:00:00.000000Z  WARN moonreel::a: first\n",
    );
    write(
        "moonreel.log.2026-03-02",
        "the end of a line that was cut\n\
         2026-03-02T10:00:00.000000Z ERROR moonreel::b: panicked\n\
         \x20  0: a frame\n\
         2026-03-02T10:00:01.500000Z  INFO moonreel::c::d: started version=\"1\"\n\
         2026-03-02T10:00:02.000000Z DEBUG moonreel::e: more\n",
    );
    write(
        "something.else",
        "2026-03-03T10:00:00.000000Z ERROR x: no\n",
    );

    let read = entries(folder.path(), LogLevel::Info);

    assert_eq!(
        read,
        [
            LogEntry {
                at: 1_772_445_601,
                level: LogLevel::Info,
                module: "moonreel::c::d".into(),
                text: "started version=\"1\"".into(),
            },
            LogEntry {
                at: 1_772_445_600,
                level: LogLevel::Error,
                module: "moonreel::b".into(),
                text: "panicked\n   0: a frame".into(),
            },
            LogEntry {
                at: 1_772_359_200,
                level: LogLevel::Warn,
                module: "moonreel::a".into(),
                text: "first".into(),
            },
        ]
    );
    assert_eq!(entries(folder.path(), LogLevel::Error).len(), 1);
    assert_eq!(entries(folder.path(), LogLevel::Debug).len(), 4);
}

#[test]
fn no_more_than_the_newest_five_hundred() {
    let folder = TempDir::new().unwrap();
    let lines: String = (0..600)
        .map(|n| format!("2026-03-01T10:00:00.000000Z  INFO moonreel: {n}\n"))
        .collect();
    std::fs::write(folder.path().join("moonreel.log.2026-03-01"), lines).unwrap();

    let read = entries(folder.path(), LogLevel::Info);

    assert_eq!(read.len(), 500);
    assert_eq!(read[0].text, "599");
    assert_eq!(read[499].text, "100");
}
