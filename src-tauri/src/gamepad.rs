// SPDX-License-Identifier: GPL-3.0-or-later

//! Host-side gamepad polling via `gilrs` (docs/14-i18n-and-accessibility.md).
//!
//! Emits [`GAMEPAD_EVENT`] to the WebView when the Moonreel window is focused and controller
//! mode is not `off`. When an external controlled player (`mpv`) has focus and
//! `ui.controller_remote` permits it, translates gamepad input directly to player commands.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use gilrs::{Axis, Button, Event, EventType, Gilrs};
use moonreel_player::{PlayerCommand, PlayerState};
use moonreel_storage::settings::{AutoOnOff, Backend};
use tauri::{AppHandle, Emitter, Manager};

use crate::events::{GAMEPAD_EVENT, GamepadAction, GamepadEvent, GamepadMake};
use crate::state::AppState;

/// Stick dead zone from docs/14-i18n-and-accessibility.md.
pub(crate) const STICK_DEAD_ZONE: f32 = 0.5;
/// Held direction initial repeat delay.
pub(crate) const REPEAT_INITIAL: Duration = Duration::from_millis(400);
/// Held direction steady repeat interval.
pub(crate) const REPEAT_INTERVAL: Duration = Duration::from_millis(110);
/// Poll interval for the dedicated gamepad thread (~60 Hz).
const POLL_INTERVAL: Duration = Duration::from_millis(16);

/// Returns true when Moonreel is running under SteamOS Gaming Mode (`SteamDeck=1` or
/// `SteamGamepadUI=1`).
pub fn is_steam_gaming_mode() -> bool {
    is_steam_gaming_mode_from(|key| std::env::var(key).ok())
}

pub(crate) fn is_steam_gaming_mode_from(mut get: impl FnMut(&str) -> Option<String>) -> bool {
    get("SteamDeck").as_deref() == Some("1") || get("SteamGamepadUI").as_deref() == Some("1")
}

/// By the USB vendor. What is not known has the Xbox names, which most others print too.
pub(crate) fn make_of(vendor: Option<u16>) -> GamepadMake {
    match vendor {
        Some(0x054c) => GamepadMake::Playstation,
        Some(0x057e) => GamepadMake::Nintendo,
        Some(0x28de) => GamepadMake::Steamdeck,
        _ => GamepadMake::Xbox,
    }
}

/// Maps a `gilrs::Button` to a logical [`GamepadAction`].
pub(crate) fn map_button(button: Button) -> Option<GamepadAction> {
    match button {
        Button::DPadUp => Some(GamepadAction::Up),
        Button::DPadDown => Some(GamepadAction::Down),
        Button::DPadLeft => Some(GamepadAction::Left),
        Button::DPadRight => Some(GamepadAction::Right),
        Button::South => Some(GamepadAction::A),
        Button::East => Some(GamepadAction::B),
        Button::West => Some(GamepadAction::X),
        Button::North => Some(GamepadAction::Y),
        Button::LeftTrigger => Some(GamepadAction::Lb),
        Button::RightTrigger => Some(GamepadAction::Rb),
        Button::LeftTrigger2 => Some(GamepadAction::Lt),
        Button::RightTrigger2 => Some(GamepadAction::Rt),
        Button::Start => Some(GamepadAction::Start),
        Button::Select => Some(GamepadAction::Select),
        Button::LeftThumb => Some(GamepadAction::LeftStickClick),
        _ => None,
    }
}

/// Converts a stick axis value into a discrete direction given [`STICK_DEAD_ZONE`].
pub(crate) fn axis_direction(
    axis: Axis,
    value: f32,
) -> (Option<GamepadAction>, [GamepadAction; 2]) {
    let pair = match axis {
        Axis::LeftStickX => [GamepadAction::Left, GamepadAction::Right],
        Axis::LeftStickY => [GamepadAction::Down, GamepadAction::Up],
        Axis::RightStickY => [GamepadAction::ScrollDown, GamepadAction::ScrollUp],
        _ => return (None, [GamepadAction::Left, GamepadAction::Right]),
    };
    let active = if value <= -STICK_DEAD_ZONE {
        Some(pair[0])
    } else if value >= STICK_DEAD_ZONE {
        Some(pair[1])
    } else {
        None
    };
    (active, pair)
}

/// Tracks held repeatable actions (directions, triggers, right-stick scroll) for 400 ms / 110 ms
/// key-repeat cadence.
#[derive(Default)]
pub(crate) struct RepeatTracker {
    held: HashMap<GamepadAction, Instant>,
}

impl RepeatTracker {
    pub(crate) fn is_repeatable(action: GamepadAction) -> bool {
        matches!(
            action,
            GamepadAction::Up
                | GamepadAction::Down
                | GamepadAction::Left
                | GamepadAction::Right
                | GamepadAction::Lt
                | GamepadAction::Rt
                | GamepadAction::ScrollUp
                | GamepadAction::ScrollDown
        )
    }

    pub(crate) fn press(&mut self, action: GamepadAction, now: Instant) {
        if Self::is_repeatable(action) {
            self.held.insert(action, now + REPEAT_INITIAL);
        }
    }

    pub(crate) fn release(&mut self, action: GamepadAction) {
        self.held.remove(&action);
    }

    pub(crate) fn due(&mut self, now: Instant) -> Vec<GamepadAction> {
        let mut fired = Vec::new();
        for (&action, next) in &mut self.held {
            if now >= *next {
                fired.push(action);
                *next = now + REPEAT_INTERVAL;
            }
        }
        fired
    }
}

/// Starts the host gamepad polling thread. If `gilrs` cannot initialise (e.g. headless CI without
/// udev), logs a debug line and returns cleanly.
pub fn start(app: AppHandle) {
    let result = std::thread::Builder::new()
        .name("moonreel-gamepad".into())
        .spawn(move || poll_loop(&app));
    if let Err(error) = result {
        tracing::warn!(%error, "could not start gamepad thread");
    }
}

fn poll_loop(app: &AppHandle) {
    let mut gilrs = match Gilrs::new() {
        Ok(gilrs) => gilrs,
        Err(error) => {
            tracing::debug!(%error, "gamepad input unavailable");
            return;
        }
    };
    let mut repeats = RepeatTracker::default();
    let mut active_axes: HashMap<Axis, GamepadAction> = HashMap::new();

    // Of the controller used last: a held direction repeats without an event of its own.
    let mut make = GamepadMake::Xbox;

    let state = app.state::<crate::state::AppState>();
    loop {
        if state.end().is_ending() {
            return;
        }
        while let Some(Event { id, event, .. }) = gilrs.next_event() {
            let now = Instant::now();
            make = make_of(gilrs.gamepad(id).vendor_id());
            match event {
                EventType::ButtonPressed(button, _) => {
                    if let Some(action) = map_button(button) {
                        repeats.press(action, now);
                        dispatch(
                            app,
                            GamepadEvent {
                                action,
                                make,
                                pressed: true,
                                repeat: false,
                            },
                        );
                    }
                }
                EventType::ButtonReleased(button, _) => {
                    if let Some(action) = map_button(button) {
                        repeats.release(action);
                        dispatch(
                            app,
                            GamepadEvent {
                                action,
                                make,
                                pressed: false,
                                repeat: false,
                            },
                        );
                    }
                }
                EventType::AxisChanged(axis, value, _)
                    if matches!(
                        axis,
                        Axis::LeftStickX | Axis::LeftStickY | Axis::RightStickY
                    ) =>
                {
                    let (next_dir, _) = axis_direction(axis, value);
                    let prev_dir = active_axes.get(&axis).copied();
                    if prev_dir != next_dir {
                        if let Some(prev) = prev_dir {
                            repeats.release(prev);
                            dispatch(
                                app,
                                GamepadEvent {
                                    action: prev,
                                    make,
                                    pressed: false,
                                    repeat: false,
                                },
                            );
                        }
                        if let Some(next) = next_dir {
                            active_axes.insert(axis, next);
                            repeats.press(next, now);
                            dispatch(
                                app,
                                GamepadEvent {
                                    action: next,
                                    make,
                                    pressed: true,
                                    repeat: false,
                                },
                            );
                        } else {
                            active_axes.remove(&axis);
                        }
                    }
                }
                _ => {}
            }
        }

        let now = Instant::now();
        for action in repeats.due(now) {
            dispatch(
                app,
                GamepadEvent {
                    action,
                    make,
                    pressed: true,
                    repeat: true,
                },
            );
        }

        std::thread::sleep(POLL_INTERVAL);
    }
}

fn dispatch(app: &AppHandle, event: GamepadEvent) {
    let state = app.state::<AppState>();
    let settings = state.settings();
    if settings.controller_mode == AutoOnOff::Off {
        return;
    }

    let focused = app
        .get_webview_window("main")
        .and_then(|window| window.is_focused().ok())
        .unwrap_or(false);

    if focused {
        let _ = app.emit(GAMEPAD_EVENT, event);
        return;
    }

    // Controller remote exception (docs/14): when an external controlled player (mpv) has focus
    // and controller_remote allows it, forward button presses straight to the player.
    if !event.pressed {
        return;
    }
    let remote_allowed = match settings.controller_remote {
        AutoOnOff::On => true,
        AutoOnOff::Off => false,
        AutoOnOff::Auto => is_steam_gaming_mode(),
    };
    if !remote_allowed {
        return;
    }
    let Ok(player) = state.player() else {
        return;
    };
    let Some(snapshot) = player.snapshot() else {
        return;
    };
    if snapshot.state == PlayerState::Idle || snapshot.backend != Backend::Mpv {
        return;
    }

    let seek_small = f64::from(settings.seek_small);
    let seek_large = f64::from(settings.seek_large);
    let cmd = match event.action {
        GamepadAction::A => Some(PlayerCommand::TogglePause),
        GamepadAction::Start => Some(PlayerCommand::Pause),
        GamepadAction::Left => Some(PlayerCommand::SeekBy(-seek_small)),
        GamepadAction::Right => Some(PlayerCommand::SeekBy(seek_small)),
        GamepadAction::Lt => Some(PlayerCommand::SeekBy(-seek_large)),
        GamepadAction::Rt => Some(PlayerCommand::SeekBy(seek_large)),
        GamepadAction::Up => Some(PlayerCommand::SetVolume((snapshot.volume + 5).min(100))),
        GamepadAction::Down => Some(PlayerCommand::SetVolume(snapshot.volume.saturating_sub(5))),
        GamepadAction::LeftStickClick => Some(PlayerCommand::SetMuted(!snapshot.muted)),
        GamepadAction::B => Some(PlayerCommand::Stop),
        _ => None,
    };
    if let Some(cmd) = cmd {
        player.command(cmd);
        if event.action == GamepadAction::B
            && let Some(window) = app.get_webview_window("main")
        {
            let _ = window.set_focus();
        }
    }
}

#[cfg(test)]
#[path = "gamepad_test.rs"]
mod tests;
