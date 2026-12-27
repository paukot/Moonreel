// SPDX-License-Identifier: GPL-3.0-or-later

//! Stands in for mpv in tests/mpv_test.rs (docs/15-testing.md, Player). It answers like mpv,
//! writes down what it is told, and the last part of an address says what the file does.

#[cfg(unix)]
fn main() -> std::io::Result<()> {
    fake::run()
}

#[cfg(not(unix))]
fn main() {}

#[cfg(unix)]
mod fake {
    use std::fs::{File, OpenOptions};
    use std::io::{self, BufRead, BufReader, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::Path;
    use std::thread::park;

    use serde_json::{Value, json};

    struct Fake {
        stream: UnixStream,
        log: File,
        /// As mpv lists them: key, command, priority.
        bindings: Vec<(String, String, i64)>,
        window: Value,
        entry: i64,
        plays: bool,
        /// Has the option `reset-on-next-file`.
        resets: bool,
        /// With that option, the requests until a stopped file has really ended.
        ending: u8,
        /// An answer that has to wait until another one went first.
        held: Option<Value>,
        has_held: bool,
    }

    pub fn run() -> io::Result<()> {
        let args: Vec<_> = std::env::args().skip(1).collect();
        if args == ["--version"] {
            return writeln!(io::stdout(), "mpv v0.42.0 (fake)");
        }
        // After one dash mpv takes the next argument, and after two it misses the value.
        if args.iter().any(|arg| arg == "-vo" || arg == "--vo") {
            return Ok(());
        }
        let mode = std::env::var("FAKE_MPV").unwrap_or_default();
        if mode == "ends at once" {
            return Ok(());
        }
        let path = std::env::var_os("FAKE_MPV_LOG").unwrap_or_default();
        let mut log = OpenOptions::new().create(true).append(true).open(&path)?;
        // Held until the end of the process, which a test can see.
        log.lock_shared()?;
        let socket = args
            .iter()
            .rev()
            .find_map(|arg| arg.strip_prefix("--input-ipc-server="))
            .unwrap_or_default();
        let others = args.iter();
        let others: Vec<_> = others
            .filter(|arg| socket.is_empty() || !arg.ends_with(socket))
            .collect();
        writeln!(log, "started {}", json!(others))?;
        if mode == "no socket" {
            // A test that asks whether this one still runs makes a pipe `go` beside the log.
            if let Ok(go) = File::open(Path::new(&path).with_file_name("go")) {
                BufReader::new(go).read_line(&mut String::new())?;
                writeln!(log, "still")?;
            }
            loop {
                park();
            }
        }
        let (stream, _) = UnixListener::bind(socket)?.accept()?;
        let lines = BufReader::new(stream.try_clone()?).lines();
        let binding = |key: &str, command: &str, priority| (key.into(), command.into(), priority);
        let mut fake = Fake {
            stream,
            log,
            bindings: vec![
                binding("N", "a default", 0),
                binding("N", "show-text \"the user's own\"", 5),
                binding("N", "switched off", -5),
            ],
            window: json!("immediate"),
            entry: 0,
            plays: false,
            resets: mode == "resets",
            ending: 0,
            held: None,
            has_held: false,
        };
        for line in lines {
            fake.on_request(&serde_json::from_str(&line?)?)?;
        }
        Ok(())
    }

    impl Fake {
        fn send(&mut self, message: &Value) -> io::Result<()> {
            writeln!(self.stream, "{message}")
        }

        fn answer(&mut self, request: &Value, data: &Value) -> io::Result<()> {
            let id = &request["request_id"];
            let answer = json!({ "request_id": id, "error": "success", "data": data });
            // The first text of a countdown, which lasts 1500 ms.
            let is_countdown =
                request["command"][0] == "show-text" && request["command"][2] == 1500;
            if is_countdown && !std::mem::replace(&mut self.has_held, true) {
                self.held = Some(answer);
                return Ok(());
            }
            // To a request that nobody made.
            self.send(&json!({ "request_id": 123_456, "error": "success" }))?;
            self.send(&answer)?;
            match self.held.take() {
                Some(held) => self.send(&held),
                None => Ok(()),
            }
        }

        fn on_request(&mut self, request: &Value) -> io::Result<()> {
            let command = &request["command"];
            if self.ending > 0 {
                self.ending -= 1;
                if self.ending == 0 {
                    writeln!(self.log, "options undone")?;
                    self.window = json!("immediate");
                }
            }
            writeln!(self.log, "{command}")?;
            let word = |place: usize| command[place].as_str().unwrap_or_default();
            if command["name"] == "loadfile" {
                let entry = self.entry + 1;
                self.answer(request, &json!({ "playlist_entry_id": entry }))?;
                return self.load(command["url"].as_str().unwrap_or_default());
            }
            let data = match (word(0), word(1)) {
                ("get_property", "input-bindings") => self
                    .bindings
                    .iter()
                    .map(|(key, cmd, priority)| json!({"key": key, "cmd": cmd, "priority": priority}))
                    .collect(),
                ("get_property", "reset-on-next-file") if self.resets => json!(["all"]),
                ("get_property", "reset-on-next-file") => json!([]),
                // True from the `stop` on, before the options are undone.
                ("get_property", "idle-active") => json!(!self.plays),
                ("get_property", "path") if !self.plays && self.ending == 0 => {
                    let id = &request["request_id"];
                    return self.send(&json!({ "request_id": id, "error": "property unavailable" }));
                }
                ("get_property", "vo-configured") => {
                    json!(self.ending > 0 || self.window != json!(false))
                }
                ("get_property", name) => json!(format!("the user's {name}")),
                ("set_property", "force-window") => {
                    self.window = command[2].clone();
                    Value::Null
                }
                ("set_property", "sub-scale") => {
                    let id = &request["request_id"];
                    return self.send(&json!({ "request_id": id, "error": "unsupported format" }));
                }
                // Stands for a name that mpv does not know.
                ("keybind", "Tabulator") => {
                    let id = &request["request_id"];
                    return self.send(&json!({ "request_id": id, "error": "invalid parameter" }));
                }
                ("keybind", key) => {
                    let key = if key == "Shift+n" { "N" } else { key };
                    self.bindings
                        .retain(|(known, _, priority)| known != key || *priority < 5);
                    self.bindings.push((key.into(), word(2).into(), 5));
                    Value::Null
                }
                _ => Value::Null,
            };
            self.answer(request, &data)?;
            match word(0) {
                "quit" => std::process::exit(0),
                "stop" => {
                    if self.plays && self.resets {
                        self.ending = 3;
                    }
                    self.end("stop")
                }
                "seek" => {
                    self.send(&json!({ "event": "seek" }))?;
                    self.property("time-pos", &command[1])?;
                    self.send(&json!({ "event": "playback-restart" }))
                }
                _ => Ok(()),
            }
        }

        fn property(&mut self, name: &str, data: &Value) -> io::Result<()> {
            self.send(&json!({ "event": "property-change", "name": name, "data": data }))
        }

        fn end(&mut self, reason: &str) -> io::Result<()> {
            if !std::mem::take(&mut self.plays) {
                return Ok(());
            }
            let entry = self.entry;
            self.send(&json!({
                "event": "end-file", "reason": reason, "playlist_entry_id": entry,
                "file_error": "loading failed",
            }))?;
            self.property("time-pos", &Value::Null)
        }

        fn load(&mut self, url: &str) -> io::Result<()> {
            // Still in the queue when the next file is asked for.
            self.property("time-pos", &json!(77.0))?;
            self.end("stop")?;
            self.entry += 1;
            self.plays = true;
            let entry = self.entry;
            self.send(&json!({ "event": "start-file", "playlist_entry_id": entry }))?;
            let what = url.rsplit('/').next().unwrap_or_default();
            if what == "fails" {
                return self.end("error");
            }
            if what == "junk" {
                self.stream.write_all(b"{\"event\": \n\xff\xfe\n\n[1]\n")?;
            }
            self.property("duration", &json!(100.0))?;
            self.send(&json!({ "event": "file-loaded" }))?;
            // The jump to the start position.
            self.send(&json!({ "event": "seek" }))?;
            self.property("time-pos", &json!(5.0))?;
            self.send(&json!({ "event": "playback-restart" }))?;
            match what {
                "ends" => self.end("eof"),
                "stops" => self.end("stop"),
                "changes" => {
                    self.property("pause", &json!(true))?;
                    self.property("volume", &json!(130.0))?;
                    self.property("mute", &json!(true))?;
                    self.property("speed", &json!(1.5))?;
                    self.property("sub-visibility", &json!(false))?;
                    self.property("paused-for-cache", &json!(true))?;
                    self.property("demuxer-cache-time", &json!(20.5))
                }
                "keys" => {
                    for args in [
                        ["other", "next"],
                        ["moonreel", "next"],
                        ["moonreel", "skip"],
                        ["moonreel", "cancel-next"],
                    ] {
                        self.send(&json!({ "event": "client-message", "args": args }))?;
                    }
                    Ok(())
                }
                "quits" => {
                    self.end("quit")?;
                    std::process::exit(0)
                }
                "hangs" => loop {
                    park();
                },
                "hangs up" => {
                    self.stream.shutdown(std::net::Shutdown::Both)?;
                    loop {
                        park();
                    }
                }
                _ => Ok(()),
            }
        }
    }
}
