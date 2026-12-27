// SPDX-License-Identifier: GPL-3.0-or-later
import { cleanup } from '@testing-library/react';
import i18next from 'i18next';
import { afterEach, vi } from 'vitest';
import { useConnectionStore } from '../app/connection';
import { startI18n } from '../app/i18n';
import { useRailStore } from '../components/railStore';
import { useHomeStore } from '../features/home/home';
import { useLibraryStore } from '../features/library/store';
import { usePlayerStore } from '../features/player/store';
import { useShowStore } from '../features/show/store';

// The tests of scripts/ run without a page, and have nothing to translate.
if (typeof document !== 'undefined') {
  await startI18n('en');
  // All of the texts, not only those of the shell. A screen whose texts are still to come is held
  // back by React for about 300 ms, which the first test of a file would have to wait out.
  const files = Object.keys(import.meta.glob(['../locales/en/*.json', '!../locales/en/_notes.json']));
  await i18next.loadNamespaces(files.map((file) => file.replace(/^.*\/|\.json$/g, '')));
}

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
  // jsdom asks for a frame of its own when a focused element goes. Asked under fake timers
  // and dropped with them, that frame is never drawn, nor any after it: draw it first. Tests
  // leave real timers to be restored here, since their own hooks run before this one.
  if (vi.isFakeTimers()) vi.advanceTimersByTime(1000 / 60 + 1);
  vi.useRealTimers();
  // The stores outlive a rendered app, as they would a screen.
  usePlayerStore.setState(usePlayerStore.getInitialState(), true);
  useShowStore.setState(useShowStore.getInitialState(), true);
  useConnectionStore.setState(useConnectionStore.getInitialState(), true);
  useHomeStore.setState(useHomeStore.getInitialState(), true);
  useRailStore.setState(useRailStore.getInitialState(), true);
  useLibraryStore.setState(useLibraryStore.getInitialState(), true);
});
