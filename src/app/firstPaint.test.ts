// SPDX-License-Identifier: GPL-3.0-or-later
import { renderHook } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
// What the host runs in the window before the page's own scripts.
import source from '../../src-tauri/src/first_paint.js?raw';
import { useAppearance } from './useAppearance';

afterEach(() => {
  vi.restoreAllMocks();
  window.sessionStorage.clear();
  delete document.documentElement.dataset.theme;
  delete document.documentElement.dataset.motion;
  document.documentElement.style.fontSize = '';
});

const paint = (set: { theme: string; motion: string; textScale: number }) =>
  // As the host puts it together (`src-tauri/src/appearance.rs`).
  // eslint-disable-next-line @typescript-eslint/no-implied-eval
  (new Function(`${source}\nfirstPaint(${JSON.stringify(set)});`) as () => void)();

const root = () => {
  const { dataset, style } = document.documentElement;
  return [dataset.theme, dataset.motion, style.fontSize];
};

it.each([false, true])('paints the stored look, on a system that prefers light: %s', (light) => {
  vi.spyOn(window, 'matchMedia').mockImplementation(
    (media) => ({ media, matches: light }) as unknown as MediaQueryList,
  );

  paint({ theme: 'light', motion: 'on', textScale: 130 });
  expect(root()).toEqual(['light', 'reduced', '130%']);

  paint({ theme: 'system', motion: 'system', textScale: 100 });
  expect(root()).toEqual(light ? ['light', 'reduced', ''] : ['dark', 'full', '']);

  paint({ theme: 'dark', motion: 'off', textScale: 90 });
  expect(root()).toEqual(['dark', 'full', '90%']);
});

it('paints after a reload what the page applied last, not what the app started with', () => {
  renderHook(() => useAppearance('light', 'on', 130)).unmount();
  // A new document has none of it.
  delete document.documentElement.dataset.theme;
  delete document.documentElement.dataset.motion;
  document.documentElement.style.fontSize = '';

  paint({ theme: 'dark', motion: 'off', textScale: 100 });

  expect(root()).toEqual(['light', 'reduced', '130%']);
});
