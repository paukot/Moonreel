// SPDX-License-Identifier: GPL-3.0-or-later
// Back, the screens and quitting (docs/14-i18n-and-accessibility.md, Keyboard shortcuts). Layers
// come first: they close themselves on Escape and keep the event, and while a dialog or a
// menu is open nothing here acts on the screen under it. In the first-run setup only quitting
// and full screen do anything, and Back, which is the step's own.
import { useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import { useLocation, useNavigate } from 'react-router';
import { commands } from '../api/commands';
import { toggleFullscreen } from '../api/window';
import { settingsWritten } from './queries';
import { onRail } from './rail';
import { focusSearch } from './search';
import { SETUP_PAGE } from './SetupGate';

const NOT_TEXT = new Set(['button', 'checkbox', 'radio', 'range', 'reset', 'submit']);

function isTextField(target: EventTarget | null): target is HTMLElement {
  if (target instanceof HTMLInputElement) return !NOT_TEXT.has(target.type);
  return target instanceof HTMLTextAreaElement || (target instanceof HTMLElement && target.isContentEditable);
}

/** The mouse's back and forward buttons. */
const HISTORY_BUTTONS = new Map([
  [3, -1],
  [4, 1],
]);

/** With Alt. */
const HISTORY_KEYS = new Map([
  ['ArrowLeft', -1],
  ['ArrowRight', 1],
]);

/**
 * The number of the key pressed, by where it is: many layouts write something else there. The
 * keypad counts while it writes numbers, and moves the caret otherwise.
 */
const digit = ({ code, key }: KeyboardEvent) =>
  /^Digit[1-9]$/.test(code) || code === `Numpad${key}` ? code.slice(-1) : undefined;

/** The screens of Ctrl and a number: those of the rail in docs/02. */
const NUMBERED = new Map([
  ['1', '/'],
  ['2', '/search'],
  ['3', '/watchlist'],
  // The queue itself: its own address takes its own place when it is open already.
  ['4', '/downloads/queue'],
  ['5', '/history'],
]);

/**
 * Whether a key is spoken for already: handled by what has the focus, or part of the text an
 * input method composes, where no shortcut acts (docs/14).
 */
export const keyIsTaken = (event: KeyboardEvent) => event.defaultPrevented || event.isComposing;

// Toasts are dialogs too, but they are never marked open and block nothing.
export const layerIsOpen = () =>
  document.querySelector(':is([role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"])[data-open]') !==
  null;

/** Back, for the topmost layer: the Escape it closes on, so that a busy one stays. */
const dismissTopLayer = () =>
  (document.activeElement ?? document.body).dispatchEvent(
    new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }),
  );

export function useShortcuts(): void {
  const navigate = useNavigate();
  const client = useQueryClient();
  const { pathname, search } = useLocation();

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      // While an input method composes, the keys are its own: Escape cancels its text.
      if (keyIsTaken(event)) return;
      const command = event.ctrlKey || event.metaKey;
      const typing = isTextField(event.target);
      // Wherever the focus is, also under a dialog.
      if (command && !event.altKey && !event.shiftKey && event.key.toLowerCase() === 'q') {
        event.preventDefault();
        // What is typed is written when its field or its list is left, so what has the focus is
        // left, a button beside a field too. The write is sent a moment later, and has to be done
        // before the app ends.
        if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
        // The answer may never come.
        void settingsWritten(client)
          .then(() => commands.app_quit())
          .catch(() => undefined);
        return;
      }
      if (event.key === 'F11' && !command && !event.altKey && !event.shiftKey) {
        event.preventDefault();
        void toggleFullscreen().catch((error: unknown) =>
          commands.app_log('warn', `full screen: ${String(error)}`).catch(() => undefined),
        );
        return;
      }
      // In a text field, Alt (Option) and the arrows move the caret.
      const step = event.altKey && !typing ? HISTORY_KEYS.get(event.key) : undefined;
      // Nothing leads out of the setup. Back is the Escape that its step hears.
      if (pathname === SETUP_PAGE) {
        if (step !== undefined) event.preventDefault();
        if (step === -1) dismissTopLayer();
        return;
      }
      // Caps Lock makes the key a capital.
      const searchKey =
        !event.altKey &&
        ((command && !event.shiftKey && event.key.toLowerCase() === 'k') || (!command && !typing && event.key === '/'));

      const screen = command && !event.altKey && !event.shiftKey ? NUMBERED.get(digit(event) ?? '') : undefined;

      if (step !== undefined) {
        // A browser would move through its history a second time.
        event.preventDefault();
        if (!layerIsOpen()) void navigate(step);
        else if (step === -1) dismissTopLayer();
      } else if (layerIsOpen()) {
        return;
      } else if (command && !event.altKey && !event.shiftKey && event.key === ',') {
        event.preventDefault();
        if (!pathname.startsWith('/settings/')) void navigate('/settings');
      } else if (searchKey) {
        if (focusSearch()) event.preventDefault();
      } else if (screen !== undefined) {
        event.preventDefault();
        // The screen that is open already takes its own place, or Back would seem dead.
        void navigate(screen, { replace: pathname === screen && !search });
      } else if (event.key === 'Escape') {
        event.preventDefault();
        if (typing) event.target.blur();
        else if (onRail(pathname)) {
          document.querySelector<HTMLElement>('nav a[aria-current="page"]')?.focus();
        } else void navigate(-1);
      }
    };
    // Read on the way down too: the press itself may close a menu.
    let pressedOverLayer = false;
    const onMouse = (event: MouseEvent) => {
      const step = HISTORY_BUTTONS.get(event.button);
      if (step === undefined) return;
      event.preventDefault();
      if (pathname === SETUP_PAGE) {
        if (step === -1 && event.type === 'mouseup') dismissTopLayer();
        return;
      }
      const layered = layerIsOpen();
      if (event.type === 'mousedown') pressedOverLayer = layered;
      else if (layered) {
        if (step === -1) dismissTopLayer();
      } else if (!pressedOverLayer) void navigate(step);
    };

    const events = new AbortController();
    const options = { signal: events.signal };
    window.addEventListener('keydown', onKey, options);
    // Before the layers' own listeners.
    window.addEventListener('mousedown', onMouse, { ...options, capture: true });
    window.addEventListener('mouseup', onMouse, { ...options, capture: true });
    return () => events.abort();
  }, [client, navigate, pathname, search]);
}
