// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { installMocks } from '../api/mocks';
import { catalogFixture } from '../api/mocks/catalog';
import { openApp } from '../test/app';

afterEach(() => clearMocks());

it.each([
  ['/schedule', 'Schedule'],
  ['/watch', 'Player'],
])('focuses the heading on the way from %s, also where it comes later', async (from, name) => {
  let answer = () => {};
  // A show's page has no heading until its name is known.
  installMocks({
    catalog_show: () => new Promise((resolve) => (answer = () => resolve(catalogFixture({ anilist: 1 })))),
  });
  const router = openApp(from);
  await screen.findByRole('heading', { level: 1, name });

  await act(() => router.navigate('/show/1'));
  expect(screen.queryByRole('heading', { level: 1 })).toBeNull();
  await act(async () => answer());

  const shown = await screen.findByRole('heading', { level: 1, name: 'The Lantern Keeper' });
  await waitFor(() => expect(document.activeElement).toBe(shown));
});
