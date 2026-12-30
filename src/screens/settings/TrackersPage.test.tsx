// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { scenario } from '../../api/mocks/scenarios';
import { accountFixture, queueFixture, trackersMock } from '../../api/mocks/trackers';
import { useSignInStore } from '../../features/trackers/signInStore';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => {
  clearMocks();
  useSignInStore.setState(useSignInStore.getInitialState());
});

const answered = (tracker: 'anilist' | 'mal', error: object | null = null) =>
  act(() => emit('moonreel://auth/callback', { tracker, error }));

it('leads on where the client was taken back, and says what MyAnimeList lacks', async () => {
  installMocks(trackersMock({ accounts: [{ ...accountFixture('mal'), status: 'client_revoked' }] }));
  const user = userEvent.setup();
  openApp('/settings/trackers');

  expect(await screen.findByText(/MyAnimeList no longer accepts this client ID/)).toBeTruthy();
  // The way on is open, for this service only.
  expect(await screen.findAllByRole('textbox', { name: 'Client ID' })).toHaveLength(1);
  expect(screen.getByText(/^MyAnimeList lets other apps sync your list/)).toBeTruthy();
  await expectAccessible();

  const [, own] = screen.getAllByRole('button', { name: 'Use my own client ID' });
  await user.click(own!);
  expect(screen.queryByRole('textbox', { name: 'Client ID' })).toBeNull();
});

it('signs in through the browser, shows what a sync would do, and syncs only then', async () => {
  const openExternal = vi.fn(() => null);
  const synced = vi.fn();
  const answers = trackersMock();
  installMocks({
    ...answers,
    app_open_external: openExternal,
    trackers_sync_now: (args: Record<string, unknown>) => {
      synced();
      return answers.trackers_sync_now(args);
    },
  });
  const user = userEvent.setup();
  openApp('/settings/trackers');

  await user.click(await screen.findByRole('button', { name: 'Sign in with AniList' }));
  await waitFor(() => expect(openExternal).toHaveBeenCalledOnce());
  expect(await screen.findByText(/Finish signing in to AniList in your browser/)).toBeTruthy();
  await expectAccessible();

  // What the host does once the browser has come back.
  answers.trackers_finish_login({ tracker: 'anilist' });
  await answered('anilist');

  expect(await screen.findByText('Signed in as LanternWatcher')).toBeTruthy();
  expect(await screen.findAllByText('Signed in to AniList.')).not.toEqual([]);
  const there = (await screen.findByText('Only on AniList')).parentElement!;
  expect(within(there).getByText('212')).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Sync now' })).toBeNull();
  await expectAccessible();

  await user.click(screen.getByRole('button', { name: 'Not now' }));
  expect(await screen.findByText('Nothing is synced until you merge the two lists.')).toBeTruthy();
  expect(synced).not.toHaveBeenCalled();
  await user.click(screen.getByRole('button', { name: 'Compare the lists' }));
  await user.click(await screen.findByRole('button', { name: 'Merge the lists' }));

  expect(await screen.findAllByText(/Synced AniList: 2 pulled, 1 pushed, 0 merged/)).not.toEqual([]);
  expect(synced).toHaveBeenCalledOnce();
  expect(await screen.findByRole('button', { name: 'Sync now' })).toBeTruthy();

  await user.click(screen.getByRole('button', { name: 'Disconnect' }));
  await waitFor(() => expect(screen.queryByText('Signed in as LanternWatcher')).toBeNull());
});

it('takes a token that was copied from the browser', async () => {
  const openExternal = vi.fn((_args: Record<string, unknown>) => null);
  const answers = trackersMock();
  const finish = vi.fn(answers.trackers_finish_login);
  installMocks({ ...answers, app_open_external: openExternal, trackers_finish_login: finish });
  const user = userEvent.setup();
  openApp('/settings/trackers');

  await user.click(await screen.findByRole('button', { name: 'Sign in with AniList' }));
  await user.click(await screen.findByRole('button', { name: 'Copy a token instead' }));
  await waitFor(() => expect(openExternal).toHaveBeenCalledTimes(2));
  await user.type(await screen.findByRole('textbox', { name: 'Token from the page in your browser' }), 'copied');
  await user.click(screen.getByRole('button', { name: 'Complete sign-in' }));

  expect(await screen.findByText('Signed in as LanternWatcher')).toBeTruthy();
  expect(finish).toHaveBeenCalledWith({ tracker: 'anilist', pasted: 'copied' });
});

it('goes on waiting when a link was not the answer, and stops when the user refused', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp('/settings/trackers');
  await user.click(await screen.findByRole('button', { name: 'Sign in with MyAnimeList' }));
  await screen.findByText(/Finish signing in to MyAnimeList/);

  await answered('mal', { code: 'tracker.auth_state_mismatch', retryable: false });
  expect(screen.getByText(/Finish signing in to MyAnimeList/)).toBeTruthy();

  await answered('mal', { code: 'tracker.auth_cancelled', retryable: false });
  expect(await screen.findByRole('button', { name: 'Sign in with MyAnimeList' })).toBeTruthy();
});

it('asks for a client ID of the user where Moonreel has none, and keeps it', async () => {
  const set = vi.fn(() => null);
  installMocks({ ...scenario(['trackers-own-client']).answers, settings_set: set });
  const user = userEvent.setup();
  openApp('/settings/trackers');

  const button = await screen.findByRole('button', { name: 'Sign in with AniList' });
  expect((button as HTMLButtonElement).disabled).toBe(true);
  expect(screen.getByText('moonreel://auth/anilist')).toBeTruthy();
  await expectAccessible();

  await user.type(screen.getAllByRole('textbox', { name: 'Client ID' })[0]!, '12345');
  await user.click(button);

  await screen.findByText(/Finish signing in to AniList/);
  expect(set).toHaveBeenCalledWith({ key: 'trackers.anilist_client_id', value: '12345' });
});

it('offers to sign in anew before a sign-in ends', async () => {
  const day = 24 * 3600;
  const account = { ...accountFixture('anilist'), last_synced_at: 1_700_000_000 };
  const now = Math.floor(Date.now() / 1000);
  installMocks(trackersMock({ accounts: [{ ...account, signed_in_until: now + 3 * day }] }));
  openApp('/settings/trackers');

  expect(await screen.findByText(/^Signed in until /)).toBeTruthy();
  expect(await screen.findByRole('button', { name: 'Sign in with AniList' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Sync now' })).toBeTruthy();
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
    accounts: [{ ...accountFixture('anilist'), last_synced_at: 1_700_000_000 }],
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

it('sets both sides of a conflict beside each other, and keeps the one that is chosen', async () => {
  const resolve = vi.fn(() => null);
  const { answers } = scenario(['trackers-connected']);
  installMocks({ ...answers, trackers_conflict_resolve: resolve });
  openApp('/settings/trackers');
  const user = userEvent.setup();

  const table = await screen.findByRole('table');
  const rows = within(table)
    .getAllByRole('row')
    .map((row) => [...row.children].map((cell) => cell.textContent));
  expect(rows).toEqual([
    ['Field', 'Moonreel', 'AniList'],
    ['Status', 'Completed', 'Rewatching'],
    ['Episodes watched', '24', '6'],
    ['Score', '9 out of 10', '7.5 out of 10'],
    ['Finished', 'Sep 12, 2026', 'Sep 14, 2026'],
    // The notes are not synced, and so are no matter of dispute.
    ['Private', 'No', 'Yes'],
    ['Collections', 'Rainy days', 'None'],
  ]);
  await expectAccessible();

  await user.click(screen.getByRole('button', { name: 'Keep AniList’s' }));
  await waitFor(() => expect(resolve).toHaveBeenCalledWith({ conflictId: 1, choice: 'remote' }));
});

it('names the shows without an entry on a tracker', async () => {
  const { answers } = scenario(['trackers-connected']);
  installMocks(answers);
  openApp('/settings/trackers');

  const missing = await screen.findByRole('region', { name: 'Not on MyAnimeList' });
  expect(
    within(missing)
      .getAllByRole('link')
      .map((link) => link.textContent),
  ).toEqual(['Glass Orchard', 'Low Water']);
  expect(screen.queryByRole('region', { name: 'Not on AniList' })).toBeNull();
});
