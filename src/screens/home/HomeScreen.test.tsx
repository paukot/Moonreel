// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { HomeRowPlace } from '../../api/bindings/HomeRowPlace';
import type { RowId } from '../../api/bindings/RowId';
import type { ShowCard } from '../../api/bindings/ShowCard';
import { commands } from '../../api/commands';
import { COMMAND_NAMES } from '../../api/commands.generated';
import { installMocks, type Answers } from '../../api/mocks';
import { continuedFixture, rowFixture, showCardFixture } from '../../api/mocks/rows';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { settingsFixture } from '../../api/mocks/settings';
import { useInputModeStore } from '../../nav/inputMode';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { pressAndFail, unreadable } from '../../test/retry';

/** What waits to come near the window, by what it was told to look at. */
let waiting: { element: Element; seen: () => void }[];

beforeEach(() => {
  waiting = [];
});

/** Every row is near the window, or only those of a page that has just opened. */
function near(all: boolean) {
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      private readonly tell: (entries: { isIntersecting: boolean }[]) => void;
      constructor(tell: (entries: { isIntersecting: boolean }[]) => void) {
        this.tell = tell;
      }
      observe(element: Element) {
        const seen = () => this.tell([{ isIntersecting: true }]);
        if (all) seen();
        else waiting.push({ element, seen });
      }
      disconnect() {}
    },
  );
}

beforeEach(() => near(true));

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
  vi.useRealTimers();
  useInputModeStore.setState(useInputModeStore.getInitialState(), true);
});

function open(name?: ScenarioName, more: Answers = {}) {
  const { answers, pictures } = scenario(name ? [name] : []);
  installMocks({ ...answers, ...more }, {}, pictures);
  return openApp('/');
}

type Shows = Partial<Record<RowId, ShowCard[]>>;
const idsIn = (args: Record<string, unknown>) => args.ids as RowId[];

/** The rows of the fixtures, but for these. */
const rowsWith =
  (shows: () => Shows): Answers['catalog_rows'] =>
  (args) =>
    idsIn(args).map((id) => ({ ...rowFixture(id), ...(shows()[id] && { shows: shows()[id] }) }));

const rail = (name: string) => screen.findByRole('list', { name });
const queryRail = (name: string) => screen.queryByRole('list', { name });
const card = (list: HTMLElement, name: string) => within(list).getByRole('button', { name });
const cards = (list: HTMLElement) => within(list).getAllByRole('listitem');
/** The show at the top. */
const billboard = (name: string) => screen.findByRole('region', { name });
const titles = () => screen.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent);
/** The second of what is being watched, with an episode that is new. */
const second = { name: 'The Lantern Keeper: Second Watch' };

it('has one show at the top and the rows in their order', async () => {
  open();

  const top = await billboard('The Lantern Keeper');
  expect(within(top).getByRole('button', { name: 'Resume episode 2' })).toBeTruthy();
  expect(within(top).getByText('1 min left')).toBeTruthy();
  expect(within(top).getByText('4 episodes on disk')).toBeTruthy();
  expect(within(top).getByText(/^A keeper stays with the light/)).toBeTruthy();

  expect(cards(await rail('Continue watching')).map((item) => item.textContent)).toEqual([
    expect.stringContaining('1 min left'),
    expect.stringContaining('Episode 4, new'),
    expect.stringContaining('Episode 6 in 3 days'),
  ]);
  await rail('Rainy days');
  expect(titles()).toEqual([
    'The Lantern Keeper',
    'Continue watching',
    'Up next on disk',
    'New on disk',
    'Top 10 this week',
    'Airing today from your list',
    'Because you watched The Lantern Keeper',
    'Ready to start',
    'This season',
    'Drama',
    'Mystery',
    'Fantasy',
    'Finish the franchise',
    'Popular',
    'Coming next season',
    'Watch again',
    'Rainy days',
  ]);
  expect(screen.getByRole('heading', { level: 1, name: 'Home' })).toBeTruthy();
  await expectAccessible();
});

it('has no row that is empty, and leaves out what the settings hide', async () => {
  const rows: HomeRowPlace[] = [
    { row: 'popular', shown: true },
    { row: 'continue', shown: false },
    { row: 'season', shown: true },
    { row: 'because', shown: false },
    { row: 'genres', shown: false },
  ];
  open(undefined, {
    settings_get_all: () => ({ ...settingsFixture, 'home.rows': rows }),
    catalog_rows: rowsWith(() => ({ up_next: [], airing_today: [], franchise_next: [] })),
  });

  await rail('Rainy days');
  expect(titles()).toEqual([
    'The Lantern Keeper',
    'Popular',
    'This season',
    'New on disk',
    'Top 10 this week',
    'Ready to start',
    'Coming next season',
    'Watch again',
    'Rainy days',
  ]);
});

it('draws a row once it comes near the window, and asks for nothing then', async () => {
  near(false);
  const { answers } = scenario([]);
  installMocks(answers);
  const rows = vi.spyOn(commands, 'catalog_rows');
  openApp('/');

  await rail('Up next on disk');
  await waitFor(() => expect(screen.getByRole('heading', { name: 'Watch again' })).toBeTruthy());
  expect(queryRail('New on disk')).toBeNull();
  expect(rows).toHaveBeenCalledTimes(2);

  const row = waiting.find(({ element }) => within(element as HTMLElement).queryByText('New on disk'));
  act(() => row!.seen());

  expect(cards(await rail('New on disk'))).toHaveLength(4);
  expect(queryRail('Top 10 this week')).toBeNull();
  expect(rows).toHaveBeenCalledTimes(2);
  rows.mockRestore();
});

it('shows what is on this computer after three answers of the host, whatever else it is still at', async () => {
  const needed = ['app_bootstrap', 'settings_get_all', 'catalog_rows'];
  const never = () => new Promise(() => {});
  const others = COMMAND_NAMES.filter((name) => !needed.includes(name)).map((name) => [name, never]);

  open(undefined, Object.fromEntries(others));

  expect(await billboard('The Lantern Keeper')).toBeTruthy();
  expect(await rail('Continue watching')).toBeTruthy();
});

it('asks the host for no more with a library of 2,000 shows, and draws only what is near the view', async () => {
  const { answers } = scenario(['large']);
  const rows = vi.fn(answers.catalog_rows);
  const taste = vi.fn(answers.catalog_taste);
  const show = vi.fn();
  open('large', { catalog_rows: rows, catalog_taste: taste, catalog_show: show });

  const continuing = cards(await rail('Continue watching'));
  await rail('Watch again');

  expect(Number(continuing[0]!.getAttribute('aria-setsize'))).toBeGreaterThan(30);
  expect(continuing.length).toBeLessThan(20);
  // The two groups of rows and what the second one is of. None for the show at the top or for a card.
  expect(rows).toHaveBeenCalledTimes(2);
  expect(taste).toHaveBeenCalledTimes(1);
  expect(show).not.toHaveBeenCalled();
});

it('plays the episode of a show where it was left, and opens the page of one that waits', async () => {
  const play = vi.fn(() => 1);
  const router = open(undefined, { player_play: play });
  const user = userEvent.setup();
  const continuing = await rail('Continue watching');

  await user.click(screen.getByRole('button', { name: 'Resume episode 2' }));
  await waitFor(() => expect(play).toHaveBeenCalledTimes(1));
  await user.click(card(continuing, second.name));
  await waitFor(() => expect(play).toHaveBeenCalledTimes(2));
  expect(play.mock.calls).toEqual([
    [{ request: expect.objectContaining({ show: { anilist: 1 }, episode: '2', mode: 'sub', start: 'resume' }) }],
    [{ request: expect.objectContaining({ show: { anilist: 2 }, episode: '4', start: 'resume' }) }],
  ]);

  await user.click(card(continuing, 'Harbour Lights'));
  await waitFor(() => expect(router.state.location.pathname).toBe('/show/4'));
});

it('turns the show at the top when asked to, and finds it so on Back', async () => {
  const router = open();
  const user = userEvent.setup();
  await billboard('The Lantern Keeper');

  const next = screen.getByRole('button', { name: 'Next show' });
  await user.click(next);
  const top = await billboard('Tide Tables');
  expect(document.activeElement).toBe(next);

  // Not on this computer, so the gold button leads to its page.
  await user.click(within(top).getByRole('button', { name: 'Details' }));
  await waitFor(() => expect(router.state.location.pathname).toBe('/show/21'));
  await act(() => router.navigate(-1));
  await billboard('Tide Tables');

  await user.click(screen.getByRole('button', { name: 'Previous show' }));
  await user.click(screen.getByRole('button', { name: 'Previous show' }));
  // Past the first comes the last.
  expect(screen.queryByRole('region', { name: 'The Lantern Keeper' })).toBeNull();
  expect(screen.queryByRole('region', { name: 'Tide Tables' })).toBeNull();
});

it('shows the card a controller rests on at the top, and no other', async () => {
  open();
  await billboard('The Lantern Keeper');
  const row = await rail('Continue watching');
  const focus = (name: string) => act(() => card(row, name).focus());

  vi.useFakeTimers();
  focus('Harbour Lights');
  act(() => void vi.advanceTimersByTime(1000));
  // The keyboard moves the focus too, and turns nothing.
  expect(screen.queryByRole('region', { name: 'Harbour Lights' })).toBeNull();

  act(() => useInputModeStore.getState().setMode('controller'));
  focus('The Lantern Keeper: Second Watch');
  act(() => void vi.advanceTimersByTime(200));
  focus('Harbour Lights');
  act(() => void vi.advanceTimersByTime(200));
  expect(screen.queryByRole('region', { name: 'The Lantern Keeper: Second Watch' })).toBeNull();
  act(() => void vi.advanceTimersByTime(100));

  const top = screen.getByRole('region', { name: 'Harbour Lights' });
  // Said with every card, it would drown the card itself.
  expect(top.querySelector('[aria-live="polite"]')).toBeNull();
});

it('has the first show of the season at the top while there is nothing to go on with', async () => {
  const [, , waits] = continuedFixture();
  open(undefined, {
    // A show that only waits for its next episode is nothing to go on with either.
    catalog_rows: rowsWith(() => ({ continue: [waits!], season: [waits!, showCardFixture(21)] })),
  });

  const top = await billboard('Tide Tables');
  // One show, so nothing to turn to. The one that waits stands in Continue watching.
  expect(screen.queryByRole('button', { name: 'Next show' })).toBeNull();
  expect(within(top).getByRole('button', { name: 'Details' })).toBeTruthy();
  expect(cards(await rail('Continue watching'))).toHaveLength(1);
});

it('stands the poster beside the words where the wide picture does not load', async () => {
  open('no-pictures');
  const top = await billboard('The Lantern Keeper');
  const picture = () => top.querySelector('img');
  const wide = picture()!;

  await act(() => fireEvent.error(wide));
  expect(picture()?.getAttribute('src')).not.toBe(wide.getAttribute('src'));
  await act(() => fireEvent.error(picture()!));
  expect(picture()).toBeNull();
  expect(within(top).getByRole('button', { name: 'Resume episode 2' })).toBeTruthy();
});

it('looks at a show without leaving Home, and comes back to where it was opened', async () => {
  const router = open();
  const user = userEvent.setup();
  const more = within(await billboard('The Lantern Keeper')).getByRole('button', { name: 'More info' });

  await user.click(more);
  const view = await screen.findByRole('dialog', { name: 'The Lantern Keeper' });
  expect(await within(view).findByText('On disk')).toBeTruthy();
  await expectAccessible();
  await user.keyboard('{Escape}');
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(document.activeElement).toBe(more);
  expect(router.state.location.pathname).toBe('/');
});

it('opens the quick view from a card where there is no room for a preview', async () => {
  const width = window.innerWidth;
  window.innerWidth = 640;
  const router = open();
  const user = userEvent.setup();

  await user.click(card(await rail('New on disk'), 'Paper Harbour'));
  const view = await screen.findByRole('dialog', { name: 'Paper Harbour' });
  await user.click(within(view).getByRole('button', { name: 'Open page' }));

  await waitFor(() => expect(router.state.location.pathname).toBe('/show/5'));
  window.innerWidth = width;
});

/** Home with these in Continue watching, and a count of how often they were read. */
function openContinuing(continuing: () => ShowCard[]) {
  const read = vi.fn(continuing);
  const router = open(undefined, {
    catalog_rows: (args) =>
      idsIn(args).map((id) => (id === 'continue' ? { ...rowFixture(id), shows: read() } : rowFixture(id))),
  });
  return { read, router };
}

const inSeconds = (seconds: number) => Math.floor(Date.now() / 1000) + seconds;

it('reads the rows again when a waited-for episode is due, so the show moves to the top', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const [started, , waits] = continuedFixture() as [ShowCard, ShowCard, ShowCard];
  // Further ahead than a browser timer reaches.
  const at = inSeconds(40 * 86_400);
  const { read } = openContinuing(() =>
    Date.now() < at * 1000
      ? [started, { ...waits, airing: { episode: 6, at } }]
      : [
          {
            ...waits,
            next: { episode: '6', file_id: 406, position: 0, duration: null, mode: 'sub', new: true },
            airing: null,
          },
          started,
        ],
  );
  await rail('Continue watching');
  await billboard('The Lantern Keeper');
  await act(() => vi.advanceTimersByTimeAsync(3_600_000));
  expect(read).toHaveBeenCalledTimes(1);

  // The clock moved on while no timer ran, as with a computer that slept.
  vi.setSystemTime(at * 1000);
  await act(() => vi.advanceTimersByTimeAsync(60_000));
  const now = await billboard('Harbour Lights');
  expect(within(now).getByRole('button', { name: 'Play episode 6' })).toBeTruthy();
  expect(within(now).getByText('New episode')).toBeTruthy();
  expect(read).toHaveBeenCalledTimes(2);
});

it('reads once for a time that has passed, not over and over', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const [, , waits] = continuedFixture();
  const at = inSeconds(-60);
  const { read } = openContinuing(() => [{ ...waits!, airing: { episode: 6, at } }]);
  await rail('Continue watching');

  await act(() => vi.advanceTimersByTimeAsync(3_600_000));
  expect(read).toHaveBeenCalledTimes(2);
});

it('waits for no airing once Home is left', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const [, , waits] = continuedFixture();
  const at = inSeconds(3600);
  const { read, router } = openContinuing(() => [{ ...waits!, airing: { episode: 6, at } }]);
  await rail('Continue watching');

  await act(() => router.navigate('/schedule'));
  await act(() => vi.advanceTimersByTimeAsync(7_200_000));
  expect(read).toHaveBeenCalledTimes(1);
});

it('names no episode to wait for unless the host says it is the next one', async () => {
  const [, , waits] = continuedFixture();
  open(undefined, { catalog_rows: rowsWith(() => ({ continue: [{ ...waits!, airing: null }] })) });

  // What is kept of the show still says when it airs next, and that is not the card's to say.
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
  await user.keyboard('{ArrowDown}{ArrowDown}{ArrowDown}{ArrowDown}{ArrowDown}');
  expect(document.activeElement).toBe(item('Remove from Continue watching'));
  await user.keyboard('{Enter}');

  await waitFor(() => expect(cards(continuing)).toHaveLength(2));
  await waitFor(() => expect(document.activeElement).toBe(card(continuing, 'Harbour Lights')));
});

it('gives the focus to the next card when one goes while its menu is open', async () => {
  open();
  const user = userEvent.setup();
  const continuing = await rail('Continue watching');

  card(continuing, second.name).focus();
  await user.keyboard('{Shift>}{F10}{/Shift}');
  await screen.findByRole('menu');
  await waitFor(() => expect(screen.getByRole('menu').contains(document.activeElement)).toBe(true));
  await user.keyboard('{ArrowDown}{ArrowDown}');
  await act(() => commands.history_hide_continue(2));

  await waitFor(() => expect(cards(continuing)).toHaveLength(2));
  await waitFor(() => expect(document.activeElement).toBe(card(continuing, 'Harbour Lights')));
});

it('puts a show on a list from the menu of its card and from the top', async () => {
  const set = vi.fn(() => null);
  open(undefined, { library_set_entry: set });
  const user = userEvent.setup();

  fireEvent.contextMenu(within(cards(await rail('Top 10 this week'))[0]!).getByRole('button'));
  await user.click(await screen.findByRole('menuitemradio', { name: 'Completed' }));
  expect(set).toHaveBeenLastCalledWith({ anilistId: 1, patch: { status: 'completed' } });
  await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());

  const top = await billboard('The Lantern Keeper');
  await user.click(within(top).getByRole('button', { name: 'Add to My List' }));
  await user.click(await screen.findByRole('menuitemradio', { name: 'Planning' }));
  expect(set).toHaveBeenLastCalledWith({ anilistId: 1, patch: { status: 'planning' } });
});

it('leads from the title of a row to the whole list', async () => {
  const router = open();
  const user = userEvent.setup();

  expect((await screen.findByRole('link', { name: 'Drama' })).getAttribute('href')).toBe('/browse?genre=Drama');
  // A row that no screen shows whole leads nowhere.
  expect(screen.queryByRole('link', { name: 'Watch again' })).toBeNull();
  await user.click(screen.getByRole('link', { name: 'Top 10 this week' }));

  await waitFor(() => expect(router.state.location.pathname).toBe('/browse'));
  expect(router.state.location.search).toBe('');
  expect(await screen.findByRole('list', { name: 'Shows' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Sort: Trending' })).toBeTruthy();
  await expectAccessible();
});

it('keeps the shape of the rows while they are read', async () => {
  open('slow');

  expect(await screen.findByRole('heading', { level: 2, name: 'Continue watching' })).toBeTruthy();
  expect(screen.getByRole('heading', { level: 2, name: 'Because you watched' })).toBeTruthy();
  expect(queryRail('Continue watching')).toBeNull();
  await expectAccessible();
});

it('asks for a folder, or leads to Browse, when there is nothing at all', async () => {
  const add = vi.fn(() => null);
  const router = open('empty', { local_root_add: add });
  const user = userEvent.setup();

  await user.click(await screen.findByRole('button', { name: 'Add folder' }));
  expect(add).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole('heading', { level: 2 })).toBeNull();
  await expectAccessible();
  // The bar has a button of that name too, for a narrow window.
  await user.click(within(screen.getByRole('main')).getByRole('button', { name: 'Browse' }));
  await waitFor(() => expect(router.state.location.pathname).toBe('/browse'));
});

it('asks for a folder below the show at the top while none is set', async () => {
  open('nothing-started');

  await billboard(second.name);
  expect(await screen.findByRole('button', { name: 'Add folder' })).toBeTruthy();
  expect(await rail('This season')).toBeTruthy();
});

it.each(['listings-fail', 'stale'] as const)('keeps what is being watched when AniList fails (%s)', async (name) => {
  open(name);

  expect(await screen.findByText('Could not load listings.')).toBeTruthy();
  expect(cards(await rail('Continue watching'))).toHaveLength(3);
  await rail('Watch again');
  // What is cached stays; without a cache there is nothing to show of it.
  expect(queryRail('This season') === null).toBe(name === 'listings-fail');
  expect(screen.getAllByRole('alert')).toHaveLength(1);
  await expectAccessible();
});

it('says once that Home cannot be read', async () => {
  open('home-fails');

  expect(await screen.findByRole('button', { name: 'Retry' })).toBeTruthy();
  expect(screen.getAllByRole('alert')).toHaveLength(1);
  expect(screen.queryByRole('heading', { level: 2 })).toBeNull();
  await expectAccessible();
});

it.each(['the rows', 'AniList'])('keeps Retry while %s are asked for again', async (failing) => {
  const read = unreadable();
  const ofAniList = failing === 'AniList';
  open(undefined, {
    catalog_rows: (args) =>
      (ofAniList ? args.refresh : idsIn(args).includes('continue'))
        ? read.answer()
        : idsIn(args).map((id) => ({ ...rowFixture(id), stale: ofAniList && id === 'season' })),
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
  const first = card(await rail('This season'), second.name);
  await act(() => fireEvent.error(first.querySelector('img')!));
  expect(within(first).queryByRole('img', { hidden: true })).toBeNull();
  expect(within(first).getAllByText(second.name)).toHaveLength(2);

  // Its title stands below the frame already, and the number of the episode in it.
  const wide = card(await rail('Continue watching'), second.name);
  await act(() => fireEvent.error(wide.querySelector('img')!));
  expect(wide.querySelector('img')).toBeNull();
  expect(within(wide).getAllByText(second.name)).toHaveLength(1);
});

it('asks AniList for the rows that are old, and reads all rows again after it', async () => {
  let old = true;
  const asked = vi.fn();
  const read = vi.fn();
  open(undefined, {
    catalog_rows: ({ ids, refresh, background }) => {
      if (refresh) {
        asked(ids, background);
        if ((ids as RowId[]).includes('season')) old = false;
      } else read(ids);
      return (ids as RowId[]).map((id) => ({ ...rowFixture(id), stale: id === 'season' && old }));
    },
  });

  await rail('Continue watching');

  await waitFor(() => expect(asked.mock.calls).toEqual([[['season'], undefined]]));
  // The cards of what is on this computer change with what AniList says of their shows.
  await waitFor(() => expect(read.mock.calls.filter(([ids]) => ids.includes('continue'))).toHaveLength(2));
});

it('says that AniList is waited for', async () => {
  vi.useFakeTimers();
  open('slow');

  // The screen is there first, and waits from then on.
  await act(() => vi.advanceTimersByTimeAsync(0));
  await act(() => vi.advanceTimersByTimeAsync(8000));

  // Once, however many rows wait.
  expect(screen.getAllByText('Asking AniList…')).toHaveLength(1);
});

it('does not scroll the page when the heading takes the focus of a card that went', async () => {
  let continuing = continuedFixture().slice(0, 2);
  open(undefined, { catalog_rows: rowsWith(() => ({ continue: continuing })) });
  card(await rail('Continue watching'), second.name).focus();
  const focus = vi.spyOn(screen.getByRole('heading', { level: 1 }), 'focus');

  continuing = [];
  await act(() => emit('moonreel://library/changed', { anilist_id: 1 }));

  await waitFor(() => expect(focus).toHaveBeenCalledWith({ preventScroll: true }));
});
