// SPDX-License-Identifier: GPL-3.0-or-later
// Back and "focus search" (docs/14-i18n-and-accessibility.md, Keyboard shortcuts). Layers
// close themselves on Escape and keep the event, so what arrives here is Back.
import { useEffect } from 'react';
import { useLocation, useNavigate } from 'react-router';
import { RAIL } from './rail';
import { focusSearch } from './search';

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

export function useShortcuts(): void {
  const navigate = useNavigate();
  const { pathname } = useLocation();

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;
      const command = event.ctrlKey || event.metaKey;
      const typing = isTextField(event.target);

      if (!event.altKey && ((command && event.key === 'k') || (!command && !typing && event.key === '/'))) {
        if (focusSearch()) event.preventDefault();
      } else if (event.altKey && (event.key === 'ArrowLeft' || event.key === 'ArrowRight')) {
        // A browser would move through its history a second time.
        event.preventDefault();
        void navigate(event.key === 'ArrowLeft' ? -1 : 1);
      } else if (event.key === 'Escape') {
        event.preventDefault();
        if (typing) event.target.blur();
        else if (RAIL.some((item) => item.path === pathname)) {
          document.querySelector<HTMLElement>('nav a[aria-current="page"]')?.focus();
        } else void navigate(-1);
      }
    };
    const onMouse = (event: MouseEvent) => {
      const step = HISTORY_BUTTONS.get(event.button);
      if (step === undefined) return;
      event.preventDefault();
      if (event.type === 'mouseup') void navigate(step);
    };

    const events = new AbortController();
    const options = { signal: events.signal };
    window.addEventListener('keydown', onKey, options);
    window.addEventListener('mousedown', onMouse, options);
    window.addEventListener('mouseup', onMouse, options);
    return () => events.abort();
  }, [navigate, pathname]);
}
