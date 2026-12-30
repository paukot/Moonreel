// SPDX-License-Identifier: GPL-3.0-or-later
// The arrow keys, which move the focus as a controller does wherever the focused control has no use
// of its own for them (docs/14, Spatial navigation).
import { useEffect } from 'react';
import { isTextField, keyIsTaken, layerIsOpen } from '../app/useShortcuts';
import { PadKey, useInputModeStore } from './inputMode';
import { moveSpatialFocus, type Direction } from './spatial';

/** Returns whether something took it. */
export const sendKey = (key: string) => !(document.activeElement ?? document.body).dispatchEvent(new PadKey(key));

const ARROWS: ReadonlyMap<string, Direction> = new Map([
  ['ArrowUp', 'up'],
  ['ArrowDown', 'down'],
  ['ArrowLeft', 'left'],
  ['ArrowRight', 'right'],
]);
const KEYS: Record<Direction, string> = { up: 'ArrowUp', down: 'ArrowDown', left: 'ArrowLeft', right: 'ArrowRight' };

/** Fields in which Up and Down change the value. */
const STEPPED = new Set(['number', 'date', 'month', 'week', 'time', 'datetime-local', 'range']);

/** Whether the control needs the key, though it says nothing of having taken it. */
function keepsArrow(target: EventTarget | null, direction: Direction): boolean {
  if (target instanceof HTMLInputElement && STEPPED.has(target.type)) return true;
  if (!isTextField(target)) return false;
  // In a field of one line, Up and Down lead nowhere.
  return !(target instanceof HTMLInputElement) || direction === 'left' || direction === 'right';
}

/** A direction of the controller: for the focused control where it lives by the arrows, else a move. */
export function press(direction: Direction, repeat: boolean): void {
  const active = document.activeElement;
  const listed = active?.closest('[role="menu"], [role="listbox"]');
  const slides =
    active?.matches('input[type="range"], [role="slider"]') && (direction === 'left' || direction === 'right');
  if ((listed || slides) && sendKey(KEYS[direction])) return;
  moveSpatialFocus(direction, { repeat });
}

export function useArrowKeys(): void {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const direction = ARROWS.get(event.key);
      if (!direction || event instanceof PadKey || keyIsTaken(event)) return;
      if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
      if (keepsArrow(event.target, direction)) return;
      // On the watch screen they seek and turn the sound up and down.
      if (useInputModeStore.getState().player !== 'none' && !layerIsOpen()) return;
      event.preventDefault();
      moveSpatialFocus(direction, { repeat: event.repeat });
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);
}
