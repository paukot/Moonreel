// SPDX-License-Identifier: GPL-3.0-or-later
//! Puts the player of `crates/player` together from what the host knows, and hands what it
//! tells to the page. The rules are the crate's.

use std::path::PathBuf;
use std::sync::Arc;

use moonreel_engine::service::EngineService;
use moonreel_player::mpv::{Mpv, MpvParts, MpvSettings};
use moonreel_player::{Player, PlayerEvent, PlayerParts, Progress};
use moonreel_storage::settings::SettingsStore;
use moonreel_storage::{AnicliHistory, Database};
use moonreel_tools::discovery::Discovery;
use moonreel_tools::process::Processes;
use moonreel_tools::users_env::users_env;
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;

use crate::engine::forward;
use crate::events::{
    LIBRARY_CHANGED_EVENT, LibraryChanged, NEXT_OFFER_EVENT, PLAYER_STATE_EVENT, TOAST_EVENT,
};

/// What the player tells besides its snapshots.
pub type Events = mpsc::UnboundedReceiver<PlayerEvent>;

pub struct Places {
    pub home: PathBuf,
    /// For the control sockets of players.
    pub sockets: PathBuf,
}

pub fn start(
    engine: Arc<EngineService>,
    discovery: Arc<Discovery>,
    processes: Processes,
    database: Database,
    settings: Arc<SettingsStore>,
    history: Arc<AnicliHistory>,
    places: Places,
) -> (Player, Events) {
    let for_mpv = settings.clone();
    let mpv = Mpv::new(MpvParts {
        discovery,
        processes,
        env: users_env(std::env::vars_os()),
        home: places.home,
        sockets: places.sockets,
        settings: Box::new(move || MpvSettings::of(&for_mpv)),
    });
    Player::start(PlayerParts {
        engine,
        ports: vec![Arc::new(mpv)],
        store: Arc::new(Progress {
            database,
            settings,
            history,
        }),
    })
}

/// The events of the player (docs/03-architecture.md, Events).
pub fn forward_events(app: &AppHandle, player: &Player, mut told: Events) {
    let (first, second) = (app.clone(), app.clone());
    // An event that cannot be sent has no page to reach.
    tauri::async_runtime::spawn(forward(player.snapshots(), move |snapshot| {
        if let Some(snapshot) = snapshot {
            let _ = first.emit(PLAYER_STATE_EVENT, snapshot);
        }
    }));
    tauri::async_runtime::spawn(async move {
        while let Some(event) = told.recv().await {
            let _ = match event {
                PlayerEvent::NextOffer(offer) => second.emit(NEXT_OFFER_EVENT, offer),
                PlayerEvent::LibraryChanged(anilist_id) => {
                    let changed = LibraryChanged {
                        anilist_id: Some(anilist_id),
                    };
                    second.emit(LIBRARY_CHANGED_EVENT, changed)
                }
                PlayerEvent::Toast(toast) => second.emit(TOAST_EVENT, toast),
            };
        }
    });
}
