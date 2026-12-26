// SPDX-License-Identifier: GPL-3.0-or-later
// `data-theme` and `data-motion` on the root element (docs/18-design-workflow.md). The only
// place that asks the system; components never do.
import { useEffect } from 'react';
import type { Settings } from '../api/bindings/Settings';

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
): void {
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
