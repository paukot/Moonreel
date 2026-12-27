// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { scenario } from '../../api/mocks/scenarios';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => {
  clearMocks();
  vi.useRealTimers();
});

it('shows one list at a time, and Back from a show finds the one that was open', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp('/browse');
  expect(await screen.findByRole('list', { name: 'Airing this season' })).toBeTruthy();

  await user.click(screen.getByRole('tab', { name: 'Trending now' }));
  expect(await screen.findByRole('list', { name: 'Trending now' })).toBeTruthy();
  expect(screen.queryByRole('list', { name: 'Airing this season' })).toBeNull();
  await expectAccessible();

  await user.click(screen.getByRole('button', { name: 'The Lantern Keeper' }));
  await waitFor(() => expect(router.state.location.pathname).toBe('/show/1'));
  await act(() => router.navigate(-1));
  expect(await screen.findByRole('list', { name: 'Trending now' })).toBeTruthy();
});

it('keeps the shape of a whole list while it is read, and says what is waited for', async () => {
  vi.useFakeTimers();
  const { answers } = scenario(['slow']);
  installMocks(answers);
  openApp('/browse');

  await act(() => vi.advanceTimersByTimeAsync(8000));

  expect(screen.getByRole('heading', { level: 1, name: 'Browse' })).toBeTruthy();
  expect(screen.getByText('Asking AniList…')).toBeTruthy();
  vi.useRealTimers();
  await expectAccessible();
});

it('says why a whole list is not there, and offers to ask again', async () => {
  const { answers } = scenario(['listings-fail']);
  installMocks(answers);
  openApp('/browse');

  expect(await screen.findByText('Could not load listings.')).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Retry' })).toBeTruthy();
  expect(screen.queryByRole('list', { name: 'Airing this season' })).toBeNull();
  await expectAccessible();
});
