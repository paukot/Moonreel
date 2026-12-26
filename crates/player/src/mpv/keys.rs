// SPDX-License-Identifier: GPL-3.0-or-later

//! Keys of Moonreel in mpv's window, and the user's own ones back afterwards.
//!
//! mpv has input sections for this, but its manual calls them deprecated for anybody but
//! itself. `keybind` is supported and cannot be undone, so the command a key had before is
//! looked up first and bound to it again at the end.

use serde_json::{Value, json};

use super::client::{AskError, Client};
use super::follower::SENDER;

/// A key that is Moonreel's for now.
pub struct Binding {
    key: String,
    /// What it did before.
    before: String,
}

impl Binding {
    /// Makes `key` send `message`. None when mpv does not know the key.
    pub async fn new(client: &Client, key: &str, message: &str) -> Option<Self> {
        match Self::try_new(client, key, message).await {
            Ok(binding) => Some(binding),
            Err(error) => {
                tracing::warn!(%error, key, "a key in mpv's window could not be set");
                None
            }
        }
    }

    async fn try_new(client: &Client, key: &str, message: &str) -> Result<Self, AskError> {
        let command = format!("script-message {SENDER} {message}");
        let before = client.get("input-bindings").await?;
        client.ask(json!(["keybind", key, command])).await?;
        // mpv has its own spelling: "Shift+n" is "N". The new binding shows it.
        let after = client.get("input-bindings").await?;
        let is_ours = |binding: &&Value| binding["cmd"] == command.as_str();
        let name = bindings(&after).find(is_ours).map(|ours| &ours["key"]);
        Ok(Self {
            key: key.into(),
            before: name
                .and_then(|name| command_of(&before, name))
                .unwrap_or("ignore")
                .into(),
        })
    }

    /// The key, by the name it was asked for.
    pub fn name(&self) -> &str {
        &self.key
    }

    pub async fn give_back(self, client: &Client) {
        let undo = json!(["keybind", self.key, self.before]);
        if let Err(error) = client.ask(undo).await {
            tracing::debug!(%error, "a key in mpv's window was not given back");
        }
    }
}

fn bindings(list: &Value) -> impl Iterator<Item = &Value> {
    list.as_array().into_iter().flatten()
}

/// The command in force: of several, the one with the highest priority. Below zero it is off.
fn command_of<'a>(list: &'a Value, key: &Value) -> Option<&'a str> {
    let priority = |binding: &Value| binding["priority"].as_i64().unwrap_or(-1);
    bindings(list)
        .filter(|binding| binding["key"] == *key && priority(binding) >= 0)
        .max_by_key(|binding| priority(binding))?["cmd"]
        .as_str()
}
