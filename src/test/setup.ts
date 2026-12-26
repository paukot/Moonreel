// SPDX-License-Identifier: GPL-3.0-or-later
import { cleanup } from '@testing-library/react';
import { afterEach } from 'vitest';
import { startI18n } from '../app/i18n';
import { usePlayerStore } from '../features/player/store';
import { useShowStore } from '../features/show/store';

// The tests of scripts/ run without a page, and have nothing to translate.
if (typeof document !== 'undefined') await startI18n('en');

// jsdom has no media queries. Nothing matches, as on a system left at its defaults.
if (typeof window !== 'undefined') {
  window.matchMedia ??= (media) =>
    ({ media, matches: false, addEventListener: () => {}, removeEventListener: () => {} }) as unknown as MediaQueryList;
  // Nor any layout, so nothing ever changes size.
  window.ResizeObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
}

// Testing Library only unmounts by itself when Vitest exposes its globals.
afterEach(() => {
  cleanup();
  // The stores outlive a rendered app, as they would a screen.
  usePlayerStore.setState(usePlayerStore.getInitialState(), true);
  useShowStore.setState(useShowStore.getInitialState(), true);
});
