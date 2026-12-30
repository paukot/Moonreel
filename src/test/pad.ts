// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { act } from '@testing-library/react';
import type { GamepadAction } from '../api/bindings/GamepadAction';
import type { GamepadEvent } from '../api/bindings/GamepadEvent';

/** A button of a controller, as the host tells the page of it. */
export function pressPad(action: GamepadAction, more: Partial<GamepadEvent> = {}): Promise<void> {
  return act(() => emit('moonreel://input/gamepad', { action, make: 'xbox', pressed: true, repeat: false, ...more }));
}
