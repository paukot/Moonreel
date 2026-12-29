// SPDX-License-Identifier: GPL-3.0-or-later
//! Puts the player of `crates/player` together from what the host knows, and hands what it
//! tells to the page. The rules are the crate's.

use std::path::PathBuf;
use std::sync::Arc;

use moonreel_player::embedded::{EmbeddedMpv, EmbeddedSettings, VideoSurface};
use moonreel_player::launch_only::{LaunchOnly, LaunchOnlyParts, SETTLES};
use moonreel_player::media_controls::SystemMedia;
use moonreel_player::mpv::{Mpv, MpvParts, MpvSettings};
use moonreel_player::port::PlayerPort;
use moonreel_player::{Player, PlayerEvent, PlayerParts, Progress, ShowExtras};
use moonreel_storage::settings::{Backend, SettingsStore};
use moonreel_storage::{AnicliHistory, Database};
use moonreel_tools::discovery::Discovery;
use moonreel_tools::process::Processes;
use moonreel_tools::users_env::users_env;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc;

use crate::events::{
    LIBRARY_CHANGED_EVENT, LibraryChanged, NEXT_OFFER_EVENT, PLAYER_STATE_EVENT, SKIP_OFFER_EVENT,
    TOAST_EVENT, forward,
};

/// The key of the episode's line in the media controls of the system.
const EPISODE_TEXT: &str = "host.media.episode";

/// What the player tells besides its snapshots.
pub type Events = mpsc::UnboundedReceiver<PlayerEvent>;

pub struct Places {
    pub home: PathBuf,
    /// For the control sockets of players.
    pub sockets: PathBuf,
}

/// The modules that the player stands on.
pub struct Modules {
    pub discovery: Arc<Discovery>,
    pub processes: Processes,
    pub database: Database,
    pub settings: Arc<SettingsStore>,
    pub history: Arc<AnicliHistory>,
    pub extras: Arc<dyn ShowExtras>,
    pub video_surface: Arc<dyn VideoSurface>,
}

pub fn start(modules: Modules, places: Places) -> (Player, Events) {
    let Modules {
        discovery,
        processes,
        database,
        settings,
        history,
        extras,
        video_surface,
    } = modules;
    let for_mpv = settings.clone();
    let for_embedded = settings.clone();
    let for_command = settings.clone();
    let texts = settings.clone();
    let media = Arc::new(SystemMedia::new(move || {
        texts.internal().host_strings.get(EPISODE_TEXT).cloned()
    }));
    let env = users_env(std::env::vars_os());
    let launch_only = Arc::new(LaunchOnlyParts {
        discovery: discovery.clone(),
        processes: processes.clone(),
        env: env.clone(),
        home: places.home.clone(),
        custom_command: Box::new(move || for_command.current().custom_command.clone()),
        settles: SETTLES,
    });
    let embedded = EmbeddedMpv::new(
        video_surface,
        Box::new(move || {
            let current = for_embedded.current();
            EmbeddedSettings {
                load_mpv_conf: current.embedded_load_mpv_conf,
                disabled_reason: current
                    .embedded_disabled_reason
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string),
                hardware_decoding: current.hardware_decoding,
                subtitle_color: current.subtitle_color.clone(),
                subtitle_outline: current.subtitle_outline,
                audio_language: current.audio_language.clone(),
                subtitle_language: current.subtitle_language.clone(),
            }
        }),
    );
    let mpv = Mpv::new(MpvParts {
        discovery,
        processes,
        env,
        home: places.home,
        sockets: places.sockets,
        settings: Box::new(move || MpvSettings::of(&for_mpv)),
    });
    Player::start(PlayerParts {
        ports: ports(embedded, mpv, &launch_only),
        store: Arc::new(Progress {
            database,
            settings,
            history,
        }),
        extras,
        media,
    })
}

/// Embedded libmpv, external mpv, and the players that can only be started.
fn ports(
    embedded: EmbeddedMpv,
    mpv: Mpv,
    launch_only: &Arc<LaunchOnlyParts>,
) -> Vec<Arc<dyn PlayerPort>> {
    let launched = [Backend::Vlc, Backend::Syncplay, Backend::Custom].map(|backend| {
        let port = LaunchOnly::new(backend, launch_only.clone());
        Arc::new(port) as Arc<dyn PlayerPort>
    });
    [
        Arc::new(embedded) as Arc<dyn PlayerPort>,
        Arc::new(mpv) as Arc<dyn PlayerPort>,
    ]
    .into_iter()
    .chain(launched)
    .collect()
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
    tauri::async_runtime::spawn(crate::screensaver::watch(player.snapshots()));
    tauri::async_runtime::spawn(async move {
        while let Some(event) = told.recv().await {
            let _ = match event {
                PlayerEvent::NextOffer(offer) => second.emit(NEXT_OFFER_EVENT, offer),
                PlayerEvent::SkipOffer(segment) => second.emit(SKIP_OFFER_EVENT, segment),
                PlayerEvent::LibraryChanged(anilist_id) => {
                    let push_app = second.clone();
                    tauri::async_runtime::spawn(async move {
                        let state = push_app.state::<crate::state::AppState>();
                        let folders = push_app.state::<crate::folders::Folders>();
                        crate::commands::trackers::push_show_to_connected_trackers(
                            &state, &folders, anilist_id,
                        )
                        .await;
                    });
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
