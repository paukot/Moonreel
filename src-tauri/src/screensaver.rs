// SPDX-License-Identifier: GPL-3.0-or-later

//! Keeps the screen awake while the in-window `embedded` player is playing
//! (docs/05-player.md, Things mpv normally does that the host must do).
//!
//! Uses `org.freedesktop.ScreenSaver` over the session D-Bus. Releases immediately on stop/end
//! and 2 minutes after pause. Fails silently if no session bus or ScreenSaver service is present.

use std::time::Duration;

use moonreel_player::{PlayerSnapshot, PlayerState};
use moonreel_storage::settings::Backend;
use tokio::sync::watch;
use zbus::Connection;

const PAUSE_GRACE: Duration = Duration::from_secs(120);
const SERVICE: &str = "org.freedesktop.ScreenSaver";
const PATH: &str = "/org/freedesktop/ScreenSaver";
const INTERFACE: &str = "org.freedesktop.ScreenSaver";

/// Watches player snapshots and holds a ScreenSaver inhibit cookie while `embedded` is playing.
pub async fn watch(mut snapshots: watch::Receiver<Option<PlayerSnapshot>>) {
    let mut cookie: Option<(Connection, u32)> = None;
    let mut pause_deadline: Option<tokio::time::Instant> = None;

    loop {
        let changed = match pause_deadline {
            Some(deadline) => tokio::select! {
                res = snapshots.changed() => res.is_ok(),
                () = tokio::time::sleep_until(deadline) => {
                    pause_deadline = None;
                    release(&mut cookie).await;
                    continue;
                }
            },
            None => snapshots.changed().await.is_ok(),
        };
        if !changed {
            release(&mut cookie).await;
            break;
        }

        let snap = snapshots.borrow().clone();
        let state = snap
            .filter(|s| s.backend == Backend::Embedded)
            .map(|s| s.state);

        match state {
            Some(PlayerState::Playing | PlayerState::Buffering | PlayerState::Loading) => {
                pause_deadline = None;
                if cookie.is_none() {
                    cookie = acquire().await;
                }
            }
            Some(PlayerState::Paused) => {
                if cookie.is_some() && pause_deadline.is_none() {
                    pause_deadline = Some(tokio::time::Instant::now() + PAUSE_GRACE);
                }
            }
            _ => {
                pause_deadline = None;
                release(&mut cookie).await;
            }
        }
    }
}

async fn acquire() -> Option<(Connection, u32)> {
    let conn = Connection::session().await.ok()?;
    let reply = conn
        .call_method(
            Some(SERVICE),
            PATH,
            Some(INTERFACE),
            "Inhibit",
            &("Moonreel", "Playing video"),
        )
        .await;
    match reply {
        Ok(msg) => msg.body().deserialize::<u32>().ok().map(|c| (conn, c)),
        Err(err) => {
            tracing::debug!(%err, "screensaver inhibit unavailable");
            None
        }
    }
}

async fn release(slot: &mut Option<(Connection, u32)>) {
    let Some((conn, cookie)) = slot.take() else {
        return;
    };
    let _ = conn
        .call_method(
            Some(SERVICE),
            PATH,
            Some(INTERFACE),
            "UnInhibit",
            &(cookie,),
        )
        .await;
}
