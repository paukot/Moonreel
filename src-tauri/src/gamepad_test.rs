// SPDX-License-Identifier: GPL-3.0-or-later

use std::time::{Duration, Instant};

use gilrs::{Axis, Button};

use super::{
    REPEAT_INITIAL, REPEAT_INTERVAL, RepeatTracker, axis_direction, is_steam_gaming_mode_from,
    make_of, map_button,
};
use crate::events::{GamepadAction, GamepadMake};

#[test]
fn detects_steam_gaming_mode_env_vars() {
    assert!(!is_steam_gaming_mode_from(|_| None));
    assert!(is_steam_gaming_mode_from(
        |k| (k == "SteamDeck").then(|| "1".into())
    ));
    assert!(is_steam_gaming_mode_from(
        |k| (k == "SteamGamepadUI").then(|| "1".into())
    ));
    assert!(!is_steam_gaming_mode_from(
        |k| (k == "SteamDeck").then(|| "0".into())
    ));
}

#[test]
fn maps_xbox_layout_buttons() {
    assert_eq!(map_button(Button::South), Some(GamepadAction::A));
    assert_eq!(map_button(Button::East), Some(GamepadAction::B));
    assert_eq!(map_button(Button::West), Some(GamepadAction::X));
    assert_eq!(map_button(Button::North), Some(GamepadAction::Y));
    assert_eq!(map_button(Button::DPadUp), Some(GamepadAction::Up));
    assert_eq!(map_button(Button::LeftTrigger), Some(GamepadAction::Lb));
    assert_eq!(map_button(Button::RightTrigger2), Some(GamepadAction::Rt));
    assert_eq!(
        map_button(Button::LeftThumb),
        Some(GamepadAction::LeftStickClick)
    );
    assert_eq!(map_button(Button::Unknown), None);
}

#[test]
fn applies_stick_dead_zone() {
    assert_eq!(axis_direction(Axis::LeftStickX, 0.49).0, None);
    assert_eq!(
        axis_direction(Axis::LeftStickX, 0.5).0,
        Some(GamepadAction::Right)
    );
    assert_eq!(
        axis_direction(Axis::LeftStickX, -0.6).0,
        Some(GamepadAction::Left)
    );
    assert_eq!(
        axis_direction(Axis::LeftStickY, 0.7).0,
        Some(GamepadAction::Up)
    );
    assert_eq!(
        axis_direction(Axis::LeftStickY, -0.7).0,
        Some(GamepadAction::Down)
    );
    assert_eq!(
        axis_direction(Axis::RightStickY, 0.8).0,
        Some(GamepadAction::ScrollUp)
    );
    assert_eq!(
        axis_direction(Axis::RightStickY, -0.8).0,
        Some(GamepadAction::ScrollDown)
    );
}

#[test]
fn repeats_held_directions_after_initial_delay() {
    let mut tracker = RepeatTracker::default();
    let t0 = Instant::now();
    tracker.press(GamepadAction::Down, t0);
    // Face buttons do not repeat.
    tracker.press(GamepadAction::A, t0);

    assert!(tracker.due(t0 + Duration::from_millis(399)).is_empty());
    assert_eq!(tracker.due(t0 + REPEAT_INITIAL), vec![GamepadAction::Down]);
    assert!(
        tracker
            .due(t0 + REPEAT_INITIAL + Duration::from_millis(109))
            .is_empty()
    );
    assert_eq!(
        tracker.due(t0 + REPEAT_INITIAL + REPEAT_INTERVAL),
        vec![GamepadAction::Down]
    );

    tracker.release(GamepadAction::Down);
    assert!(
        tracker
            .due(t0 + REPEAT_INITIAL + REPEAT_INTERVAL * 2)
            .is_empty()
    );
}

#[test]
fn names_the_make_by_the_vendor() {
    assert_eq!(make_of(Some(0x054c)), GamepadMake::Playstation);
    assert_eq!(make_of(Some(0x057e)), GamepadMake::Nintendo);
    assert_eq!(make_of(Some(0x28de)), GamepadMake::Steamdeck);
    assert_eq!(make_of(Some(0x045e)), GamepadMake::Xbox);
    assert_eq!(make_of(None), GamepadMake::Xbox);
}
