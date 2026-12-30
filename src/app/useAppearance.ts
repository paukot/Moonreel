// SPDX-License-Identifier: GPL-3.0-or-later
// `data-theme`, `data-motion` and the text size on the root element
// (docs/18-design-workflow.md). The only place that asks the system; components never do. The
// host sets the same before the page's first script (`src-tauri/src/first_paint.js`).
import { useEffect, useRef } from 'react';
import type { Settings } from '../api/bindings/Settings';
import { transition } from './viewTransition';

/** Where `src-tauri/src/first_paint.js` finds the last look after a reload. */
const LAST_LOOK = 'moonreel.look';

/** Calls `apply` with whether the system matches, now and each time that changes. */
function follow(query: string, apply: (matches: boolean) => void): () => void {
  const list = window.matchMedia(query);
  const onChange = () => apply(list.matches);
  onChange();
  list.addEventListener('change', onChange);
  return () => list.removeEventListener('change', onChange);
}

/** Shows a change in a circle that grows from the control that has the focus, which made it. */
function spread(change: () => void): void {
  const { activeElement: control, documentElement: root } = document;
  const box = (control && control !== document.body ? control : root).getBoundingClientRect();
  const [x, y] = [box.left + box.width / 2, box.top + box.height / 2];
  const reach = Math.hypot(Math.max(x, window.innerWidth - x), Math.max(y, window.innerHeight - y));
  root.style.setProperty('--spread-at', `${x}px ${y}px`);
  root.style.setProperty('--spread-reach', `${reach}px`);
  transition('theme', change);
}

export function useAppearance(
  theme: Settings['ui.theme'] | undefined,
  motion: Settings['ui.reduce_motion'] | undefined,
  textScale: Settings['ui.text_scale'] | undefined,
): void {
  const before = useRef<Settings['ui.theme']>(undefined);
  useEffect(() => {
    if (theme === undefined || motion === undefined || textScale === undefined) return;
    window.sessionStorage.setItem(LAST_LOOK, JSON.stringify({ theme, motion, textScale }));
  }, [theme, motion, textScale]);

  useEffect(() => {
    if (textScale === undefined) return;
    // Every size of the theme is in `rem`, which follows the root.
    document.documentElement.style.fontSize = textScale === 100 ? '' : `${textScale}%`;
  }, [textScale]);

  useEffect(() => {
    if (theme === undefined) return;
    // The look the app starts with and a change of the system are there at once.
    let picked = before.current !== undefined && before.current !== theme;
    before.current = theme;
    return follow('(prefers-color-scheme: light)', (light) => {
      const { dataset } = document.documentElement;
      const next = theme === 'system' ? (light ? 'light' : 'dark') : theme;
      const put = () => {
        dataset.theme = next;
      };
      if (picked && dataset.theme !== next) spread(put);
      else put();
      picked = false;
    });
  }, [theme]);

  useEffect(() => {
    if (motion === undefined) return;
    return follow('(prefers-reduced-motion: reduce)', (reduce) => {
      const reduced = motion === 'on' || (motion === 'system' && reduce);
      document.documentElement.dataset.motion = reduced ? 'reduced' : 'full';
    });
  }, [motion]);
}
