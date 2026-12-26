// SPDX-License-Identifier: GPL-3.0-or-later

//! Turns what mpv tells about itself into what a session wants to know about its file.
//!
//! mpv puts events in a queue but answers a command at once, so events of the last file can
//! still arrive after the answer to the next `loadfile`. The number of the playlist entry
//! tells the files apart, and a position counts from the start of the entry on.

use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;

use crate::port::PortEvent;

/// The first word of the messages that the keys of Moonreel send.
pub const SENDER: &str = "moonreel";
pub const NEXT: &str = "next";
pub const CANCEL_NEXT: &str = "cancel-next";
pub const SKIP: &str = "skip";

/// The properties this reads.
pub const OBSERVED: [&str; 9] = [
    "time-pos",
    "duration",
    "demuxer-cache-time",
    "paused-for-cache",
    "pause",
    "volume",
    "mute",
    "speed",
    "sub-visibility",
];

#[derive(Default)]
pub struct Follower {
    listener: Option<UnboundedSender<PortEvent>>,
    /// The playlist entry of the file. None while there is none.
    entry: Option<i64>,
    started: bool,
    /// Whether it has shown a picture. What jumps before that is only the start position.
    shown: bool,
    seeking: bool,
    position: f64,
}

impl Follower {
    pub fn follow(&mut self, entry: Option<i64>, listener: UnboundedSender<PortEvent>) {
        *self = Self {
            listener: Some(listener),
            entry,
            ..Self::default()
        };
    }

    pub fn unload(&mut self) {
        *self = Self {
            listener: self.listener.take(),
            ..Self::default()
        };
    }

    pub fn forget(&mut self) {
        *self = Self::default();
    }

    pub fn tell(&self, event: PortEvent) {
        if let Some(listener) = &self.listener {
            // The session may have turned to another file.
            drop(listener.send(event));
        }
    }

    pub fn on_event(&mut self, event: &Value) {
        let entry = event["playlist_entry_id"].as_i64();
        let is_ours = self.entry.is_some() && self.entry == entry;
        match event["event"].as_str().unwrap_or_default() {
            "start-file" if is_ours => self.started = true,
            "end-file" if is_ours => self.on_end(event),
            "file-loaded" if self.started => self.tell(PortEvent::Loaded),
            "seek" if self.started && self.shown => {
                self.seeking = true;
                self.tell(PortEvent::Seeking);
            }
            "playback-restart" if self.started => {
                self.shown = true;
                if std::mem::take(&mut self.seeking) {
                    self.tell(PortEvent::Seeked(self.position));
                }
            }
            "property-change" => {
                let name = event["name"].as_str().unwrap_or_default();
                self.on_property(name, &event["data"]);
            }
            "client-message" if event["args"][0] == SENDER => {
                match event["args"][1].as_str().unwrap_or_default() {
                    NEXT => self.tell(PortEvent::NextPressed),
                    CANCEL_NEXT => self.tell(PortEvent::CancelNextPressed),
                    SKIP => self.tell(PortEvent::SkipPressed),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn on_end(&mut self, event: &Value) {
        self.started = false;
        self.shown = false;
        match event["reason"].as_str().unwrap_or_default() {
            "eof" => self.tell(PortEvent::EndOfFile),
            "error" => {
                let reason = event["file_error"].as_str().unwrap_or("no reason");
                self.tell(PortEvent::Failed(reason.into()));
            }
            // The file was a playlist, and its entries take its place.
            "redirect" => self.entry = event["playlist_insert_id"].as_i64(),
            // The end of mpv itself follows.
            "quit" => {}
            // Not by Moonreel, which has turned away from a file before it stops it.
            _ => self.tell(PortEvent::Closed),
        }
    }

    fn on_property(&mut self, name: &str, data: &Value) {
        // A property has no value while there is no file.
        if let Some(number) = data.as_f64() {
            match name {
                "time-pos" if self.started => {
                    self.position = number;
                    self.tell(PortEvent::Position(number));
                }
                "duration" if self.started => self.tell(PortEvent::Duration(number)),
                "demuxer-cache-time" if self.started => {
                    self.tell(PortEvent::BufferedUntil(number));
                }
                // mpv can go above 100, Moonreel cannot.
                #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                "volume" => self.tell(PortEvent::Volume(number.round().clamp(0.0, 100.0) as u8)),
                "speed" => self.tell(PortEvent::Speed(number)),
                _ => {}
            }
        } else if let Some(is_on) = data.as_bool() {
            match name {
                "paused-for-cache" if self.started => self.tell(PortEvent::Buffering(is_on)),
                "pause" => self.tell(PortEvent::Paused(is_on)),
                "mute" => self.tell(PortEvent::Muted(is_on)),
                "sub-visibility" => self.tell(PortEvent::SubtitlesVisible(is_on)),
                _ => {}
            }
        }
    }
}
