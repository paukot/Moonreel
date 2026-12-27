// SPDX-License-Identifier: GPL-3.0-or-later

//! Keeps the computer from suspending while downloads go on (docs/06-downloads.md, Keeping the
//! computer awake). logind holds off every suspend; the desktop portal is asked where there is
//! no logind, as in a sandbox. Nothing here can fail a download.

use std::collections::HashMap;

use tokio::sync::watch;
use zbus::Connection;
use zbus::zvariant::{OwnedFd, OwnedObjectPath, Value};

const NAME: &str = "Moonreel";
const LOGIND: &str = "org.freedesktop.login1";
const PORTAL: &str = "org.freedesktop.portal.Desktop";
/// The portal's flag for suspend. Its flag for idle would keep the screen awake and unlocked.
const SUSPEND: u32 = 4;

/// The computer is held awake until this is let go of, or the app is gone.
pub enum Held {
    /// logind's lock lasts as long as this is open.
    Logind { _lock: OwnedFd },
    Portal {
        bus: Connection,
        request: OwnedObjectPath,
    },
}

impl Held {
    pub async fn release(self) {
        // logind's goes with its descriptor, which is closed here either way.
        if let Self::Portal { bus, request } = self {
            let closed = bus
                .call_method(
                    Some(PORTAL),
                    request,
                    Some("org.freedesktop.portal.Request"),
                    "Close",
                    &(),
                )
                .await;
            if let Err(error) = closed {
                tracing::warn!(%error, "the portal would not let the computer sleep again");
            }
        }
    }
}

async fn ask_logind(bus: &Connection, reason: &str) -> zbus::Result<OwnedFd> {
    let answer = bus
        .call_method(
            Some(LOGIND),
            "/org/freedesktop/login1",
            Some("org.freedesktop.login1.Manager"),
            "Inhibit",
            &("sleep", NAME, reason, "block"),
        )
        .await?;
    answer.body().deserialize()
}

async fn ask_the_portal(bus: &Connection, reason: &str) -> zbus::Result<OwnedObjectPath> {
    let options = HashMap::from([("reason", Value::from(reason))]);
    let answer = bus
        .call_method(
            Some(PORTAL),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.Inhibit"),
            "Inhibit",
            // No window: the lock is the app's, with its window or without.
            &("", SUSPEND, options),
        )
        .await?;
    answer.body().deserialize()
}

/// None where nothing can hold the computer awake.
pub async fn hold(
    system: Option<Connection>,
    session: Option<Connection>,
    reason: &str,
) -> Option<Held> {
    if let Some(bus) = system {
        match ask_logind(&bus, reason).await {
            Ok(lock) => return Some(Held::Logind { _lock: lock }),
            Err(error) => tracing::debug!(%error, "logind does not hold the computer awake"),
        }
    }
    let bus = session?;
    match ask_the_portal(&bus, reason).await {
        Ok(request) => Some(Held::Portal { bus, request }),
        Err(error) => {
            tracing::debug!(%error, "the portal does not hold the computer awake");
            None
        }
    }
}

/// Holds the computer awake while `wanted` says so, until its sender is gone. `buses` gives the
/// system bus and the session bus.
pub async fn keep_awake<F>(
    mut wanted: watch::Receiver<bool>,
    buses: impl Fn() -> F,
    reason: impl Fn() -> String,
) where
    F: Future<Output = (Option<Connection>, Option<Connection>)>,
{
    let mut held: Option<Held> = None;
    loop {
        if *wanted.borrow_and_update() {
            if held.is_none() {
                let (system, session) = buses().await;
                held = hold(system, session, &reason()).await;
                if held.is_none() {
                    tracing::info!("nothing here can keep the computer awake");
                }
            }
        } else if let Some(held) = held.take() {
            held.release().await;
        }
        if wanted.changed().await.is_err() {
            break;
        }
    }
    if let Some(held) = held {
        held.release().await;
    }
}

#[cfg(test)]
#[path = "inhibit_test.rs"]
mod inhibit_test;
