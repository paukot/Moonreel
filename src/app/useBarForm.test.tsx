// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../api/mocks';
import { openApp } from '../test/app';

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
});

/** jsdom has no layout: what the search field is left with in each form, in a bar that has a width. */
function layOut(left: Record<string, number>) {
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockImplementation(function (this: HTMLElement) {
    if (this.dataset.form) return 1000;
    const form = this.closest<HTMLElement>('[data-form]')?.dataset.form;
    return form && this.getAttribute('role') === 'search' ? left[form] : 0;
  });
}

it.each([
  ['full', { full: 300, labels: 400, short: 500, icons: 600 }],
  ['labels', { full: 200, labels: 300, short: 400, icons: 500 }],
  ['short', { full: 0, labels: 100, short: 160, icons: 400 }],
  ['icons', { full: 0, labels: 0, short: 100, icons: 140 }],
])('gives way as far as it has to, here to "%s", and keeps every name', async (form, left) => {
  layOut(left);
  installMocks();
  openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });

  const bar = screen.getByRole('navigation', { name: 'Main' });
  expect(bar.dataset.form).toBe(form);
  for (const name of ['Home', 'My Library', 'Discover', 'Schedule', 'Watchlist', 'History', 'Settings']) {
    expect(within(bar).getByRole('link', { name })).toBeTruthy();
  }
  expect(within(bar).getByRole('link', { name: 'History' }).getAttribute('aria-current')).toBe('page');
});
