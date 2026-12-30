// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { scenario } from '../../api/mocks/scenarios';
import { accountFixture, queueFixture, trackersMock } from '../../api/mocks/trackers';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => clearMocks());

it('connects AniList via token flow, syncs, and disconnects', async () => {
  const openExternal = vi.fn(() => null);
  installMocks({ app_open_external: openExternal });
  const user = userEvent.setup();
  openApp('/settings/trackers');

  expect(await screen.findByRole('heading', { level: 2, name: 'Trackers' })).toBeTruthy();
  await expectAccessible();

  const clientInputs = screen.getAllByRole('textbox', { name: 'Client ID' });
  await user.type(clientInputs[0], '12345');
  await user.click(screen.getByRole('button', { name: 'Sign in with AniList' }));

  await waitFor(() => expect(openExternal).toHaveBeenCalledOnce());
  const tokenInput = await screen.findByRole('textbox', { name: 'Paste access token' });
  await user.type(tokenInput, 'fake-token');
  await user.click(screen.getByRole('button', { name: 'Complete sign-in' }));

  expect(await screen.findByText('Signed in as LanternWatcher')).toBeTruthy();

  await user.click(screen.getByRole('button', { name: 'Sync now' }));
  expect(await screen.findAllByText(/Synced AniList: 2 pulled, 1 pushed, 0 merged/)).not.toEqual([]);

  await user.click(screen.getByRole('button', { name: 'Disconnect' }));
  await waitFor(() => expect(screen.queryByText('Signed in as LanternWatcher')).toBeNull());
});

const sync = (step: object) => act(() => emit('moonreel://trackers/sync', { tracker: 'mal', step }));

it('says what waits, what failed and why, and tries it again', async () => {
  installMocks(scenario(['trackers-connected']).answers);
  const user = userEvent.setup();
  openApp('/settings/trackers');

  expect(await screen.findByText('1 show is waiting to be sent')).toBeTruthy();
  expect(screen.getByText('Last synced 12 minutes ago')).toBeTruthy();
  expect(screen.getByText('2 shows did not sync')).toBeTruthy();
  const refused = screen.getByRole('link', { name: 'The Lantern Keeper' }).closest('li')!;
  expect(within(refused).getByText('MyAnimeList did not accept the change.')).toBeTruthy();
  expect(within(refused).getByText('Not tried again by itself')).toBeTruthy();
  expect(screen.getByText('Next try in 25 minutes')).toBeTruthy();
  await expectAccessible();

  await user.click(screen.getByRole('button', { name: 'Retry' }));
  await waitFor(() => expect(screen.queryByText('2 shows did not sync')).toBeNull());
});

it('follows a sync that the host began, on the page and in the bar', async () => {
  installMocks(scenario(['trackers-connected']).answers);
  openApp('/settings/trackers');
  await screen.findByText('Last synced 9 hours ago');

  await sync({ kind: 'started' });
  expect(screen.getByText('Reading your list…')).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Accounts and settings, a list is syncing' })).toBeTruthy();
  await sync({ kind: 'progress', done: 12, total: 340 });
  expect(screen.getByText('Syncing, 12 of 340 shows')).toBeTruthy();

  await sync({ kind: 'finished', report: null, error: null });
  expect(screen.getByText('Last synced 9 hours ago')).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Accounts and settings' })).toBeTruthy();
});

it('says once why a sync that was asked for failed', async () => {
  const error = { code: 'tracker.network', retryable: true };
  const failing = trackersMock({
    accounts: [accountFixture('anilist')],
    queues: [{ ...queueFixture('anilist'), error }],
  });
  installMocks({
    ...failing,
    trackers_sync_now: () => {
      throw error;
    },
  });
  const user = userEvent.setup();
  openApp('/settings/trackers');

  await user.click(await screen.findByRole('button', { name: 'Sync now' }));

  expect(await screen.findAllByText('Could not reach AniList. Changes will sync later.')).toHaveLength(1);
});
