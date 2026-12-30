// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../../api/mocks';
import { manyNoticesFixture, notificationsFixture } from '../../api/mocks/notifications';
import { scenario } from '../../api/mocks/scenarios';
import { accountFixture, noticesFixture, trackersMock } from '../../api/mocks/trackers';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(clearMocks);

async function open(answers: Answers = {}) {
  installMocks(answers);
  const router = openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });
  return { router, user: userEvent.setup() };
}

const bell = (name: string | RegExp = /^Notifications/) => screen.getByRole('button', { name });
const list = () => screen.findByRole('list', { name: 'Notifications' });

it('says how many are unread, and asks for the list only when it is opened', async () => {
  const asked = vi.fn(notificationsFixture);
  const { user } = await open({ notifications_list: asked });

  expect(asked).not.toHaveBeenCalled();
  await user.click(bell('Notifications, 3 unread'));

  const rows = within(await list()).getAllByRole('button');
  expect(rows).toHaveLength(7);
  expect(rows[0]!.textContent).toContain('Episode 8 has aired');
  expect(rows[0]!.textContent).toContain('Unread');
  expect(rows[3]!.textContent).toContain('Sign in to MyAnimeList again');
  expect(rows[3]!.textContent).not.toContain('Unread');
  await expectAccessible();
});

it('opens the show of one with the keys alone, which marks it as read', async () => {
  const { user, router } = await open();
  act(() => bell().focus());
  await user.keyboard('{Enter}');
  const first = within(await list()).getAllByRole('button')[0]!;
  act(() => first.focus());
  await user.keyboard('{Enter}');

  await waitFor(() => expect(router.state.location.pathname).toBe('/show/31'));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(bell('Notifications, 2 unread')).toBeTruthy();
  await waitFor(() => expect(document.activeElement?.tagName).toBe('H1'));
});

it('leads to where something can be done about it', async () => {
  const { user, router } = await open();
  await user.click(bell());
  await user.click(within(await list()).getByRole('button', { name: /AniList say different/ }));
  await waitFor(() => expect(router.state.location.pathname).toBe('/settings/trackers'));
});

it('marks all as read and stays open', async () => {
  const { user } = await open();
  await user.click(bell());
  await list();
  await user.click(screen.getByRole('button', { name: 'Mark all as read' }));

  await waitFor(() => expect(screen.queryByRole('button', { name: 'Mark all as read' })).toBeNull());
  expect(within(await list()).queryByText('Unread')).toBeNull();
  // The button that had the focus is gone.
  expect(screen.getByRole('dialog').contains(document.activeElement)).toBe(true);
  await user.keyboard('{Escape}');
  await waitFor(() => expect(document.activeElement).toBe(bell('Notifications')));
});

it('follows the host, and says so where there is nothing', async () => {
  const { user } = await open(scenario(['empty']).answers);
  await act(() => emit('moonreel://notifications/changed', { unread: 12 }));
  expect((await screen.findByRole('button', { name: 'Notifications, 12 unread' })).textContent).toBe('9+');
  await act(() => emit('moonreel://notifications/changed', { unread: 0 }));

  await user.click(await screen.findByRole('button', { name: 'Notifications' }));
  expect(await screen.findByText(/^Nothing new\./)).toBeTruthy();
});

it.each([
  ['the 10 newest without an account', 45, undefined, 10, 0],
  ['half of each kind', 45, 30, 5, 5],
  ['more of its own where AniList has few', 45, 2, 8, 2],
  ['more of AniList where it has few of its own', 1, 30, 1, 9],
])('lists %s', async (_, own, theirs, shownHere, shownThere) => {
  const notices = Array.from({ length: theirs ?? 0 }, (_, at) => ({ ...noticesFixture()[0]!, id: at }));
  const accounts = theirs === undefined ? [] : [accountFixture('anilist')];
  const { user } = await open({
    ...trackersMock({ accounts, notices }),
    notifications_list: () => manyNoticesFixture(own),
  });
  await user.click(bell());
  if (theirs !== undefined) {
    const there = await screen.findByRole('list', { name: 'AniList' });
    await waitFor(() => expect(within(there).getAllByRole('button')).toHaveLength(shownThere));
  }
  await waitFor(async () => expect(within(await list()).getAllByRole('button')).toHaveLength(shownHere));
});

it('leads to the page with all of them', async () => {
  const { user, router } = await open({ notifications_list: () => manyNoticesFixture(45) });
  await user.click(bell());
  await list();
  await user.click(screen.getByRole('button', { name: 'Show all' }));
  await waitFor(() => expect(router.state.location.pathname).toBe('/notifications'));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
});
