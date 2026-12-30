// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { listingsFixture } from '../../api/mocks/catalog';
import { scenario } from '../../api/mocks/scenarios';
import { weekday } from '../../features/home/days';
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

it('narrows the season to a day that is in the address, and says when nothing airs on it', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp('/browse');
  const list = await screen.findByRole('list', { name: 'Airing this season' });
  const whole = within(list).getAllByRole('listitem')[0].getAttribute('aria-setsize');
  const airing = listingsFixture().season.shows.filter((show) => show.next_airing_at !== null);
  const dayOf = (at: number) => new Date(at * 1000).getDay();
  const one = airing.find((show) => show.anilist_id === 24)!;
  const day = dayOf(one.next_airing_at!);
  const tab = (of: number) => screen.getByRole('tab', { name: weekday(String(of), 'short', 'en') });

  await user.click(tab(day));
  expect(router.state.location.search).toBe(`?day=${day}`);
  const some = airing.filter((show) => dayOf(show.next_airing_at!) === day);
  const narrowed = within(screen.getByRole('list', { name: 'Airing this season' })).getAllByRole('listitem');
  expect(narrowed[0].getAttribute('aria-setsize')).toBe(String(some.length));
  await expectAccessible();

  const free = [0, 1, 2, 3, 4, 5, 6].find((of) => !airing.some((show) => dayOf(show.next_airing_at!) === of))!;
  await user.click(tab(free));
  expect(await screen.findByText(/^Nothing airs on \w+day\.$/)).toBeTruthy();
  expect(document.activeElement).toBe(tab(free));

  await user.click(screen.getByRole('tab', { name: 'All' }));
  expect(router.state.location.search).toBe('');
  const again = within(screen.getByRole('list', { name: 'Airing this season' })).getAllByRole('listitem');
  expect(again[0].getAttribute('aria-setsize')).toBe(whole);
});

it('shows the whole season for a day that is none, and no days beside what is trending', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp('/browse?day=9');
  await screen.findByRole('list', { name: 'Airing this season' });
  expect(screen.getByRole('tab', { name: 'All' }).getAttribute('aria-selected')).toBe('true');
  expect(screen.getByText(/^These lists hold only/)).toBeTruthy();

  await user.click(screen.getByRole('tab', { name: 'Trending now' }));
  await screen.findByRole('list', { name: 'Trending now' });
  expect(screen.queryByRole('tab', { name: 'All' })).toBeNull();
});

it('keeps the shape of a whole list while it is read, and says what is waited for', async () => {
  vi.useFakeTimers();
  const { answers } = scenario(['slow']);
  installMocks(answers);
  openApp('/browse');

  // The screen is there first, and waits from then on.
  await act(() => vi.advanceTimersByTimeAsync(0));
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

const heading = () => screen.getByRole('heading', { level: 1, name: 'Browse' });
const unreachable = { code: 'catalog.network', retryable: true };

it('gives the focus to the heading when Retry has done its work', async () => {
  let answer = (): unknown => Promise.reject(unreachable);
  installMocks({ catalog_home: () => answer() });
  const user = userEvent.setup();
  openApp('/browse');
  const retry = await screen.findByRole('button', { name: 'Retry' });

  answer = listingsFixture;
  retry.focus();
  await user.keyboard('{Enter}');

  await screen.findByRole('list', { name: 'Airing this season' });
  expect(retry.isConnected).toBe(false);
  expect(document.activeElement).toBe(heading());
});

it('gives the focus to the heading when the days go because nothing could be read', async () => {
  let fail = () => {};
  installMocks({ catalog_home: () => new Promise((_, reject) => (fail = () => reject(unreachable))) });
  openApp('/browse');
  const all = await screen.findByRole('tab', { name: 'All' });
  act(() => all.focus());

  await act(async () => fail());

  await screen.findByRole('button', { name: 'Retry' });
  expect(all.isConnected).toBe(false);
  expect(document.activeElement).toBe(heading());
});

it('gives the focus to the heading when the last show of a day moves to another', async () => {
  const before = listingsFixture();
  const [only] = before.season.shows;
  const at = new Date(2026, 0, 5, 12).getTime() / 1000;
  const airs = (when: number) => ({
    ...before,
    season: { ...before.season, stale: when === at, shows: [{ ...only!, next_airing_at: when }] },
  });
  let cached = airs(at);
  let refreshed = () => {};
  installMocks({
    catalog_home: ({ refresh }) => {
      if (!refresh) return cached;
      return new Promise((resolve) => {
        refreshed = () => resolve((cached = airs(at + 86_400)));
      });
    },
  });
  openApp(`/browse?day=${new Date(at * 1000).getDay()}`);
  const list = await screen.findByRole('list', { name: 'Airing this season' });
  const card = within(list).getByRole('button');
  act(() => card.focus());

  await act(async () => refreshed());

  expect(await screen.findByText('Nothing airs on Monday.')).toBeTruthy();
  expect(card.isConnected).toBe(false);
  expect(document.activeElement).toBe(heading());
});

it('leads to the search where AniList has nothing in a list', async () => {
  const { answers } = scenario(['empty']);
  installMocks(answers);
  const user = userEvent.setup();
  openApp('/browse');

  expect(await screen.findByText('Search for a show to start')).toBeTruthy();
  expect(screen.queryByText(/^These lists hold only/)).toBeNull();
  await expectAccessible();
  await user.click(screen.getByRole('button', { name: 'Search' }));
  expect(document.activeElement).toBe(screen.getByRole('combobox', { name: 'Search' }));
});
