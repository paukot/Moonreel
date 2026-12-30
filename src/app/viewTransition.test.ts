// SPDX-License-Identifier: GPL-3.0-or-later
import { afterEach, expect, it, vi } from 'vitest';
import { transition } from './viewTransition';

const root = document.documentElement;

/** jsdom has no view transitions: this one is over when `end` is called. */
function offer() {
  let end = () => {};
  const finished = new Promise<void>((resolve) => (end = resolve));
  const start = vi.fn((change: () => void) => {
    change();
    return { ready: Promise.resolve(), finished } as unknown as ViewTransition;
  });
  Object.assign(document, { startViewTransition: start });
  return { start, end };
}

afterEach(() => {
  Reflect.deleteProperty(document, 'startViewTransition');
  delete root.dataset.motion;
  delete root.dataset.videoActive;
  delete root.dataset.transition;
});

it('says which kind runs until it is over', async () => {
  const { start, end } = offer();
  const change = vi.fn();
  transition('show', change);
  expect(start).toHaveBeenCalledTimes(1);
  expect(change).toHaveBeenCalledTimes(1);
  expect(root.dataset.transition).toBe('show');
  end();
  await vi.waitFor(() => expect(root.dataset.transition).toBeUndefined());
});

it.each([
  ['with reduced motion', { motion: 'reduced' }],
  ['while a video is seen through the page', { videoActive: 'true' }],
])('makes the change at once %s', (_, look) => {
  const { start } = offer();
  Object.assign(root.dataset, look);
  const change = vi.fn();
  transition('show', change);
  expect(start).not.toHaveBeenCalled();
  expect(change).toHaveBeenCalledTimes(1);
});

it('makes the change at once in a web view without transitions', () => {
  const change = vi.fn();
  transition('theme', change);
  expect(change).toHaveBeenCalledTimes(1);
  expect(root.dataset.transition).toBeUndefined();
});
