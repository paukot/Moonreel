// SPDX-License-Identifier: GPL-3.0-or-later
// What an AniList account adds to the pages, and that nothing of it is there without one.
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import type { Favourite } from '../../api/bindings/Favourite';
import { installMocks, type Answers } from '../../api/mocks';
import { accountFixture, noticesFixture, trackersMock } from '../../api/mocks/trackers';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => clearMocks());

const ACCOUNT = accountFixture('anilist');

function open(path: string, answers: Answers = {}, accounts = [ACCOUNT]) {
  installMocks({ ...trackersMock({ accounts }), ...answers });
  return { router: openApp(path), user: userEvent.setup() };
}
const title = (name: string) => screen.findByRole('heading', { level: 1, name });
const heart = { name: 'Favourite on AniList' };

it('has none of it without an account, and none for one of MyAnimeList', async () => {
  const asked = vi.fn();
  const answers = Object.fromEntries(
    ['trackers_status', 'trackers_favourites', 'trackers_show', 'trackers_notifications', 'trackers_profile'].map(
      (name) => [name, asked],
    ),
  );
  // The start says which accounts there are.
  const { user, router } = open(
    '/show/1?tab=details',
    { ...answers, trackers_status: () => [accountFixture('mal')] },
    [],
  );
  await title('The Lantern Keeper');
  await screen.findByText('Synopsis');
  expect(screen.queryByRole('button', heart)).toBeNull();
  expect(screen.queryByRole('region', { name: 'People you follow' })).toBeNull();

  await user.click(screen.getByRole('button', { name: /^Notifications/ }));
  await screen.findByRole('list', { name: 'Notifications' });
  expect(screen.queryByRole('heading', { name: 'AniList' })).toBeNull();
  await user.keyboard('{Escape}');

  await user.click(screen.getByRole('button', { name: 'Accounts and settings' }));
  await screen.findByRole('menu');
  expect(screen.queryByRole('menuitem', { name: 'Profile' })).toBeNull();
  await user.keyboard('{Escape}');

  await act(() => router.navigate('/settings/general'));
  await screen.findByText('Continue watching');
  expect(screen.queryByText('Recommended for you')).toBeNull();
  expect(asked).not.toHaveBeenCalled();
});

it('asks for no account at the start, which says it already', async () => {
  const accounts = vi.fn();
  installMocks({ ...trackersMock(), trackers_status: accounts }, {}, true, {}, { accounts: [ACCOUNT] });
  openApp('/history');
  const user = userEvent.setup();
  await title('History');
  await user.click(screen.getByRole('button', { name: 'Accounts and settings' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Profile' }));
  await title('LanternWatcher');
  expect(accounts).not.toHaveBeenCalled();
});

it.each([
  ['/show/1', 'The Lantern Keeper', 'show', 1, true],
  ['/studio/44', 'Studio Breakwater', 'studio', 44, true],
  ['/staff/12', 'Hana Mori', 'staff', 12, true],
  ['/character/11', 'The Keeper', 'character', 11, true],
  ['/show/2', undefined, 'show', 2, false],
] as const)('turns the heart at %s', async (path, name, kind, id, was) => {
  let kept: Favourite[] = was ? [{ kind, id, name: '', image_url: null }] : [];
  const set = vi.fn(({ on }: Record<string, unknown>) => {
    kept = on ? [{ kind, id, name: '', image_url: null }] : [];
    return null;
  });
  const { user } = open(path, { trackers_favourites: () => kept, trackers_set_favourite: set });
  if (name) await title(name);
  const button = await screen.findByRole('button', heart);
  expect(button.getAttribute('aria-pressed')).toBe(String(was));

  await user.click(button);
  await waitFor(() => expect(button.getAttribute('aria-pressed')).toBe(String(!was)));
  expect(set).toHaveBeenCalledExactlyOnceWith({ kind, id, on: !was });
});

it('puts the heart back and says why when AniList refuses', async () => {
  const { user } = open('/show/1', {
    trackers_set_favourite: () => Promise.reject({ code: 'tracker.network', retryable: true }),
  });
  await title('The Lantern Keeper');
  const button = await screen.findByRole('button', heart);
  await user.click(button);
  expect(
    await screen.findByText(/AniList/, { selector: '[role=alert] *, [role=status] *, [role=dialog] *' }),
  ).toBeTruthy();
  await waitFor(() => expect(button.getAttribute('aria-pressed')).toBe('true'));
});

it('reads the favourites again once the host has copied them', async () => {
  let kept: Favourite[] = [];
  open('/show/1', { trackers_favourites: () => kept });
  await title('The Lantern Keeper');
  const button = await screen.findByRole('button', heart);
  expect(button.getAttribute('aria-pressed')).toBe('false');

  kept = [{ kind: 'show', id: 1, name: '', image_url: null }];
  await act(() => emit('moonreel://trackers/sync', { tracker: 'anilist', step: { kind: 'favourites' } }));
  await waitFor(() => expect(button.getAttribute('aria-pressed')).toBe('true'));
});

it('says in the details what those made of a show whom the user follows', async () => {
  const opened = vi.fn(() => null);
  const { user } = open('/show/1?tab=details', { app_open_external: opened });
  const part = await screen.findByRole('region', { name: 'People you follow' });
  const rows = within(part).getAllByRole('button');
  expect(rows).toHaveLength(2);
  expect(rows[0]!.textContent).toContain('Watching');
  expect(rows[1]!.textContent).toContain('8.5');
  await expectAccessible();

  await user.click(rows[1]!);
  expect(opened).toHaveBeenCalledWith({ url: 'https://anilist.co/user/Saltmarsh' });
});

it('takes a vote on a recommendation in the menu of its card', async () => {
  const mock = trackersMock({ accounts: [ACCOUNT] });
  const recommend = vi.fn(mock.trackers_recommend);
  const { user } = open('/show/1?tab=more', { ...mock, trackers_recommend: recommend });
  const list = await screen.findByRole('list', { name: 'More like this' });
  const card = within(list).getAllByRole('button')[0]!;
  const menu = async () => {
    fireEvent.contextMenu(card);
    return screen.findByRole('menuitemradio', { name: 'Good match' });
  };
  const good = await menu();
  expect(good.getAttribute('aria-checked')).toBe('false');
  await user.click(good);
  expect(recommend).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ anilistId: 1, vote: 'up' }));

  await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
  expect((await menu()).getAttribute('aria-checked')).toBe('true');
});

it('counts what waits on AniList in the bell, and asks for it only when that opens', async () => {
  const mock = trackersMock({ accounts: [ACCOUNT] });
  const notices = vi.fn(mock.trackers_notifications);
  const { user, router } = open('/history', { ...mock, trackers_notifications: notices });
  await title('History');
  expect(notices).not.toHaveBeenCalled();

  // Three of this computer and three there.
  await user.click(await screen.findByRole('button', { name: 'Notifications, 6 unread' }));
  const list = await screen.findByRole('list', { name: 'AniList' });
  const rows = within(list).getAllByRole('button');
  expect(rows).toHaveLength(noticesFixture().length);
  expect(rows[0]!.textContent).toContain('Episode 5 has aired');
  expect(rows[1]!.textContent).toContain('TideReader');
  await expectAccessible();

  await user.click(rows[0]!);
  await waitFor(() => expect(router.state.location.pathname).toBe('/show/2'));
  expect(screen.getByRole('button', { name: 'Notifications, 3 unread' })).toBeTruthy();
});

it('opens AniList for a notification that is of no show', async () => {
  const opened = vi.fn(() => null);
  const { user } = open('/history', { app_open_external: opened });
  await title('History');
  await user.click(await screen.findByRole('button', { name: /^Notifications/ }));
  const list = await screen.findByRole('list', { name: 'AniList' });
  await user.click(within(list).getByRole('button', { name: /Saltmarsh/ }));
  expect(opened).toHaveBeenCalledWith({ url: 'https://anilist.co/activity/2' });
});

it('has the rows of an account on Home', async () => {
  open('/');
  expect(await screen.findByRole('heading', { name: 'Recommended for you' })).toBeTruthy();
  expect(await screen.findByRole('heading', { name: 'Favourites on disk' })).toBeTruthy();
});

it('offers the title language of the account before the first sync', async () => {
  const { user } = open('/settings/trackers', {}, [{ ...ACCOUNT, title_language: 'romaji' }]);
  await user.click(await screen.findByRole('button', { name: 'Use Romaji here too' }));
  await waitFor(() => expect(screen.queryByRole('button', { name: /here too$/ })).toBeNull());
});
