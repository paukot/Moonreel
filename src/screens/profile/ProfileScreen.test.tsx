// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { accountFixture, trackersMock } from '../../api/mocks/trackers';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => clearMocks());

const part = (name: string) => screen.findByRole('region', { name });

it('leads to the accounts while there is none, and asks AniList for nothing', async () => {
  const profile = vi.fn();
  installMocks({ trackers_profile: profile });
  const user = userEvent.setup();
  const router = openApp('/profile');
  await screen.findByRole('heading', { level: 1, name: 'Profile' });

  await user.click(screen.getByRole('button', { name: 'Open Accounts' }));
  expect(router.state.location.pathname).toBe('/settings/trackers');
  expect(profile).not.toHaveBeenCalled();
});

it('has the numbers of AniList beside those of this computer, and the favourites', async () => {
  const opened = vi.fn(() => null);
  installMocks({ ...trackersMock({ accounts: [accountFixture('anilist')] }), app_open_external: opened });
  const user = userEvent.setup();
  openApp('/profile');
  await screen.findByRole('heading', { level: 1, name: 'LanternWatcher' });

  const shows = (await screen.findByText('Shows', { selector: 'dt' })).parentElement!;
  expect(shows.textContent).toContain('212');
  expect(await within(shows).findByText(/^Here: \d/)).toBeTruthy();
  expect(within(await part('Formats')).getByText('Movie')).toBeTruthy();
  expect(within(await part('Lists')).getByText('Watching')).toBeTruthy();
  expect(
    within(await part('Voice actors'))
      .getByRole('link', { name: /Hana Mori/ })
      .getAttribute('href'),
  ).toContain('/staff/12');
  expect(within(await part('Favourite studios')).getByRole('link', { name: 'Studio Breakwater' })).toBeTruthy();
  expect(await screen.findByRole('heading', { name: 'Favourite shows' })).toBeTruthy();
  await expectAccessible();

  await user.click(screen.getByRole('button', { name: 'Open on AniList' }));
  expect(opened).toHaveBeenCalledWith({ url: 'https://anilist.co/user/LanternWatcher' });
});

it('keeps the favourites on screen while AniList cannot be reached', async () => {
  installMocks({
    ...trackersMock({ accounts: [accountFixture('anilist')] }),
    trackers_profile: () => Promise.reject({ code: 'tracker.network', retryable: true }),
  });
  openApp('/profile');
  await screen.findByRole('heading', { level: 1, name: 'LanternWatcher' });
  expect(await screen.findByRole('alert')).toBeTruthy();
  expect(await part('Favourite characters')).toBeTruthy();
});
