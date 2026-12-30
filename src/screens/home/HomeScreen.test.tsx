// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../../api/mocks';
import type { ContinueCard } from '../../api/bindings/ContinueCard';
import { catalogFixture, continueFixture, homeShowFixture, listingsFixture } from '../../api/mocks/catalog';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { commands } from '../../api/commands';
import { COMMAND_NAMES } from '../../api/commands.generated';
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
/** The show at the top. */
const featured = (name: string) => screen.findByRole('region', { name });
/** The first of the cards beside it. */
const second = { name: 'The Lantern Keeper: Second Watch' };

it('has one show at the top and four rails: what is being watched, the season, what is trending and what is planned', async () => {
  open();

  const first = await featured('The Lantern Keeper');
  expect(within(first).getByRole('button', { name: 'Continue episode 2' })).toBeTruthy();
  expect(first.textContent).toContain('1 min left');
  // Whole sentences, and no more of them than there is room for.
  expect(await within(first).findByText(/^A keeper stays with the light .* one more ship answers it\.$/)).toBeTruthy();
  // It is not repeated among the others.
  expect(cards(await rail('Continue watching')).map((item) => item.textContent)).toEqual([
    expect.stringContaining('Episode 4, new'),
    expect.stringContaining('Episode 6 in 3 days'),
  ]);
  // Only what is near the view is drawn.
  expect(cards(await rail('Airing this season'))[0].getAttribute('aria-setsize')).toBe('20');
  expect(cards(await rail('Trending now'))[0].getAttribute('aria-setsize')).toBe('10');
  expect(cards(await rail('From your watchlist'))).toHaveLength(1);
  expect(screen.getByRole('heading', { level: 1, name: 'Home' })).toBeTruthy();
  await expectAccessible();
});

it('shows what is on this computer after three answers of the host, whatever else it is still at', async () => {
  const needed = ['app_bootstrap', 'settings_get_all'];
  const never = () => new Promise(() => {});
  const others = COMMAND_NAMES.filter((name) => !needed.includes(name)).map((name) => [name, never]);
  const local = ({ part }: Record<string, unknown>) =>
    part === 'local' ? { continue_watching: continueFixture(), planned: [homeShowFixture(3)] } : never();

  open(undefined, { ...Object.fromEntries(others), catalog_home: local });

  expect(await featured('The Lantern Keeper')).toBeTruthy();
  expect(await rail('Continue watching')).toBeTruthy();
});

it('asks the host for no more with a library of 2,000 shows, and draws only what is near the view', async () => {
  const { answers } = scenario(['large']);
  const home = vi.fn(answers.catalog_home);
  const show = vi.fn(answers.catalog_show);
  open('large', { catalog_home: home, catalog_show: show });

  const continuing = cards(await rail('Continue watching'));
  expect(cards(await rail('Trending now'))[0].getAttribute('aria-setsize')).toBe('20');

  expect(Number(continuing[0].getAttribute('aria-setsize'))).toBeGreaterThan(30);
  expect(continuing.length).toBeLessThan(20);
  // One question for each half of Home, one for the show at the top, and none for a card.
  expect(home).toHaveBeenCalledTimes(2);
  expect(show).toHaveBeenCalledTimes(1);
});

it('plays the episode of a show where it was left, and opens the page of one that waits', async () => {
  const play = vi.fn(() => 1);
  const router = open(undefined, { player_play: play });
  const user = userEvent.setup();
  const continuing = await rail('Continue watching');

  await user.click(screen.getByRole('button', { name: 'Continue episode 2' }));
  await waitFor(() => expect(play).toHaveBeenCalledTimes(1));
  await user.click(card(continuing, second.name));
  await waitFor(() => expect(play).toHaveBeenCalledTimes(2));
  expect(play.mock.calls).toEqual([
    [
      {
        request: expect.objectContaining({ show: { anilist: 1 }, episode: '2', mode: 'sub', start: 'resume' }),
      },
    ],
    [{ request: expect.objectContaining({ show: { anilist: 2 }, episode: '4', start: 'resume' }) }],
  ]);

  await user.click(card(continuing, 'Harbour Lights'));
  await waitFor(() => expect(router.state.location.pathname).toBe('/show/4'));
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

it('reads the computer again when a waited-for episode is due, so the show moves to the top', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const [started, , waiting] = continueFixture();
  // Further ahead than a browser timer reaches.
  const at = inSeconds(40 * 86_400);
  const { read } = openContinuing(() =>
    Date.now() < at * 1000
      ? [started, { ...waiting, awaited: { episode: 6, at } }]
      : [{ ...waiting, episode: '6', new: true, listed: true, awaited: null }, started],
  );
  await rail('Continue watching');
  await featured('The Lantern Keeper');
  await act(() => vi.advanceTimersByTimeAsync(3_600_000));
  expect(read).toHaveBeenCalledTimes(1);

  // The clock moved on while no timer ran, as with a computer that slept.
  vi.setSystemTime(at * 1000);
  await act(() => vi.advanceTimersByTimeAsync(60_000));
  const now = await featured('Harbour Lights');
  expect(within(now).getByRole('button', { name: 'Continue episode 6' })).toBeTruthy();
  expect(within(now).getByText('New episode')).toBeTruthy();
  expect(card(await rail('Continue watching'), 'The Lantern Keeper').textContent).toContain('Episode 2, 1 min left');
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
  const unseen = (card: ContinueCard) => ({ ...card, listed: false });
  const router = open(undefined, {
    player_play: play,
    catalog_home: ({ part }) =>
      part === 'local'
        ? { continue_watching: [unseen({ ...out, show: homeShowFixture(5) }), unseen(out)], planned: [] }
        : listingsFixture(),
  });
  const user = userEvent.setup();
  const shown = card(await rail('Continue watching'), second.name);
  expect(shown.textContent).toContain('Episode 4, new');
  // At the top neither: the button promises no episode, so the line beside it names it.
  const first = await featured('Paper Harbour');
  expect(within(first).getByText('Episode 4, new')).toBeTruthy();
  expect(within(first).queryByRole('button', { name: /^Continue/ })).toBeNull();

  fireEvent.contextMenu(shown);
  await screen.findByRole('menuitem', { name: 'Mark episode 4 as watched' });
  await waitFor(() => expect(screen.getByRole('menu').contains(document.activeElement)).toBe(true));
  expect(screen.queryByRole('menuitem', { name: 'Play episode 4' })).toBeNull();
  await user.keyboard('{Escape}');

  await user.click(shown);
  await waitFor(() => expect(router.state.location.pathname).toBe('/show/2'));
  await act(() => router.navigate(-1));
  await user.click(within(await featured('Paper Harbour')).getByRole('button', { name: 'Open show' }));
  await waitFor(() => expect(router.state.location.pathname).toBe('/show/5'));
  expect(play).not.toHaveBeenCalled();
});

it('has the first show of the season at the top while there is nothing to go on with', async () => {
  const [, , waiting] = continueFixture();
  const router = open(undefined, {
    // A show that only waits for its next episode is nothing to go on with either.
    catalog_home: ({ part }) => (part === 'local' ? { continue_watching: [waiting], planned: [] } : listingsFixture()),
  });
  const user = userEvent.setup();

  const first = await featured(second.name);
  expect(cards(await rail('Continue watching'))).toHaveLength(1);
  // A list tells no story: that comes with the show, and is cut by the page where it is one long sentence.
  expect(await within(first).findByText(/^The light burns again/)).toBeTruthy();
  await expectAccessible();

  await user.click(within(first).getByRole('button', { name: 'Open show' }));
  await waitFor(() => expect(router.state.location.pathname).toBe('/show/2'));
});

it('features no show of the season that stands in Continue watching', async () => {
  const [, , waiting] = continueFixture();
  const [first, following] = listingsFixture().season.shows;
  const card = { ...waiting, show: homeShowFixture(first.anilist_id) };
  let season = [first, following];
  const home = () => ({ ...listingsFixture(), season: { ...listingsFixture().season, shows: season } });
  const answers: Answers = {
    catalog_home: ({ part }) => (part === 'local' ? { continue_watching: [card], planned: [] } : home()),
  };
  open(undefined, answers);
  const top = await featured('Tide Tables');
  expect(within(top).getByRole('button', { name: 'Open show' })).toBeTruthy();
  expect(screen.queryByRole('region', { name: second.name })).toBeNull();
  cleanup();

  season = [first];
  open(undefined, answers);
  await rail('Airing this season');
  expect(screen.queryByRole('button', { name: 'Open show' })).toBeNull();
});

it('asks AniList once for the details of the show at the top, and shows it without them meanwhile', async () => {
  let answer = () => {};
  const asked = vi.fn();
  const known = catalogFixture({ anilist: 1 });
  let info = { ...known.info!, synopsis: null, banner: false };
  open(undefined, {
    catalog_show: ({ show, refresh }) => {
      if (!refresh) return { ...known, info, stale: info.synopsis === null };
      asked(show);
      return new Promise((resolve) => {
        answer = () => {
          info = known.info as typeof info;
          resolve({ ...known, info });
        };
      });
    },
  });

  const first = await featured('The Lantern Keeper');
  await waitFor(() => expect(asked).toHaveBeenCalledTimes(1));
  expect(within(first).getByRole('button', { name: 'Continue episode 2' })).toBeTruthy();
  expect(within(first).queryByText(/^A keeper/)).toBeNull();
  const pictures = () => [...first.querySelectorAll('img')].map((image) => image.getAttribute('src'));
  const poster = pictures();

  const button = within(first).getByRole('button', { name: 'Continue episode 2' });
  button.focus();
  await act(async () => answer());
  expect(await within(first).findByText(/^A keeper/)).toBeTruthy();
  expect(pictures()).toHaveLength(1);
  expect(pictures()).not.toEqual(poster);
  // The button is still the one that was there.
  expect(document.activeElement).toBe(button);
  expect(asked.mock.calls).toEqual([[{ anilist: 1 }]]);
});

it('stands the poster beside the words where the wide picture does not load', async () => {
  open('no-pictures');
  const first = await featured('The Lantern Keeper');
  await within(first).findByText(/^A keeper/);
  const picture = () => first.querySelector('img');
  const wide = picture()!;

  await act(() => fireEvent.error(wide));
  expect(picture()?.getAttribute('src')).not.toBe(wide.getAttribute('src'));
  await act(() => fireEvent.error(picture()!));
  expect(picture()).toBeNull();
  expect(within(first).getByRole('button', { name: 'Continue episode 2' })).toBeTruthy();
});

it('has the menu of a card at the top too, by its button and by a right click', async () => {
  open();
  const user = userEvent.setup();
  const first = await featured('The Lantern Keeper');

  await user.click(within(first).getByRole('button', { name: 'More' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Remove from Continue watching' }));

  // The next one takes its place, and the focus stays where it was.
  const next = await featured(second.name);
  await waitFor(() => expect(document.activeElement).toBe(within(next).getByRole('button', { name: 'More' })));
  expect(cards(await rail('Continue watching'))).toHaveLength(1);

  fireEvent.contextMenu(within(next).getByRole('button', { name: 'Continue episode 4' }));
  expect(await screen.findByRole('menuitem', { name: 'Play episode 4' })).toBeTruthy();
});

it.each(['its button', 'a right click'])('closes the menu opened by %s when another show takes the top', async (by) => {
  const [first, following] = continueFixture();
  let shown = [first, following];
  open(undefined, {
    catalog_home: ({ part }) => (part === 'local' ? { continue_watching: shown, planned: [] } : listingsFixture()),
  });
  const user = userEvent.setup();
  const top = await featured('The Lantern Keeper');
  const opener = within(top).getByRole('button', { name: by === 'its button' ? 'More' : 'Continue episode 2' });
  opener.focus();
  if (by === 'its button') await user.keyboard('{Enter}');
  else await user.keyboard('{Shift>}{F10}{/Shift}');
  await screen.findByRole('menuitem', { name: 'Play episode 2' });
  await waitFor(() => expect(screen.getByRole('menu').contains(document.activeElement)).toBe(true));

  shown = [following, first];
  await act(() => emit('moonreel://library/changed', {}));

  await featured(second.name);
  await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(opener));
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
  const first = card(await rail('Continue watching'), second.name);

  first.focus();
  await user.keyboard('{Shift>}{F10}{/Shift}');
  await screen.findByRole('menu');
  await user.click(screen.getByRole('menuitem', { name: 'Mark episode 4 as watched' }));

  await waitFor(() => expect(first.textContent).not.toContain('Episode 4, new'));
  expect(first.isConnected).toBe(true);
});

it('gives the focus to the next card when one is removed from the rail', async () => {
  open();
  const user = userEvent.setup();
  const continuing = await rail('Continue watching');

  card(continuing, second.name).focus();
  await user.keyboard('{Shift>}{F10}{/Shift}');
  const item = (name: string) => screen.getByRole('menuitem', { name });
  await screen.findByRole('menu');
  await waitFor(() => expect(screen.getByRole('menu').contains(document.activeElement)).toBe(true));
  // The menu is drawn outside the rail, and moving in it leaves the rail no more than opening it did.
  await user.keyboard('{ArrowDown}{ArrowDown}{ArrowDown}{ArrowDown}');
  expect(document.activeElement).toBe(item('Remove from Continue watching'));
  await user.keyboard('{Enter}');

  await waitFor(() => expect(cards(continuing)).toHaveLength(1));
  await waitFor(() => expect(document.activeElement).toBe(within(cards(continuing)[0]).getByRole('button')));
});

it('gives the focus to the next card when one goes while its menu is open', async () => {
  open();
  const user = userEvent.setup();
  const continuing = await rail('Continue watching');

  card(continuing, second.name).focus();
  await user.keyboard('{Shift>}{F10}{/Shift}');
  await screen.findByRole('menu');
  await waitFor(() => expect(screen.getByRole('menu').contains(document.activeElement)).toBe(true));
  // The menu is drawn outside the rail, and moving in it leaves the rail no more than opening it did.
  await user.keyboard('{ArrowDown}{ArrowDown}');
  await act(() => commands.history_hide_continue(2));

  await waitFor(() => expect(cards(continuing)).toHaveLength(1));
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
  expect(router.state.location.pathname).toBe('/browse');
  expect(await screen.findByRole('heading', { level: 1, name: 'Browse' })).toBeTruthy();
  expect(screen.getByRole('tab', { name: 'Trending now' }).getAttribute('aria-selected')).toBe('true');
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
  open('empty', { local_availability: () => [] });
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
  expect(cards(await rail('Continue watching'))).toHaveLength(2);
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
  const first = card(await rail('Trending now'), 'The Lantern Keeper');

  await act(() => fireEvent.error(first.querySelector('img')!));

  expect(within(first).queryByRole('img', { hidden: true })).toBeNull();
  expect(within(first).getAllByText('The Lantern Keeper')).toHaveLength(2);

  // Its title stands beside the poster already.
  const wide = card(await rail('Continue watching'), second.name);
  await act(() => fireEvent.error(wide.querySelector('img')!));
  expect(wide.querySelector('img')).toBeNull();
  expect(within(wide).getAllByText(second.name)).toHaveLength(1);
});

it('reads what is on this computer again once the listings are fetched, which change it too', async () => {
  const [, waiting] = continueFixture();
  const local = vi.fn(() => ({ continue_watching: [waiting, { ...waiting, show: homeShowFixture(5) }], planned: [] }));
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

  // The screen is there first, and waits from then on.
  await act(() => vi.advanceTimersByTimeAsync(0));
  await act(() => vi.advanceTimersByTimeAsync(8000));

  expect(screen.getAllByText('Asking AniList…').length).toBeGreaterThan(0);
  expect(screen.queryByText('Asking the source…')).toBeNull();
});

it('does not scroll the page when the heading takes the focus of a card that went', async () => {
  let planned = continueFixture().slice(0, 2);
  open(undefined, {
    catalog_home: ({ part }) => (part === 'local' ? { continue_watching: planned, planned: [] } : listingsFixture()),
  });
  card(await rail('Continue watching'), second.name).focus();
  const focus = vi.spyOn(screen.getByRole('heading', { level: 1 }), 'focus');

  planned = [];
  await act(() => emit('moonreel://library/changed', { anilist_id: 1 }));

  await waitFor(() => expect(focus).toHaveBeenCalledWith({ preventScroll: true }));
});
