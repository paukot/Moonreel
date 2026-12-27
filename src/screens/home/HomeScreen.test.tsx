// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../../api/mocks';
import type { ContinueCard } from '../../api/bindings/ContinueCard';
import { continueFixture, listingsFixture } from '../../api/mocks/catalog';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { commands } from '../../api/commands';
import { useShowStore } from '../../features/show/store';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { pressAndFail, unreadable } from '../../test/retry';

afterEach(() => {
  clearMocks();
  vi.useRealTimers();
});

function open(name?: ScenarioName, more: Answers = {}) {
  const { answers, pictures } = scenario(name ? [name] : []);
  installMocks({ ...answers, ...more }, {}, pictures);
  return openApp('/');
}

const rail = (name: string) => screen.findByRole('list', { name });
const queryRail = (name: string) => screen.queryByRole('list', { name });
const card = (list: HTMLElement, name: string) => within(list).getByRole('button', { name });
const cards = (list: HTMLElement) => within(list).getAllByRole('listitem');

it('has four rails: what is being watched, the season, what is trending and what is planned', async () => {
  open();

  const continuing = await rail('Continue watching');
  expect(cards(continuing).map((item) => item.textContent)).toEqual([
    expect.stringContaining('Ep 2 · 1 min left'),
    expect.stringContaining('Ep 4 · new'),
    expect.stringContaining('Ep 6 in 3 days'),
  ]);
  expect(cards(await rail('Airing this season'))).toHaveLength(4);
  expect(cards(await rail('Trending now'))).toHaveLength(4);
  expect(cards(await rail('From your watchlist'))).toHaveLength(1);
  expect(screen.getByRole('heading', { level: 1, name: 'Home' })).toBeTruthy();
  await expectAccessible();
});

it('plays the episode of a card where it was left, and opens the page of one that waits', async () => {
  const play = vi.fn(() => 1);
  const router = open(undefined, { player_play: play });
  const user = userEvent.setup();
  const continuing = await rail('Continue watching');

  await user.click(card(continuing, 'The Lantern Keeper'));
  await waitFor(() => expect(play).toHaveBeenCalledTimes(1));
  expect(play.mock.calls[0]).toEqual([
    { request: expect.objectContaining({ show: { anilist: 1 }, episode: '2', mode: 'sub', start: 'resume' }) },
  ]);

  await user.click(card(continuing, 'Harbour Lights'));
  await waitFor(() => expect(router.state.location.pathname).toBe('/show/4'));
});

it('goes on with a started episode as it was started, whatever the show page is switched to', async () => {
  const play = vi.fn(() => 1);
  open(undefined, { player_play: play });
  const user = userEvent.setup();
  const continuing = await rail('Continue watching');
  act(() => {
    useShowStore.getState().setMode('anilist-1', 'dub');
    useShowStore.getState().setMode('anilist-2', 'dub');
  });

  await user.click(card(continuing, 'The Lantern Keeper'));
  await waitFor(() => expect(play).toHaveBeenCalledTimes(1));
  // Nothing of the next one was watched, so there the switch decides.
  await user.click(card(continuing, 'The Lantern Keeper: Second Watch'));
  await waitFor(() => expect(play).toHaveBeenCalledTimes(2));
  expect(play.mock.calls).toEqual([
    [{ request: expect.objectContaining({ show: { anilist: 1 }, mode: 'sub' }) }],
    [{ request: expect.objectContaining({ show: { anilist: 2 }, mode: 'dub' }) }],
  ]);
  useShowStore.setState({ modes: {} });
});

/** Home with these as what is on this computer, and a count of how often it was read. */
function openContinuing(continuing: () => ContinueCard[]) {
  const read = vi.fn(continuing);
  const router = open(undefined, {
    catalog_home: ({ part }) => (part === 'local' ? { continue_watching: read(), planned: [] } : listingsFixture()),
  });
  return { read, router };
}

const inSeconds = (seconds: number) => Math.floor(Date.now() / 1000) + seconds;

it('reads the computer again when a waited-for episode is due, so the card names it and moves up', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const [started, , waiting] = continueFixture();
  // Further ahead than a browser timer reaches.
  const at = inSeconds(40 * 86_400);
  const { read } = openContinuing(() =>
    Date.now() < at * 1000
      ? [started, { ...waiting, awaited: { episode: 6, at } }]
      : [{ ...waiting, episode: '6', new: true, awaited: null }, started],
  );
  const continuing = await rail('Continue watching');
  await act(() => vi.advanceTimersByTimeAsync(3_600_000));
  expect(read).toHaveBeenCalledTimes(1);

  // The clock moved on while no timer ran, as with a computer that slept.
  vi.setSystemTime(at * 1000);
  await act(() => vi.advanceTimersByTimeAsync(60_000));
  await waitFor(() => expect(cards(continuing)[0].textContent).toContain('Ep 6 · new'));
  expect(read).toHaveBeenCalledTimes(2);
});

it('reads once for a time that has passed, not over and over', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const [, , waiting] = continueFixture();
  const at = inSeconds(-60);
  const { read } = openContinuing(() => [{ ...waiting, awaited: { episode: 6, at } }]);
  await rail('Continue watching');

  await act(() => vi.advanceTimersByTimeAsync(3_600_000));
  expect(read).toHaveBeenCalledTimes(2);
});

it('waits for no airing once Home is left', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const [, , waiting] = continueFixture();
  const at = inSeconds(3600);
  const { read, router } = openContinuing(() => [{ ...waiting, awaited: { episode: 6, at } }]);
  await rail('Continue watching');

  await act(() => router.navigate('/search'));
  await act(() => vi.advanceTimersByTimeAsync(7_200_000));
  expect(read).toHaveBeenCalledTimes(1);
});

it('does not play an episode the source was not seen to have, and opens the page', async () => {
  const play = vi.fn(() => 1);
  const [, out] = continueFixture();
  const router = open(undefined, {
    player_play: play,
    catalog_home: ({ part }) =>
      part === 'local' ? { continue_watching: [{ ...out, listed: false }], planned: [] } : listingsFixture(),
  });
  const user = userEvent.setup();
  const shown = card(await rail('Continue watching'), 'The Lantern Keeper: Second Watch');
  expect(shown.textContent).toContain('Ep 4 · new');

  fireEvent.contextMenu(shown);
  await screen.findByRole('menuitem', { name: 'Mark episode 4 as watched' });
  expect(screen.queryByRole('menuitem', { name: 'Play episode 4' })).toBeNull();
  await user.keyboard('{Escape}');

  await user.click(shown);
  await waitFor(() => expect(router.state.location.pathname).toBe('/show/2'));
  expect(play).not.toHaveBeenCalled();
});

it('names no episode to wait for unless the host says it is the next one', async () => {
  const [, , waiting] = continueFixture();
  open(undefined, {
    catalog_home: ({ part }) =>
      part === 'local' ? { continue_watching: [{ ...waiting, awaited: null }], planned: [] } : listingsFixture(),
  });

  // The listing still knows when the show airs next, and that is not the card's to say.
  expect(card(await rail('Continue watching'), 'Harbour Lights').textContent).toContain('No date yet');
});

it('opens the menu of a card with the keys, and moves the card on without a reload', async () => {
  open();
  const user = userEvent.setup();
  const first = card(await rail('Continue watching'), 'The Lantern Keeper');

  first.focus();
  await user.keyboard('{Shift>}{F10}{/Shift}');
  await screen.findByRole('menu');
  await user.click(screen.getByRole('menuitem', { name: 'Mark episode 2 as watched' }));

  await waitFor(() => expect(first.textContent).not.toContain('Ep 2 ·'));
  expect(first.isConnected).toBe(true);
});

it('gives the focus to the next card when one is removed from the rail', async () => {
  open();
  const user = userEvent.setup();
  const continuing = await rail('Continue watching');

  card(continuing, 'The Lantern Keeper').focus();
  await user.keyboard('{Shift>}{F10}{/Shift}');
  const item = (name: string) => screen.getByRole('menuitem', { name });
  await screen.findByRole('menu');
  await waitFor(() => expect(screen.getByRole('menu').contains(document.activeElement)).toBe(true));
  // The menu is drawn outside the rail, and moving in it leaves the rail no more than opening it did.
  await user.keyboard('{ArrowDown}{ArrowDown}{ArrowDown}{ArrowDown}{ArrowDown}');
  expect(document.activeElement).toBe(item('Remove from Continue watching'));
  await user.keyboard('{Enter}');

  await waitFor(() => expect(cards(continuing)).toHaveLength(2));
  await waitFor(() => expect(document.activeElement).toBe(within(cards(continuing)[0]).getByRole('button')));
});

it('gives the focus to the next card when one goes while its menu is open', async () => {
  open();
  const user = userEvent.setup();
  const continuing = await rail('Continue watching');

  card(continuing, 'The Lantern Keeper').focus();
  await user.keyboard('{Shift>}{F10}{/Shift}');
  await screen.findByRole('menu');
  await waitFor(() => expect(screen.getByRole('menu').contains(document.activeElement)).toBe(true));
  // The menu is drawn outside the rail, and moving in it leaves the rail no more than opening it did.
  await user.keyboard('{ArrowDown}{ArrowDown}');
  await act(() => commands.history_hide_continue(1));

  await waitFor(() => expect(cards(continuing)).toHaveLength(2));
  await waitFor(() => expect(document.activeElement).toBe(within(cards(continuing)[0]).getByRole('button')));
});

it('puts a show on a list from the menu of its card', async () => {
  const set = vi.fn(() => null);
  open(undefined, { library_set_entry: set });
  const user = userEvent.setup();

  fireEvent.contextMenu(within(cards(await rail('Trending now'))[0]).getByRole('button'));
  await user.click(await screen.findByRole('menuitemradio', { name: 'Completed' }));

  expect(set).toHaveBeenCalledWith({ anilistId: 1, patch: { status: 'completed' } });
});

it('narrows the season to a day, and says when nothing airs on it', async () => {
  open();
  const user = userEvent.setup();
  const season = await rail('Airing this season');
  const airing = listingsFixture().season.shows.map((show) => ({
    title: show.title_english!,
    day: new Date(show.next_airing_at! * 1000).getDay(),
  }));
  const tab = (day: number) =>
    screen.getByRole('tab', {
      name: new Intl.DateTimeFormat('en', { weekday: 'short' }).format(new Date(2024, 0, day || 7)),
    });
  const one = airing.find((show) => show.title === 'Tide Tables')!;

  await user.click(tab(one.day));
  await waitFor(() => expect(within(season).queryByRole('button', { name: 'Signal Fire' })).toBeNull());
  expect(card(season, 'Tide Tables')).toBeTruthy();

  const free = [0, 1, 2, 3, 4, 5, 6].find((day) => !airing.some((show) => show.day === day))!;
  await user.click(tab(free));
  expect(await screen.findByText(/^Nothing airs on \w+day\.$/)).toBeTruthy();
});

it('leads from a rail title to the whole list', async () => {
  const router = open();
  const user = userEvent.setup();

  await user.click(await screen.findByRole('link', { name: 'Trending now' }));

  await waitFor(() => expect(router.state.location.search).toBe('?list=trending'));
  expect(await screen.findByRole('heading', { level: 1, name: 'Trending now' })).toBeTruthy();
  await expectAccessible();
});

it('keeps the shape of the rails while they are read', async () => {
  open('slow');

  expect(await screen.findByRole('heading', { level: 2, name: 'Continue watching' })).toBeTruthy();
  expect(screen.getByRole('heading', { level: 2, name: 'Trending now' })).toBeTruthy();
  expect(queryRail('Continue watching')).toBeNull();
  await expectAccessible();
});

it('asks for a search when there is nothing at all', async () => {
  open('empty');
  const user = userEvent.setup();

  expect(await screen.findByText('Search for a show to start')).toBeTruthy();
  expect(screen.queryByRole('heading', { level: 2 })).toBeNull();
  await expectAccessible();
  await user.click(screen.getByRole('button', { name: 'Search' }));
  expect(document.activeElement).toBe(screen.getByRole('combobox', { name: 'Search' }));
});

it.each(['listings-fail', 'stale'] as const)('keeps what is being watched when AniList fails (%s)', async (name) => {
  open(name);

  expect(await screen.findByText('Could not load listings.')).toBeTruthy();
  expect(cards(await rail('Continue watching'))).toHaveLength(3);
  // What is cached stays; without a cache there is nothing to show of it.
  expect(queryRail('Trending now') === null).toBe(name === 'listings-fail');
  await expectAccessible();
});

it('shows the listings when what is on this computer cannot be read', async () => {
  open('home-fails');

  expect(await screen.findByRole('button', { name: 'Retry' })).toBeTruthy();
  expect(await rail('Trending now')).toBeTruthy();
  expect(queryRail('Continue watching')).toBeNull();
  await expectAccessible();
});

it.each(['local', 'listings'] as const)('keeps Retry while the %s part is asked for again', async (failing) => {
  const read = unreadable();
  open(undefined, {
    catalog_home: ({ part }) => {
      if (part === failing) return read.answer();
      return part === 'local' ? { continue_watching: [], planned: [] } : listingsFixture();
    },
  });
  const user = userEvent.setup();

  await screen.findByRole('alert');
  await pressAndFail(user, read);
});

it('says that there is no connection, until that is put away', async () => {
  open('offline');
  const user = userEvent.setup();

  expect(await screen.findByText('You are offline')).toBeTruthy();
  expect(await rail('Continue watching')).toBeTruthy();
  await expectAccessible();

  await user.click(screen.getByRole('button', { name: 'Dismiss' }));
  expect(screen.queryByText('You are offline')).toBeNull();
  expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1 }));
});

it('names each show on a card whose picture does not load', async () => {
  open('no-pictures');
  const first = card(await rail('Continue watching'), 'The Lantern Keeper');

  await act(() => fireEvent.error(first.querySelector('img')!));

  expect(within(first).queryByRole('img', { hidden: true })).toBeNull();
  expect(within(first).getAllByText('The Lantern Keeper')).toHaveLength(2);
});

it('reads what is on this computer again once the listings are fetched, which change it too', async () => {
  const [, waiting] = continueFixture();
  const local = vi.fn(() => ({ continue_watching: [waiting], planned: [] }));
  const { season, trending } = listingsFixture();
  open(undefined, {
    catalog_home: ({ part, refresh }) => {
      if (part === 'local') return local();
      return { season: { ...season, stale: !refresh }, trending };
    },
  });

  await rail('Continue watching');

  await waitFor(() => expect(local).toHaveBeenCalledTimes(2));
});

it('says that AniList is waited for, and not the source', async () => {
  vi.useFakeTimers();
  open('slow');

  await act(() => vi.advanceTimersByTimeAsync(8000));

  expect(screen.getAllByText('Asking AniList…').length).toBeGreaterThan(0);
  expect(screen.queryByText('Asking the source…')).toBeNull();
});

it('does not scroll the page when the heading takes the focus of a card that went', async () => {
  let planned = [continueFixture()[0]];
  open(undefined, {
    catalog_home: ({ part }) => (part === 'local' ? { continue_watching: planned, planned: [] } : listingsFixture()),
  });
  card(await rail('Continue watching'), 'The Lantern Keeper').focus();
  const focus = vi.spyOn(screen.getByRole('heading', { level: 1 }), 'focus');

  planned = [];
  await act(() => emit('moonreel://library/changed', { anilist_id: 1 }));

  await waitFor(() => expect(focus).toHaveBeenCalledWith({ preventScroll: true }));
});

it('keeps the shape of a whole list while it is read, and says what is waited for', async () => {
  vi.useFakeTimers();
  const { answers } = scenario(['slow']);
  installMocks(answers);
  openApp('/search?list=season');

  await act(() => vi.advanceTimersByTimeAsync(8000));

  expect(screen.getByRole('heading', { level: 1, name: 'Airing this season' })).toBeTruthy();
  expect(screen.getByText('Asking AniList…')).toBeTruthy();
  vi.useRealTimers();
  await expectAccessible();
});

it('says why a whole list is not there, and offers to ask again', async () => {
  const { answers } = scenario(['listings-fail']);
  installMocks(answers);
  openApp('/search?list=season');

  expect(await screen.findByText('Could not load listings.')).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Retry' })).toBeTruthy();
  expect(screen.queryByRole('list', { name: 'Airing this season' })).toBeNull();
  await expectAccessible();
});

it('gives the focus back to the card whose download question is closed', async () => {
  open();
  const user = userEvent.setup();
  const first = card(await rail('Continue watching'), 'The Lantern Keeper');

  first.focus();
  await user.keyboard('{Shift>}{F10}{/Shift}');
  await user.click(await screen.findByRole('menuitem', { name: 'Download…' }));
  const dialog = await screen.findByRole('dialog', { name: 'Download · The Lantern Keeper' });
  await user.click(within(dialog).getByRole('button', { name: 'Cancel' }));

  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(first));
});
