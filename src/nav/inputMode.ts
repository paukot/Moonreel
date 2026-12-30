// SPDX-License-Identifier: GPL-3.0-or-later
// Which input is in use, as `data-input` on the root element (docs/14, Input modes). The
// page tells pointer from keyboard; `controller` is set by gamepad events, `ui.controller_mode = on`,
// or SteamOS Gaming Mode.
import { create } from 'zustand';
import type { GamepadMake } from '../api/bindings/GamepadMake';

export type InputMode = 'pointer' | 'keyboard' | 'controller';

/**
 * What a controller does on the watch screen: steer the player, or move among the controls and what
 * is beside the picture.
 */
export type PlayerInput = 'none' | 'steers' | 'browses';

interface InputModeState {
  mode: InputMode;
  pinnedController: boolean;
  hintBarVisible: boolean;
  oskTarget: HTMLInputElement | HTMLTextAreaElement | null;
  /** Of the controller used last. Nothing before one was. */
  make: GamepadMake | null;
  player: PlayerInput;
  setMode: (mode: InputMode, root?: HTMLElement) => void;
  setPinnedController: (pinned: boolean, root?: HTMLElement) => void;
  toggleHintBar: () => void;
  openOsk: (target: HTMLInputElement | HTMLTextAreaElement) => void;
  closeOsk: () => void;
}

export const useInputModeStore = create<InputModeState>((set, get) => ({
  mode: 'pointer',
  pinnedController: false,
  hintBarVisible: true,
  oskTarget: null,
  make: null,
  player: 'none',
  setMode: (mode, root = document.documentElement) => {
    const next: InputMode = get().pinnedController ? 'controller' : mode;
    root.dataset.input = next;
    set({ mode: next });
  },
  setPinnedController: (pinned, root = document.documentElement) => {
    if (pinned) {
      root.dataset.input = 'controller';
      set({ pinnedController: true, mode: 'controller' });
    } else {
      set({ pinnedController: false });
    }
  },
  toggleHintBar: () => set((state) => ({ hintBarVisible: !state.hintBarVisible })),
  openOsk: (oskTarget) => set({ oskTarget }),
  closeOsk: () => set({ oskTarget: null }),
}));

/**
 * A key that a controller stands for. What has the focus hears it as any other, and it is no sign
 * that the keyboard is in use.
 */
export class PadKey extends KeyboardEvent {
  constructor(key: string) {
    super('keydown', { key, bubbles: true, cancelable: true });
  }
}

/** A pointer that moves less than this was bumped, not used. */
const MOVE_THRESHOLD = 4;

const MODIFIERS = new Set(['Shift', 'Control', 'Alt', 'AltGraph', 'Meta', 'CapsLock']);

/** Returns the function that stops following. */
export function trackInputMode(root: HTMLElement = document.documentElement): () => void {
  // Where the pointer was last seen while it was in use, to measure how far it has moved.
  let rest: { x: number; y: number } | null = null;
  const set = (mode: 'pointer' | 'keyboard') => {
    useInputModeStore.getState().setMode(mode, root);
  };
  set('pointer');

  const onMove = (event: PointerEvent) => {
    const here = { x: event.clientX, y: event.clientY };
    if (root.dataset.input === 'pointer') rest = here;
    else if (!rest) rest = here;
    else if (Math.hypot(here.x - rest.x, here.y - rest.y) > MOVE_THRESHOLD) set('pointer');
  };
  const onDown = () => set('pointer');
  const onKey = (event: KeyboardEvent) => {
    if (!MODIFIERS.has(event.key) && !(event instanceof PadKey)) set('keyboard');
  };

  const events = new AbortController();
  // Captured, so that a component that stops an event does not hide it from here.
  const options = { capture: true, passive: true, signal: events.signal };
  window.addEventListener('pointermove', onMove, options);
  window.addEventListener('pointerdown', onDown, options);
  window.addEventListener('keydown', onKey, options);
  return () => events.abort();
}
