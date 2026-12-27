// SPDX-License-Identifier: GPL-3.0-or-later
// `data-theme`, `data-motion` and the text size on the root element
// (docs/18-design-workflow.md). The only place that asks the system; components never do. The
// host sets the same before the page's first script (`src-tauri/src/first_paint.js`).
import { useEffect } from 'react';
import type { Settings } from '../api/bindings/Settings';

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

export function useAppearance(
  theme: Settings['ui.theme'] | undefined,
  motion: Settings['ui.reduce_motion'] | undefined,
  textScale: Settings['ui.text_scale'] | undefined,
): void {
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
    return follow('(prefers-color-scheme: light)', (light) => {
      document.documentElement.dataset.theme = theme === 'system' ? (light ? 'light' : 'dark') : theme;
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
