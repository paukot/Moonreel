// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../../api/mocks';
import { accountFixture, trackersMock } from '../../api/mocks/trackers';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => clearMocks());

function open(path: string, answers: Answers = {}, scene: Parameters<typeof trackersMock>[0] = {}) {
  const opened = vi.fn(() => null);
  const mock = trackersMock({ accounts: [accountFixture('anilist')], ...scene });
  const activity = vi.fn(mock.trackers_activity);
  const following = vi.fn(mock.trackers_following);
  installMocks({
    ...mock,
    trackers_activity: activity,
    trackers_following: following,
    app_open_external: opened,
    ...answers,
  });
  return { opened, activity, following, router: openApp(path), user: userEvent.setup() };
}
const list = (name: string) => screen.findByRole('list', { name });
const rows = async () => within(await list('Activity')).getAllByRole('listitem');

it('asks for the activity when its tab opens, and shows who did what', async () => {
  const { activity, following, opened, router, user } = open('/profile');
  await screen.findByRole('region', { name: 'Formats' });
  expect(activity).not.toHaveBeenCalled();

  await user.click(screen.getByRole('tab', { name: 'Activity' }));
  const [first, second] = await rows();
  expect(first!.textContent).toContain('TideReader');
  expect(first!.textContent).toContain('Watched episode 7');
  expect(second!.textContent).toContain('Completed it');
  expect(following).not.toHaveBeenCalled();
  expect(router.state.location.search).toBe('?tab=activity');
  await expectAccessible();

  await user.click(within(second!).getByRole('button', { name: 'Open 1 reply on AniList' }));
  expect(opened).toHaveBeenCalledWith({ url: 'https://anilist.co/activity/8999' });
  await user.click(within(first!).getByRole('button', { name: /The Lantern Keeper/ }));
  expect(router.state.location.pathname).toBe('/show/1');
});

it('shows a like at once, and takes it back where AniList refuses it', async () => {
  let refuse: (error: object) => void = () => {};
  const like = vi.fn(() => new Promise((_, reject) => (refuse = reject)));
  const { user } = open('/profile?tab=activity', { trackers_like: like });
  const [first] = await rows();
  const heart = () => within(first!).getByRole('button', { name: /^Like/ });
  expect(heart().getAttribute('aria-pressed')).toBe('false');

  await user.click(heart());
  await waitFor(() => expect(heart().getAttribute('aria-pressed')).toBe('true'));
  expect(heart().textContent).toBe('1');
  expect(like).toHaveBeenCalledWith({ id: 9000, on: true });

  refuse({ code: 'tracker.network', retryable: true });
  await waitFor(() => expect(heart().getAttribute('aria-pressed')).toBe('false'));
  expect(heart().textContent).toBe('0');
  expect(await screen.findAllByText(/Could not reach AniList/)).not.toEqual([]);
});

it('says so where nothing has happened', async () => {
  open('/profile?tab=activity', {}, { activities: [] });
  expect(await screen.findByText(/^Nothing yet\./)).toBeTruthy();
});

it('asks again by hand where the activity could not be read', async () => {
  const asked = vi.fn(() => Promise.reject({ code: 'tracker.network', retryable: true }));
  const { user } = open('/profile?tab=activity', { trackers_activity: asked });
  await user.click(within(await screen.findByRole('alert')).getByRole('button'));
  await waitFor(() => expect(asked).toHaveBeenCalledTimes(2));
});

it('has those whom the user follows, each of whom opens AniList', async () => {
  const { opened, user } = open('/profile?tab=following');
  await user.click(within(await list('Following')).getByRole('button', { name: 'TideReader' }));
  expect(opened).toHaveBeenCalledWith({ url: 'https://anilist.co/user/TideReader' });
  await expectAccessible();
});

it('has no such tab without an AniList account', async () => {
  const { activity } = open('/profile?tab=activity', {}, { accounts: [accountFixture('mal')] });
  await screen.findByRole('heading', { level: 1, name: 'HarbourViewer' });
  expect(screen.queryByRole('tab')).toBeNull();
  expect(activity).not.toHaveBeenCalled();
});
