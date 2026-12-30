// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import type { DiscoverQuery } from '../../api/bindings/DiscoverQuery';
import { installMocks, type Answers } from '../../api/mocks';
import { DISCOVERED, discoverFixture } from '../../api/mocks/rows';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { settingsFixture } from '../../api/mocks/settings';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { pressAndFail, unreadable } from '../../test/retry';

afterEach(() => {
  clearMocks();
  vi.useRealTimers();
});

function open(path = '/browse', names: ScenarioName[] = [], more: Answers = {}) {
  const { answers, player, pictures, setup } = scenario(names);
  const asked = vi.fn((filter: DiscoverQuery) => discoverFixture(filter));
  installMocks(
    {
      ...answers,
      ...(names.length === 0 && { catalog_discover: ({ filter }) => asked(filter as DiscoverQuery) }),
      ...more,
    },
    player,
    pictures,
    setup,
  );
  return { router: openApp(path), asked };
}
const shows = () => screen.findByRole('list', { name: 'Shows' });
const size = async () =>
  Number(
    within(await shows())
      .getAllByRole('listitem')[0]
      .getAttribute('aria-setsize'),
  );
/** Goes to where the list ends. */
const scrollDown = async () =>
  fireEvent.scroll(screen.getByRole('main'), { target: { scrollTop: parseFloat((await shows()).style.height) - 700 } });
const chips = () =>
  within(screen.getByRole('list', { name: 'Active filters' }))
    .getAllByRole('listitem')
    .map((chip) => chip.textContent);
const field = () => screen.getByRole<HTMLInputElement>('searchbox', { name: 'Search the catalog' });

it('shows the catalog, and more of it towards its end', async () => {
  const { asked } = open();

  expect(await size()).toBe(DISCOVERED);
  expect(screen.getByText(`More than ${DISCOVERED} shows`)).toBeTruthy();
  await scrollDown();
  await waitFor(async () => expect(await size()).toBe(2 * DISCOVERED));
  expect(asked.mock.calls.map(([filter]) => filter.page)).toEqual([1, 2]);
  expect(screen.queryByRole('list', { name: 'Active filters' })).toBeNull();
  await expectAccessible();
});

it('asks for what the address says, names it on chips, and lets go of each', async () => {
  const { router, asked } = open(
    '/browse?genre=Drama&tag=Found+Family&year=2026&season=WINTER&format=TV&status=RELEASING&source=ORIGINAL' +
      '&country=JP&score=60-90&episodes=12-&minutes=-30&studio=44-Studio+Breakwater&disk=yes&list=no&sort=score',
  );
  const user = userEvent.setup();

  await waitFor(() => expect(asked).toHaveBeenCalled());
  expect(asked.mock.calls[0]?.[0]).toMatchObject({
    genres: ['Drama'],
    tags: ['Found Family'],
    year: 2026,
    season: 'WINTER',
    formats: ['TV'],
    statuses: ['RELEASING'],
    sources: ['ORIGINAL'],
    country: 'JP',
    score_from: 60,
    score_to: 90,
    episodes_from: 12,
    episodes_to: null,
    minutes_from: null,
    minutes_to: 30,
    studio: 44,
    on_disk: true,
    in_list: false,
    sort: 'score',
  });
  expect(chips()).toEqual([
    'Drama',
    'Found Family',
    '2026',
    'Winter',
    'TV',
    'Airing',
    'Made from: Original',
    'Japan',
    'Score: 60% to 90%',
    'Episodes: 12 or more',
    'Episode length: 30 min or less',
    'Studio: Studio Breakwater',
    'On disk only',
    'Not in my list',
    'Clear all',
    'About Studio Breakwater',
  ]);
  await expectAccessible();

  await user.click(screen.getByRole('button', { name: 'Remove the filter Drama' }));
  expect(router.state.location.search).not.toContain('Drama');
  expect(chips()).not.toContain('Drama');
  // The focus stays among the chips.
  expect(document.activeElement?.closest('#active-filters')).toBeTruthy();

  await user.click(screen.getAllByRole('button', { name: 'Clear all' })[0]);
  expect(router.state.location.search).toBe('?sort=score');
  expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1 }));
});

it('sets a genre, a year and the order from the bar', async () => {
  const { router } = open();
  const user = userEvent.setup();
  await shows();

  await user.click(screen.getByRole('button', { name: 'Genre' }));
  await user.click(await screen.findByRole('menuitemcheckbox', { name: 'Drama' }));
  // The menu stays for the next one.
  await user.click(screen.getByRole('menuitemcheckbox', { name: 'Mystery' }));
  await user.keyboard('{Escape}');
  expect(router.state.location.search).toBe('?genre=Drama&genre=Mystery');
  expect(await screen.findByRole('button', { name: 'Genre (2)' })).toBeTruthy();

  await user.click(screen.getByRole('button', { name: 'Year' }));
  await user.click(await screen.findByRole('menuitemradio', { name: '2026' }));
  await user.click(await screen.findByRole('button', { name: 'Sort: Trending' }));
  await user.click(await screen.findByRole('menuitemradio', { name: 'Newest' }));
  expect(router.state.location.search).toBe('?genre=Drama&genre=Mystery&year=2026&sort=newest');
});

it('has every filter in the drawer, the tags by their category or by name', async () => {
  const { router } = open();
  const user = userEvent.setup();
  await shows();

  await user.click(screen.getByRole('button', { name: 'More filters' }));
  const drawer = within(await screen.findByRole('dialog', { name: 'Filters' }));
  await user.click(drawer.getByRole('checkbox', { name: 'On disk only' }));
  await user.click(drawer.getByRole('radio', { name: 'In my list' }));
  drawer.getByRole('slider', { name: 'Score, at least' }).focus();
  await user.keyboard('{ArrowRight}');
  await user.click(await drawer.findByRole('button', { name: 'Setting: Scene' }));
  await user.click(drawer.getByRole('button', { name: 'Lighthouse' }));
  await user.type(drawer.getByRole('searchbox', { name: 'Find a tag' }), 'skip');
  expect(drawer.queryByRole('button', { name: 'Lighthouse' })).toBeNull();
  await user.click(drawer.getByRole('button', { name: 'Time Skip' }));
  await expectAccessible();

  // A thumb at the end of its scale sets no limit there.
  expect(router.state.location.search).toBe('?tag=Lighthouse&tag=Time+Skip&score=5-&disk=yes&list=yes');
});

it('asks once the keys rest, and not for every letter', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const { router, asked } = open();
  await shows();
  await act(() => vi.runOnlyPendingTimersAsync());
  asked.mockClear();
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });

  await user.type(field(), 'keeper');
  expect(asked).not.toHaveBeenCalled();
  await act(() => vi.advanceTimersByTimeAsync(300));

  expect(asked.mock.calls.map(([filter]) => filter.search)).toEqual(['keeper']);
  expect(router.state.location.search).toBe('?q=keeper');
  expect(screen.getByRole('button', { name: 'Sort: Best match' })).toBeTruthy();
});

it('goes back from a show to the same results without asking again', async () => {
  const { router, asked } = open('/browse?genre=Drama&view=list');
  const user = userEvent.setup();
  const before = await size();
  await user.click(within(await shows()).getAllByRole('button')[0]);
  await waitFor(() => expect(router.state.location.pathname).toMatch(/^\/show\//));
  const times = asked.mock.calls.length;

  await act(() => router.navigate(-1));

  expect(await size()).toBe(before);
  expect(chips()).toEqual(['Drama', 'Clear all']);
  expect(screen.getByRole('radio', { name: 'List' }).getAttribute('aria-checked')).toBe('true');
  expect(asked).toHaveBeenCalledTimes(times);
});

it.each(['/discover?genre=Drama&sort=popularity', '/search?q=keeper&genre=Drama&sort=popularity'])(
  'takes over what %s was asked for',
  async (path) => {
    const { router, asked } = open(path);

    await screen.findByRole('heading', { level: 1, name: 'Browse' });
    await waitFor(() => expect(asked).toHaveBeenCalled());
    expect(`${router.state.location.pathname}${router.state.location.search}`).toBe(path.replace(/^\/\w+/, '/browse'));
    expect(asked.mock.calls[0]?.[0]).toMatchObject({ genres: ['Drama'], sort: 'popularity' });
  },
);

it('narrows to exact matches without asking AniList again', async () => {
  const { router, asked } = open('/browse?q=the+lantern+keeper');
  const user = userEvent.setup();
  expect(await size()).toBeGreaterThan(1);

  await user.click(screen.getByRole('checkbox', { name: 'Exact match' }));

  await waitFor(async () => expect(await size()).toBe(1));
  expect(router.state.location.search).toBe('?q=the+lantern+keeper&exact=yes');
  expect(asked).toHaveBeenCalledTimes(1);
});

it('starts with exact match on when the setting says so, and hints at it when nothing is left', async () => {
  open('/browse?q=keeper', [], { settings_get_all: () => ({ ...settingsFixture, 'search.exact': true }) });

  expect(await screen.findByText('No shows for “keeper” with these filters.')).toBeTruthy();
  expect(screen.getByText('Check the spelling, try the Japanese title, or turn off Exact match.')).toBeTruthy();
});

it('says that nothing fits, and clears the filters or the words that are left', async () => {
  const { router } = open('/browse?q=keeper&year=2026', ['empty']);
  const user = userEvent.setup();
  const clear = async () =>
    user.click(within(screen.getByRole('main')).getAllByRole('button', { name: 'Clear all' }).at(-1)!);

  expect(await screen.findByText('No shows for “keeper” with these filters.')).toBeTruthy();
  await expectAccessible();
  await clear();
  expect(router.state.location.search).toBe('?q=keeper');
  await clear();
  expect(router.state.location.search).toBe('');
  expect(field().value).toBe('');
  expect(await screen.findByText('No shows fit these filters.')).toBeTruthy();
});

it('says why nothing is there and keeps Retry while it asks again', async () => {
  const read = unreadable();
  open('/browse', [], { catalog_discover: read.answer });
  const user = userEvent.setup();

  await screen.findByRole('alert');
  await expectAccessible();
  await pressAndFail(user, read);
  read.recover(() => discoverFixture({} as DiscoverQuery));
  await user.click(screen.getByRole('button', { name: 'Retry' }));

  await shows();
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1 })));
});

it('keeps what it has when the next page is refused, and asks for it only when told to', async () => {
  let refused = true;
  const asked = vi.fn((filter: DiscoverQuery) =>
    filter.page === 2 && refused
      ? Promise.reject({ code: 'catalog.network', retryable: true })
      : discoverFixture(filter),
  );
  open('/browse', [], { catalog_discover: ({ filter }) => asked(filter as DiscoverQuery) });
  const user = userEvent.setup();

  await shows();
  await scrollDown();
  await screen.findByRole('alert');
  expect(await size()).toBe(DISCOVERED);
  expect(asked).toHaveBeenCalledTimes(2);

  refused = false;
  await user.click(screen.getByRole('button', { name: 'Retry' }));
  await waitFor(async () => expect(await size()).toBe(2 * DISCOVERED));
});

it('draws skeletons while it waits for AniList', async () => {
  vi.useFakeTimers();
  open('/browse', ['slow']);

  await act(() => vi.advanceTimersByTimeAsync(400));

  expect(screen.getByText('Searching…')).toBeTruthy();
  expect(screen.queryByRole('list', { name: 'Shows' })).toBeNull();
});

it.each(['worst', 'large'] as const)('stays accessible with the %s of data', async (name) => {
  open('/browse?view=list', [name]);

  await shows();
  await expectAccessible();
});
