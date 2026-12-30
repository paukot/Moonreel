// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../../api/mocks';
import { manyNoticesFixture } from '../../api/mocks/notifications';
import { scenario } from '../../api/mocks/scenarios';
import { accountFixture, noticesFixture, trackersMock } from '../../api/mocks/trackers';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(clearMocks);

const MANY = { notifications_list: () => manyNoticesFixture(45) };

async function open(path = '/notifications', answers: Answers = MANY) {
  installMocks(answers);
  const router = openApp(path);
  await screen.findByRole('heading', { level: 1, name: 'Notifications' });
  return { router, user: userEvent.setup() };
}

const rows = async (name = 'Notifications') => within(await screen.findByRole('list', { name })).getAllByRole('button');
const pageNow = () => screen.getByRole('button', { current: 'page' }).textContent;

it('splits a long list in pages, and Back returns to the one that was left', async () => {
  const { router, user } = await open();
  expect(await rows()).toHaveLength(20);
  expect((await rows())[0]!.textContent).toContain('Episode 45 has aired');
  await expectAccessible();

  await user.click(screen.getByRole('button', { name: 'Page 3' }));
  expect(await rows()).toHaveLength(5);
  expect(router.state.location.search).toBe('?page=3');
  // What turned the page is below the rows, and the page starts with the first.
  expect(document.activeElement).toBe((await rows())[0]);

  await act(() => router.navigate(-1));
  await waitFor(() => expect(pageNow()).toBe('1'));
  expect(await rows()).toHaveLength(20);
});

it.each([
  ['99', '3'],
  ['0', '1'],
  ['-2', '1'],
  ['x', '1'],
])('shows a page there is for ?page=%s', async (asked, shown) => {
  await open(`/notifications?page=${asked}`);
  await rows();
  expect(pageNow()).toBe(shown);
});

it('asks for those of AniList only in their own tab', async () => {
  const mock = trackersMock({ accounts: [accountFixture('anilist')] });
  const notices = vi.fn(mock.trackers_notifications);
  const opened = vi.fn(() => null);
  const { router, user } = await open('/notifications?page=2', {
    ...MANY,
    ...mock,
    trackers_notifications: notices,
    app_open_external: opened,
  });
  const tab = await screen.findByRole('tab', { name: 'AniList' });
  expect(notices).not.toHaveBeenCalled();

  await user.click(tab);
  expect(await rows('AniList')).toHaveLength(noticesFixture().length);
  expect(router.state.location.search).toBe('?tab=anilist');
  expect(screen.queryByRole('navigation', { name: 'Pages of notifications' })).toBeNull();
  await user.click(screen.getByRole('button', { name: 'Open on AniList' }));
  expect(opened).toHaveBeenCalledWith({ url: 'https://anilist.co/notifications' });
});

it('marks all as read and hands the focus on to the first', async () => {
  const { user } = await open('/notifications', {});
  await rows();
  await user.click(screen.getByRole('button', { name: 'Mark all as read' }));
  await waitFor(() => expect(screen.queryByRole('button', { name: 'Mark all as read' })).toBeNull());
  expect(document.activeElement).toBe((await rows())[0]);
});

it('says so where there is nothing', async () => {
  await open('/notifications', scenario(['empty']).answers);
  expect(await screen.findByText(/^Nothing new\./)).toBeTruthy();
});

it('says why the list could not be read, and asks again', async () => {
  let works = false;
  const failure = { code: 'storage.io', params: {}, retryable: true };
  const { user } = await open('/notifications', {
    notifications_list: () => (works ? manyNoticesFixture(3) : Promise.reject(failure)),
  });
  works = true;
  await user.click(await screen.findByRole('button', { name: 'Retry' }));
  expect(await rows()).toHaveLength(3);
});
