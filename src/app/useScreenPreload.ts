// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect } from 'react';
import { loadScreen, screenAt } from './screens';

/** Loads the screen a link leads to as soon as the pointer or the focus is on the link. */
export function useScreenPreload(): void {
  useEffect(() => {
    const look = ({ target }: Event) => {
      const address = target instanceof Element && target.closest('a[href]')?.getAttribute('href');
      const path = address && /^#?(\/[^?#]*)/.exec(address)?.[1];
      const screen = path && screenAt(path);
      // One that cannot be loaded says so once it is gone to.
      if (screen) loadScreen(screen).catch(() => undefined);
    };
    document.addEventListener('pointerover', look, { passive: true });
    document.addEventListener('focusin', look);
    return () => {
      document.removeEventListener('pointerover', look);
      document.removeEventListener('focusin', look);
    };
  }, []);
}
