// SPDX-License-Identifier: GPL-3.0-or-later
import { cleanup } from '@testing-library/react';
import type { FlatNamespace } from 'i18next';
import { afterEach, vi } from 'vitest';
import { useBannerStore } from '../app/bannerStore';
import { useConnectionStore } from '../app/connection';
import { loadWords, startI18n } from '../app/i18n';
import { useBarStore } from '../components/barStore';
import { useRailStore } from '../components/railStore';
import { usePreviewStore } from '../components/ui/previewStore';
import { useListStore } from '../features/library/listStore';
import { useLibraryStore } from '../features/library/store';
import { usePlayerStore } from '../features/player/store';
import { useShowStore } from '../features/show/store';

// The tests of scripts/ run without a page, and have nothing to translate.
if (typeof document !== 'undefined') {
  await startI18n('en');
  // All words, since a component is also drawn without the screen that would load them.
  const files = Object.keys(import.meta.glob(['../locales/en/*.json', '!../locales/en/_notes.json']));
  await loadWords(files.map((file) => file.replace(/^.*\/|\.json$/g, '') as FlatNamespace));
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
  // Nor is anything seen to come into view.
  window.IntersectionObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
  } as unknown as typeof IntersectionObserver;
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
  useBannerStore.setState(useBannerStore.getInitialState(), true);
  useShowStore.setState(useShowStore.getInitialState(), true);
  useConnectionStore.setState(useConnectionStore.getInitialState(), true);
  useBarStore.setState(useBarStore.getInitialState(), true);
  useRailStore.setState(useRailStore.getInitialState(), true);
  usePreviewStore.setState(usePreviewStore.getInitialState(), true);
  useListStore.setState(useListStore.getInitialState(), true);
  useLibraryStore.setState(useLibraryStore.getInitialState(), true);
});
