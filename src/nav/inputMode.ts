// SPDX-License-Identifier: GPL-3.0-or-later
// Which input is in use, as `data-input` on the root element (docs/14, Input modes). The
// page tells pointer from keyboard; `controller` is the host's to say.

/** A pointer that moves less than this was bumped, not used. */
const MOVE_THRESHOLD = 4;

const MODIFIERS = new Set(['Shift', 'Control', 'Alt', 'AltGraph', 'Meta', 'CapsLock']);

/** Returns the function that stops following. */
export function trackInputMode(root: HTMLElement = document.documentElement): () => void {
  // Where the pointer was last seen while it was in use, to measure how far it has moved.
  let rest: { x: number; y: number } | null = null;
  const set = (mode: 'pointer' | 'keyboard') => {
    root.dataset.input = mode;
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
    if (!MODIFIERS.has(event.key)) set('keyboard');
  };

  const events = new AbortController();
  // Captured, so that a component that stops an event does not hide it from here.
  const options = { capture: true, passive: true, signal: events.signal };
  window.addEventListener('pointermove', onMove, options);
  window.addEventListener('pointerdown', onDown, options);
  window.addEventListener('keydown', onKey, options);
  return () => events.abort();
}
