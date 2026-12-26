// SPDX-License-Identifier: GPL-3.0-or-later

//! One log file per day, the newest seven kept, with every line redacted on its way to the
//! file (docs/03-architecture.md, Logging; docs/10-errors-and-recovery.md, Logs).

use std::backtrace::Backtrace;
use std::io::{self, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use moonreel_common::redact::Redactor;
use moonreel_storage::settings::LogLevel;
use tracing::Subscriber;
use tracing::level_filters::LevelFilter;
use tracing_appender::non_blocking::{NonBlocking, WorkerGuard};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::filter::Targets;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::{Layer, Registry, reload};

const FILES_KEPT: usize = 7;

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
            .filename_prefix("moonreel.log")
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
    let own = match level {
        LogLevel::Error => LevelFilter::ERROR,
        LogLevel::Warn => LevelFilter::WARN,
        LogLevel::Info => LevelFilter::INFO,
        LogLevel::Debug => LevelFilter::DEBUG,
    };
    Targets::new()
        .with_default(own.min(LevelFilter::WARN))
        .with_target("moonreel", own)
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
