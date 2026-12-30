// SPDX-License-Identifier: GPL-3.0-or-later
// What a MyAnimeList account adds to the pages where it is the only one.
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import type { RowId } from '../../api/bindings/RowId';
import { installMocks, type Answers } from '../../api/mocks';
import { rowFixture } from '../../api/mocks/rows';
import { accountFixture, malNumbersFixture, trackersMock } from '../../api/mocks/trackers';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => clearMocks());

const ACCOUNT = accountFixture('mal');

function open(path: string, answers: Answers = {}, accounts = [ACCOUNT]) {
  const opened = vi.fn(() => null);
  installMocks({ ...trackersMock({ accounts }), app_open_external: opened, ...answers });
  return { opened, router: openApp(path), user: userEvent.setup() };
}
const title = (name: string) => screen.findByRole('heading', { level: 1, name });
const fact = async (name: string) => (await screen.findByText(name, { selector: 'dt' })).parentElement!.textContent;

it('has a profile of its own, and asks AniList for nothing', async () => {
  const anilist = vi.fn();
  const { opened, user } = open('/profile', { trackers_profile: anilist });
  await title('HarbourViewer');

  expect(await fact('Shows')).toContain('187');
  expect(await fact('Mean score')).toContain('7.42');
  const lists = await screen.findByRole('region', { name: 'Lists on MyAnimeList' });
  expect(within(lists).getByText('Completed')).toBeTruthy();
  await expectAccessible();

  await user.click(screen.getByRole('button', { name: 'Open on MyAnimeList' }));
  expect(opened).toHaveBeenCalledWith({ url: 'https://myanimelist.net/profile/HarbourViewer' });
  await user.click(screen.getByRole('button', { name: 'Accounts and settings' }));
  expect(await screen.findByRole('menuitem', { name: 'Profile' })).toBeTruthy();
  expect(anilist).not.toHaveBeenCalled();
});

it('has its numbers below those of AniList where there are both', async () => {
  open('/profile', {}, [accountFixture('anilist'), ACCOUNT]);
  await title('LanternWatcher');
  const mal = await screen.findByRole('region', { name: 'MyAnimeList' });
  expect(await within(mal).findByText('187')).toBeTruthy();
  await expectAccessible();
});

it('says why its numbers are not there', async () => {
  open('/profile', { trackers_mal_profile: () => Promise.reject({ code: 'tracker.network', retryable: true }) });
  await title('HarbourViewer');
  expect(await screen.findByRole('alert')).toBeTruthy();
});

it('says what is thought of a show there', async () => {
  const { opened, user } = open('/show/1?tab=details');
  await title('The Lantern Keeper');
  expect(await fact('MyAnimeList score')).toContain('8.31 from 640,128 people');
  expect(await fact('Rank on MyAnimeList')).toContain('214');

  await user.click(screen.getByRole('button', { name: 'More' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Open on MyAnimeList' }));
  expect(opened).toHaveBeenCalledWith({ url: expect.stringMatching(/^https:\/\/myanimelist\.net\/anime\/\d+$/) });
});

it('leaves out a score that MyAnimeList has not worked out', async () => {
  open('/show/1?tab=details', { trackers_mal_show: () => ({ ...malNumbersFixture, mean: null, rank: null }) });
  expect(await fact('Popularity on MyAnimeList')).toContain('87');
  expect(screen.queryByText('MyAnimeList score')).toBeNull();
  expect(screen.queryByText('Rank on MyAnimeList')).toBeNull();
});

it('is asked for nothing without an account', async () => {
  const asked = vi.fn();
  open('/show/1?tab=details', { trackers_mal_show: asked, trackers_mal_profile: asked }, [accountFixture('anilist')]);
  await title('The Lantern Keeper');
  await screen.findByText('Synopsis');
  expect(asked).not.toHaveBeenCalled();
});

it('has a row of Home, which is read again as the suggestions were', async () => {
  const taste = { because: [], genres: [], collections: [], trackers: ['mal'] };
  const rows = vi.fn(({ ids }: Record<string, unknown>) => (ids as RowId[]).map(rowFixture));
  open('/', { catalog_taste: () => taste, catalog_rows: rows });
  await screen.findByRole('heading', { name: 'Suggested by MyAnimeList' });
  expect(screen.queryByRole('heading', { name: 'Recommended for you' })).toBeNull();

  const asked = () => rows.mock.calls.filter(([{ ids }]) => (ids as RowId[]).includes('suggested')).length;
  const before = asked();
  await act(() => emit('moonreel://trackers/sync', { tracker: 'mal', step: { kind: 'suggestions' } }));
  await waitFor(() => expect(asked()).toBeGreaterThan(before));
});
