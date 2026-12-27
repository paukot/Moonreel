// SPDX-License-Identifier: GPL-3.0-or-later
// A file of its own: the words of the screen it goes to must not have been loaded yet, so
// that the screen is not there at the first try. The set-up of the tests loads all of them.
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor } from '@testing-library/react';
import i18next from 'i18next';
import { afterEach, beforeEach, expect, it } from 'vitest';
import { installMocks } from '../api/mocks';
import { openApp } from '../test/app';
import { startI18n } from './i18n';

// Begins anew with those of the shell.
beforeEach(() => startI18n('en'));
afterEach(() => clearMocks());

it.each([
  ['/search', 'Search', '/history', 'History'],
  ['/watch', 'Player', '/watchlist', 'Watchlist'],
])('focuses the heading on the way from %s, also while its words load', async (from, name, to, next) => {
  installMocks();
  const router = openApp(from);
  await screen.findByRole('heading', { level: 1, name });
  expect(i18next.hasLoadedNamespace(next === 'History' ? 'history' : 'library')).toBe(false);

  await act(() => router.navigate(to));

  const shown = await screen.findByRole('heading', { level: 1, name: next });
  await waitFor(() => expect(document.activeElement).toBe(shown));
});
