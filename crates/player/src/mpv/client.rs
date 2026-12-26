// SPDX-License-Identifier: GPL-3.0-or-later

//! mpv's JSON protocol (docs/05-player.md, Protocol): one object per line in each direction.
//! Everything goes out as a JSON value, never as a command line, so a title or an address is
//! only ever data.

use std::collections::HashMap;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;
use tokio_util::task::AbortOnDropHandle;

use super::follower::Follower;
use super::transport::Stream;
use crate::port::{PortError, PortEvent, PortEvents};

/// mpv answers at once, unless it hangs.
const ANSWERS: Duration = Duration::from_secs(5);
/// Between the end of the connection and that of mpv, when the user closes it.
const ENDS: Duration = Duration::from_secs(1);

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum AskError {
    /// In mpv's words. They never repeat a value.
    #[error("mpv refused: {0}")]
    Refused(String),
    #[error("mpv cannot be reached")]
    Lost,
}

impl From<AskError> for PortError {
    fn from(error: AskError) -> Self {
        Self(error.to_string())
    }
}

enum Request {
    Ask {
        command: Value,
        /// For `loadfile`: gets the events of the file from here on.
        load: Option<mpsc::UnboundedSender<PortEvent>>,
        answer: oneshot::Sender<Result<Value, AskError>>,
    },
    /// The file is of no interest any more, but its listener is.
    Unload,
    Forget,
}

/// The connection to one mpv. It ends when this is dropped.
pub struct Client {
    requests: mpsc::UnboundedSender<Request>,
    _connection: AbortOnDropHandle<()>,
}

impl Client {
    /// `ended` fires when the process has ended.
    pub fn new(stream: Box<dyn Stream>, ended: CancellationToken) -> Self {
        let (requests, inbox) = mpsc::unbounded_channel();
        let connection = Connection {
            follower: Follower::default(),
            waiting: HashMap::new(),
            last_id: 0,
        };
        Self {
            requests,
            _connection: AbortOnDropHandle::new(tokio::spawn(connection.run(stream, inbox, ended))),
        }
    }

    pub fn is_open(&self) -> bool {
        !self.requests.is_closed()
    }

    /// `command` as mpv's manual has it: a list, or an object with named arguments.
    pub async fn ask(&self, command: Value) -> Result<Value, AskError> {
        self.send(command, None).await
    }

    pub async fn get(&self, property: &str) -> Result<Value, AskError> {
        self.ask(json!(["get_property", property])).await
    }

    pub async fn set(&self, property: &str, value: &Value) -> Result<(), AskError> {
        self.ask(json!(["set_property", property, value])).await?;
        Ok(())
    }

    /// Sends a `loadfile`. Nothing of the file before it is told any more.
    pub async fn load(&self, command: Value) -> Result<PortEvents, AskError> {
        let (sender, events) = mpsc::unbounded_channel();
        self.unload();
        self.send(command, Some(sender)).await?;
        Ok(events)
    }

    pub fn unload(&self) {
        // Refused once the connection has ended, and then nothing is told anyway.
        drop(self.requests.send(Request::Unload));
    }

    /// From here on nobody is told anything.
    pub fn forget(&self) {
        drop(self.requests.send(Request::Forget));
    }

    async fn send(
        &self,
        command: Value,
        load: Option<mpsc::UnboundedSender<PortEvent>>,
    ) -> Result<Value, AskError> {
        let (answer, answered) = oneshot::channel();
        let request = Request::Ask {
            command,
            load,
            answer,
        };
        self.requests.send(request).map_err(|_| AskError::Lost)?;
        match timeout(ANSWERS, answered).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) | Err(_) => Err(AskError::Lost),
        }
    }
}

struct Waiting {
    load: Option<mpsc::UnboundedSender<PortEvent>>,
    answer: oneshot::Sender<Result<Value, AskError>>,
}

struct Connection {
    follower: Follower,
    waiting: HashMap<u64, Waiting>,
    last_id: u64,
}

impl Connection {
    async fn run(
        mut self,
        stream: Box<dyn Stream>,
        mut inbox: mpsc::UnboundedReceiver<Request>,
        ended: CancellationToken,
    ) {
        let (read, mut write) = tokio::io::split(stream);
        // Not as text: a file's own metadata may be no UTF-8.
        let mut lines = BufReader::new(read).split(b'\n');
        loop {
            tokio::select! {
                line = lines.next_segment() => match line {
                    Ok(Some(line)) => self.on_line(&line),
                    Ok(None) | Err(_) => break,
                },
                request = inbox.recv() => {
                    let line = match request {
                        Some(Request::Ask { command, load, answer }) => {
                            self.last_id += 1;
                            self.waiting.insert(self.last_id, Waiting { load, answer });
                            format!("{}\n", json!({ "command": command, "request_id": self.last_id }))
                        }
                        Some(Request::Unload) => {
                            self.follower.unload();
                            continue;
                        }
                        Some(Request::Forget) => {
                            self.follower.forget();
                            continue;
                        }
                        None => return,
                    };
                    if write.write_all(line.as_bytes()).await.is_err() {
                        break;
                    }
                }
            }
        }
        // Whoever waits for an answer, or asks from now on, hears that there is none.
        self.waiting.clear();
        drop(inbox);
        if timeout(ENDS, ended.cancelled()).await.is_err() {
            self.follower.tell(PortEvent::ControlLost);
            ended.cancelled().await;
        }
        self.follower.tell(PortEvent::Closed);
    }

    fn on_line(&mut self, line: &[u8]) {
        let Ok(message) = serde_json::from_str::<Value>(&String::from_utf8_lossy(line)) else {
            tracing::warn!("mpv sent a line that is not JSON");
            return;
        };
        if message.get("event").is_some() {
            return self.follower.on_event(&message);
        }
        let id = message["request_id"].as_u64();
        let Some(waiting) = id.and_then(|id| self.waiting.remove(&id)) else {
            return;
        };
        let result = match message["error"].as_str() {
            Some("success") => Ok(message["data"].clone()),
            other => Err(AskError::Refused(other.unwrap_or("no reason").into())),
        };
        // Here and not where the answer is awaited, so that no event of the file is missed.
        if let (Ok(data), Some(events)) = (&result, waiting.load) {
            self.follower
                .follow(data["playlist_entry_id"].as_i64(), events);
        }
        // Nobody waits for it any more when the load was given up.
        drop(waiting.answer.send(result));
    }
}
