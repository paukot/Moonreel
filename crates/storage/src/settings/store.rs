// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::{Arc, PoisonError, RwLock};

use moonreel_common::time::unix_now;
use serde_json::{Value, json};
use tokio::sync::Mutex;

use super::registry::{
    Access, InternalSettings, KeyInfo, LogLevel, Page, Settings, SettingsDefaults, readable,
};
use crate::{Database, StorageError};

/// The settings table and its typed copy in memory.
#[derive(Debug)]
pub struct SettingsStore {
    database: Database,
    defaults: SettingsDefaults,
    current: RwLock<Values>,
    /// Held over the write to the table and to the copy, so that both see one order.
    changing: Mutex<()>,
}

#[derive(Debug, Clone)]
struct Values {
    settings: Arc<Settings>,
    internal: Arc<InternalSettings>,
}

impl Values {
    fn apply(&mut self, key: &str, value: &Value) -> Result<(), &'static str> {
        if is_in(InternalSettings::KEYS, key) {
            Arc::make_mut(&mut self.internal).apply(key, value)
        } else {
            Arc::make_mut(&mut self.settings).apply(key, value)
        }
    }
}

fn is_in(keys: &[KeyInfo], key: &str) -> bool {
    keys.iter().any(|info| info.key == key)
}

const LOG_LEVEL: &str = "advanced.log_level";
const DEBUG_SINCE: &str = "advanced.debug_since";
/// The level `debug` writes searches and titles into the log, so it ends by itself.
const DEBUG_LASTS: i64 = 24 * 60 * 60;
/// A clock that has been set back by more than this: the stamp says nothing any more.
const CLOCK_SLACK: i64 = 5 * 60;

impl SettingsStore {
    /// Reads the table. A row that is unknown or not valid is left as it is and ignored: it
    /// may belong to another version of Moonreel.
    pub async fn load(
        database: Database,
        defaults: SettingsDefaults,
    ) -> Result<Self, StorageError> {
        let mut values = Values {
            settings: Arc::new(Settings::defaults(&defaults)),
            internal: Arc::new(InternalSettings::defaults(&defaults)),
        };
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, value FROM settings")
            .fetch_all(database.reader())
            .await?;
        for (key, text) in rows {
            let applied = serde_json::from_str(&text)
                .map_err(|_| "the value is not JSON")
                .and_then(|value| values.apply(&key, &readable(&key, value)));
            if let Err(reason) = applied {
                tracing::warn!(key, reason, "stored setting ignored");
            }
        }
        Ok(Self {
            database,
            defaults,
            current: RwLock::new(values),
            changing: Mutex::new(()),
        })
    }

    pub fn current(&self) -> Arc<Settings> {
        self.values().settings
    }

    pub fn internal(&self) -> Arc<InternalSettings> {
        self.values().internal
    }

    /// Changes a setting for the page, which may not name a path or touch what the host
    /// keeps for itself.
    pub async fn set_from_page(&self, key: &str, value: &Value) -> Result<(), StorageError> {
        let access = Settings::KEYS
            .iter()
            .find(|info| info.key == key)
            .map(|info| info.access);
        let refused = match access {
            Some(Access::Page) => None,
            Some(Access::Dialog) if value == "" => None,
            Some(Access::Dialog) => Some("a path is chosen in a dialog"),
            Some(Access::Host | Access::Choice) => Some("only the host changes this"),
            None => Some("there is no such setting"),
        };
        match refused {
            Some(reason) => Err(invalid(key, reason)),
            None => self.set(key, value).await,
        }
    }

    /// Changes any setting, for the host itself.
    pub async fn set(&self, key: &str, value: &Value) -> Result<(), StorageError> {
        let _changing = self.changing.lock().await;
        self.put(key, value).await?;
        if key == LOG_LEVEL && value == "debug" {
            self.put(DEBUG_SINCE, &json!(unix_now())).await?;
        }
        Ok(())
    }

    /// Sets the level `debug` back to `info` once it has lasted a day. True when it did.
    pub async fn end_debug_if_due(&self, now: i64) -> Result<bool, StorageError> {
        let _changing = self.changing.lock().await;
        if self.current().log_level != LogLevel::Debug {
            return Ok(false);
        }
        let due = self
            .internal()
            .debug_since
            .is_none_or(|since| now - since >= DEBUG_LASTS || since - now > CLOCK_SLACK);
        if due {
            self.put(LOG_LEVEL, &json!("info")).await?;
        }
        Ok(due)
    }

    /// One setting, written and taken over. The caller holds `changing`.
    async fn put(&self, key: &str, value: &Value) -> Result<(), StorageError> {
        let mut values = self.values();
        values
            .apply(key, value)
            .map_err(|reason| invalid(key, reason))?;
        sqlx::query(
            "INSERT INTO settings (key, value) VALUES (?, ?)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        )
        .bind(key)
        .bind(value.to_string())
        .execute(self.database.writer()?)
        .await?;
        self.replace(values);
        Ok(())
    }

    /// Puts one page, or every page, back to the defaults. Internal keys, what only the host
    /// changes and rows of other versions stay. A choice with a command of its own goes only
    /// when every page does.
    pub async fn reset(&self, page: Option<Page>) -> Result<(), StorageError> {
        let _changing = self.changing.lock().await;
        let mut values = self.values();
        let defaults = serde_json::to_value(Settings::defaults(&self.defaults))
            .map_err(|_| invalid("*", "the defaults cannot be written"))?;

        let mut transaction = self.database.writer()?.begin().await?;
        for info in Settings::KEYS {
            let stays = match info.access {
                Access::Host => true,
                Access::Choice => page.is_some(),
                Access::Page | Access::Dialog => false,
            };
            if stays || page.is_some() && info.page != page {
                continue;
            }
            sqlx::query("DELETE FROM settings WHERE key = ?")
                .bind(info.key)
                .execute(&mut *transaction)
                .await?;
            values
                .apply(info.key, &defaults[info.key])
                .map_err(|reason| invalid(info.key, reason))?;
        }
        transaction.commit().await?;
        self.replace(values);
        Ok(())
    }

    fn values(&self) -> Values {
        // Values are swapped whole, so a poisoned lock still guards a good one.
        self.current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn replace(&self, values: Values) {
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = values;
    }
}

fn invalid(key: &str, reason: &'static str) -> StorageError {
    StorageError::InvalidSetting {
        key: key.into(),
        reason,
    }
}
