// SPDX-License-Identifier: GPL-3.0-or-later

//! One log file per day, the newest seven kept, with every line redacted on its way to the
//! file (docs/03-architecture.md, Logging; docs/10-errors-and-recovery.md, Logs).

use std::backtrace::Backtrace;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use moonreel_common::paths::LOG_FILE_PREFIX;
use moonreel_common::redact::Redactor;
use moonreel_storage::settings::LogLevel;
use serde::Serialize;
use tracing::Subscriber;
use tracing::level_filters::LevelFilter;
use tracing_appender::non_blocking::{NonBlocking, WorkerGuard};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::filter::Targets;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::{Layer, Registry, reload};
use ts_rs::TS;

const FILES_KEPT: usize = 7;
/// Today's file and the one before are read back, each from at most this far before its end.
const FILES_READ: usize = 2;
const BYTES_READ: u64 = 2 * 1024 * 1024;
/// As many as the log viewer shows.
const ENTRIES: usize = 500;

/// One line of the log, with the lines that have no time of their own.
#[derive(Debug, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct LogEntry {
    /// Unix seconds.
    pub at: i64,
    pub level: LogLevel,
    /// Where in the program it was written.
    pub module: String,
    pub text: String,
}

pub struct Logging {
    writer: Arc<WriterGuard>,
    filter: reload::Handle<Targets, Registry>,
}

/// Lines are written by a thread of the appender. Dropping its guard writes out what waits.
#[derive(Default)]
struct WriterGuard(Mutex<Option<WorkerGuard>>);

impl WriterGuard {
    fn stop(&self) {
        drop(self.0.lock().unwrap_or_else(PoisonError::into_inner).take());
    }
}

impl Logging {
    /// Starts logging for the whole process. If the file cannot be opened the app runs
    /// without a log.
    pub fn start(folder: &Path, home: Option<&Path>) -> Self {
        let (subscriber, logging) = Self::build(folder, home);
        // Fails only when called twice, and then the first one stays.
        let _ = tracing::subscriber::set_global_default(subscriber);
        log_panics(logging.writer.clone());
        logging
    }

    fn build(folder: &Path, home: Option<&Path>) -> (impl Subscriber + use<>, Self) {
        let appender = RollingFileAppender::builder()
            .rotation(Rotation::DAILY)
            .filename_prefix(LOG_FILE_PREFIX)
            .max_log_files(FILES_KEPT)
            .build(folder);
        let (writer, guard) = match appender {
            Ok(appender) => {
                let (writer, guard) = tracing_appender::non_blocking(appender);
                (Some(writer), Some(guard))
            }
            Err(_) => (None, None),
        };
        let (filter, handle) = reload::Layer::new(targets(LogLevel::Info));
        let file = writer.map(|writer| {
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(RedactingWriter {
                    writer,
                    redactor: Arc::new(Redactor::new(home)),
                })
        });
        let logging = Self {
            writer: Arc::new(WriterGuard(Mutex::new(guard))),
            filter: handle,
        };
        (Registry::default().with(file.with_filter(filter)), logging)
    }

    pub fn set_level(&self, level: LogLevel) {
        // Fails only if the subscriber is gone, and then there is no log.
        let _ = self.filter.reload(targets(level));
    }

    /// Writes out what is still waiting. Nothing is logged afterwards.
    pub fn stop(&self) {
        self.writer.stop();
    }
}

/// The level applies to Moonreel's own crates. Libraries only report problems: at `debug`
/// some of them print whole requests.
fn targets(level: LogLevel) -> Targets {
    let own = filter_of(level);
    Targets::new()
        .with_default(own.min(LevelFilter::WARN))
        .with_target("moonreel", own)
}

fn filter_of(level: LogLevel) -> LevelFilter {
    match level {
        LogLevel::Error => LevelFilter::ERROR,
        LogLevel::Warn => LevelFilter::WARN,
        LogLevel::Info => LevelFilter::INFO,
        LogLevel::Debug => LevelFilter::DEBUG,
    }
}

/// The newest entries at `level` or graver, the newest first. As written: already redacted.
pub fn entries(folder: &Path, level: LogLevel) -> Vec<LogEntry> {
    let mut found = Vec::new();
    for (_, text) in newest_files(folder) {
        let mut of_the_file: Vec<LogEntry> = Vec::new();
        for line in text.lines() {
            match (entry(line), of_the_file.last_mut()) {
                (Some(entry), _) => of_the_file.push(entry),
                // A backtrace, or a program's own lines.
                (None, Some(before)) => {
                    before.text.push('\n');
                    before.text.push_str(line);
                }
                (None, None) => {}
            }
        }
        let wanted = of_the_file
            .into_iter()
            .rev()
            .filter(|entry| filter_of(entry.level) <= filter_of(level));
        found.extend(wanted.take(ENTRIES - found.len()));
    }
    found
}

/// `2026-03-01T12:00:00.000000Z  INFO module::path: text`, as the subscriber writes it.
fn entry(line: &str) -> Option<LogEntry> {
    let (time, rest) = line.split_once(' ')?;
    let at = time.parse::<jiff::Timestamp>().ok()?.as_second();
    let (level, rest) = rest.trim_start().split_once(' ')?;
    let level = match level {
        "ERROR" => LogLevel::Error,
        "WARN" => LogLevel::Warn,
        "INFO" => LogLevel::Info,
        "DEBUG" => LogLevel::Debug,
        _ => return None,
    };
    let (module, text) = rest.split_once(": ").unwrap_or(("", rest));
    Some(LogEntry {
        at,
        level,
        module: module.to_owned(),
        text: text.to_owned(),
    })
}

/// The newest log files, by name, which holds the day. Each with its end.
pub fn newest_files(folder: &Path) -> Vec<(String, String)> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let prefix = format!("{LOG_FILE_PREFIX}.");
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.starts_with(&prefix))
        .collect();
    names.sort_unstable_by(|one, other| other.cmp(one));
    names.truncate(FILES_READ);
    names
        .into_iter()
        .filter_map(|name| {
            let text = end_of(&folder.join(&name)).ok()?;
            Some((name, text))
        })
        .collect()
}

/// The last [`BYTES_READ`] of a file, from the start of a line.
fn end_of(file: &Path) -> io::Result<String> {
    let mut file = File::open(file)?;
    let length = file.metadata()?.len();
    let from = length.saturating_sub(BYTES_READ);
    file.seek(SeekFrom::Start(from))?;
    let mut bytes = Vec::new();
    file.take(BYTES_READ).read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(match text.split_once('\n') {
        Some((_, whole_lines)) if from > 0 => whole_lines.to_owned(),
        _ => text.into_owned(),
    })
}

fn log_panics(writer: Arc<WriterGuard>) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("no message");
        let location = info.location().map(ToString::to_string).unwrap_or_default();
        let backtrace = Backtrace::force_capture();
        tracing::error!(message, location, "panicked\n{backtrace}");
        previous(info);
        // A panic of the main thread ends the process, and the waiting lines with it.
        if std::thread::current().name() == Some("main") {
            writer.stop();
        }
    }));
}

#[derive(Clone)]
struct RedactingWriter {
    writer: NonBlocking,
    redactor: Arc<Redactor>,
}

impl Write for RedactingWriter {
    /// Gets one whole formatted event per call.
    fn write(&mut self, event: &[u8]) -> io::Result<usize> {
        let line = self.redactor.redact(&String::from_utf8_lossy(event));
        self.writer.write_all(line.as_bytes())?;
        Ok(event.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.writer.flush()
    }
}

impl<'a> MakeWriter<'a> for RedactingWriter {
    type Writer = Self;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

#[cfg(test)]
#[path = "logging_test.rs"]
mod logging_test;
