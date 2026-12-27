// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import type { CatalogShow } from '../../api/bindings/CatalogShow';
import { installMocks } from '../../api/mocks';
import { catalogFixture } from '../../api/mocks/catalog';
import { downloadedFileFixture, downloadFixture, downloadsMock } from '../../api/mocks/downloads';
import { episodesFixture } from '../../api/mocks/engine';
import { backendsFixture, playingFixture } from '../../api/mocks/player';
import { scenario } from '../../api/mocks/scenarios';
import { settingsFixture } from '../../api/mocks/settings';
import { usePlayerStore } from '../../features/player/store';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { refreshShow } from '../../test/refresh';
import { pressAndFail, unreadable } from '../../test/retry';

afterEach(() => clearMocks());

const title = (name: string) => screen.findByRole('heading', { level: 1, name });
const rows = async () => within(await screen.findByRole('list', { name: 'Episodes' })).getAllByRole('listitem');
// The row itself; its menu is the button beside it.
const playButton = (row: HTMLElement) => within(row).getAllByRole('button')[0];
const settings = (change: object) => () => ({ ...settingsFixture, ...change });
/** The request of the one `player_play` this test expects. */
const request = (play: ReturnType<typeof vi.fn>) => play.mock.calls[0][0] as { request: Record<string, unknown> };

it('lists the episodes with what has been watched of them', async () => {
  installMocks();
  openApp('/show/1');

  await title('The Lantern Keeper');
  const [first, second, third] = await rows();
  expect(first.textContent).toContain('Watched');
  expect(second.textContent).toContain('00:42 of 01:30');
  expect(third.textContent).not.toContain('of');
  // As many as AniList says it has.
  expect(screen.queryByText('4 available')).toBeNull();
  expect(screen.getByRole('button', { name: 'Continue Ep 2' })).toBeTruthy();
  await expectAccessible();
});

it('continues where the show was left, without asking', async () => {
  const play = vi.fn(() => 1);
  installMocks({ player_play: play });
  const user = userEvent.setup();
  openApp('/show/1');

  await user.click(await screen.findByRole('button', { name: 'Continue Ep 2' }));

  await waitFor(() => expect(play).toHaveBeenCalledTimes(1));
  expect(request(play).request).toEqual({
    show: { anilist: 1 },
    title: 'The Lantern Keeper',
    episode: '2',
    mode: 'sub',
    quality: 'best',
    start: 'resume',
    backend: null,
    queue: [],
  });
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('asks where to start an episode that was left in the middle', async () => {
  const play = vi.fn(() => 1);
  installMocks({ player_play: play });
  const user = userEvent.setup();
  openApp('/show/1');

  await user.click(playButton((await rows())[1]));
  const dialog = await screen.findByRole('dialog', { name: 'The Lantern Keeper · Episode 2' });
  expect(within(dialog).getByText('Resume from 00:42?')).toBeTruthy();
  await waitFor(() => expect(document.activeElement?.textContent).toBe('Resume'));
  await expectAccessible(dialog);
  await user.click(within(dialog).getByRole('button', { name: 'Start over' }));

  await waitFor(() => expect(request(play).request.start).toBe('beginning'));
});

it('resumes by itself when the question is left unanswered', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const play = vi.fn(() => 1);
  installMocks({ player_play: play });
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
  openApp('/show/1');
  await user.click(playButton((await rows())[1]));
  await screen.findByRole('dialog');

  // One second at a time: the next timer is set once the last one has been drawn.
  const seconds = async (count: number) => {
    for (let second = 0; second < count; second += 1) await act(() => vi.advanceTimersByTimeAsync(1000));
  };
  await seconds(8);
  expect(play).not.toHaveBeenCalled();
  await seconds(2);

  await waitFor(() => expect(request(play).request.start).toBe('resume'));
  expect(screen.queryByRole('dialog')).toBeNull();
});

it.each([
  ['always', 'resume'],
  ['never', 'beginning'],
])('does not ask when the setting is %s', async (policy, start) => {
  const play = vi.fn(() => 1);
  installMocks({ player_play: play, settings_get_all: settings({ 'playback.resume': policy }) });
  const user = userEvent.setup();
  openApp('/show/1');

  await user.click(playButton((await rows())[1]));

  await waitFor(() => expect(request(play).request.start).toBe(start));
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('does not ask about an episode with nothing to resume', async () => {
  const play = vi.fn(() => 1);
  installMocks({ player_play: play });
  const user = userEvent.setup();
  openApp('/show/1');

  await user.click(playButton((await rows())[2]));

  await waitFor(() => expect(request(play).request.start).toBe('beginning'));
});

it('asks for the list again when told to, past the cache', async () => {
  const asked = vi.fn(({ refresh }: Record<string, unknown>) => (refresh ? ['1'] : episodesFixture));
  installMocks({ engine_episodes: asked });
  const user = userEvent.setup();
  openApp('/show/1');
  await rows();

  await refreshShow(user);

  expect(await screen.findByText('1 available')).toBeTruthy();
  expect(asked).toHaveBeenNthCalledWith(1, { show: { anilist: 1 }, mode: 'sub', byUser: true });
  expect(asked).toHaveBeenLastCalledWith({ show: { anilist: 1 }, mode: 'sub', refresh: true, byUser: true });
});

it('says that the list is asked for again, and has nothing else to ask with', async () => {
  let answer = (_: string[]) => {};
  installMocks({
    engine_episodes: ({ refresh }) =>
      refresh ? new Promise<string[]>((resolve) => (answer = resolve)) : episodesFixture,
  });
  const user = userEvent.setup();
  openApp('/show/1');
  await rows();
  expect(screen.queryByRole('button', { name: /refresh/i })).toBeNull();

  await refreshShow(user);
  expect(await screen.findByText('Asking the source…')).toBeTruthy();
  // The list stays, and the focus goes back to the menu's button.
  expect(await rows()).toHaveLength(4);
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'More' })));

  await act(async () => answer(['1', '2', '3', '4', '5']));
  expect(await screen.findByText('5 available')).toBeTruthy();
  expect(screen.queryByText('Asking the source…')).toBeNull();
});

it('asks for the dub when it is chosen', async () => {
  const asked = vi.fn(() => episodesFixture);
  installMocks({ engine_episodes: asked });
  const user = userEvent.setup();
  openApp('/show/1');
  await rows();

  await user.click(screen.getByRole('radio', { name: 'Dub' }));

  // Where the list does not depend on the version, the one at hand serves.
  expect(screen.getByRole('radio', { name: 'Dub' }).getAttribute('aria-checked')).toBe('true');
  expect(asked).toHaveBeenCalledTimes(1);
});

it('says that there is no dub where the source lists none', async () => {
  const { answers, engine } = scenario(['modes']);
  installMocks(answers, {}, true, engine);
  const user = userEvent.setup();
  openApp('/show/1');
  await rows();

  await user.click(screen.getByRole('radio', { name: 'Dub' }));

  expect(await screen.findByText('No dub available from the current source.')).toBeTruthy();
});

it('marks a dub that turned out to be missing when it was played', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const { player } = scenario(['dub-missing']);
  installMocks({ settings_get_all: settings({ 'playback.mode': 'dub' }) }, player);
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
  openApp('/show/1');

  await user.click(await screen.findByRole('button', { name: 'Continue Ep 2' }));
  await act(() => vi.advanceTimersByTimeAsync(1000));

  expect(await screen.findByRole('radio', { name: 'Dub (not found)' })).toBeTruthy();
});

it('says that the source does not have a show, with a way to look for it', async () => {
  const { answers } = scenario(['unavailable']);
  installMocks(answers);
  const user = userEvent.setup();
  const router = openApp('/show/1');

  expect(await screen.findByText('Not available from the current source.')).toBeTruthy();
  expect((screen.getByRole('button', { name: 'Play' }) as HTMLButtonElement).disabled).toBe(true);
  await expectAccessible();
  await user.click(screen.getByRole('button', { name: 'Search the source manually' }));

  expect(router.state.location.search).toBe('?q=The+Lantern+Keeper');
});

it('says what failed and tries again when told to', async () => {
  let online = false;
  installMocks({
    // Nothing of the show is on this computer, or its files would be listed.
    ...downloadsMock([], { files: [] }),
    engine_episodes: () => (online ? episodesFixture : Promise.reject({ code: 'engine.network', retryable: true })),
  });
  const user = userEvent.setup();
  openApp('/show/1');

  expect(await screen.findByText(/Could not reach the source/)).toBeTruthy();
  online = true;
  await user.click(screen.getByRole('button', { name: 'Retry' }));

  expect(await rows()).toHaveLength(4);
});

const episodesHeading = () => screen.getByRole('heading', { level: 2, name: 'Episodes' });

it('keeps Retry while the episodes are asked for again, and then goes on to the list', async () => {
  const read = unreadable();
  installMocks({ engine_episodes: read.answer });
  const user = userEvent.setup();
  openApp('/show/1');

  await pressAndFail(user, read);
  read.recover(() => episodesFixture);
  await user.click(screen.getByRole('button', { name: 'Retry' }));

  expect(await rows()).toHaveLength(4);
  await waitFor(() => expect(document.activeElement).toBe(episodesHeading()));
});

it('keeps Retry while a list that could not be refreshed is asked for again', async () => {
  const read = unreadable();
  read.recover(() => episodesFixture);
  installMocks({ engine_episodes: read.answer });
  const user = userEvent.setup();
  openApp('/show/1');
  await rows();
  read.hang();
  await refreshShow(user);
  await read.end();

  await pressAndFail(user, read);
});

it('keeps Retry while a show that cannot be read is asked for again, and then goes to the show', async () => {
  const read = unreadable();
  installMocks({ catalog_show: read.answer });
  const user = userEvent.setup();
  openApp('/show/1');

  await pressAndFail(user, read);
  read.recover(() => catalogFixture({ anilist: 1 }));
  await user.click(screen.getByRole('button', { name: 'Retry' }));

  const heading = await title(catalogFixture({ anilist: 1 }).title);
  await waitFor(() => expect(document.activeElement).toBe(heading));
});

it('leads back to search for a show whose local ID is gone', async () => {
  installMocks({
    catalog_show: () => Promise.reject({ code: 'engine.result_shifted', retryable: false }),
    engine_episodes: () => Promise.reject({ code: 'engine.result_shifted', retryable: false }),
  });
  const user = userEvent.setup();
  const router = openApp('/search?q=paper');
  await screen.findByRole('list', { name: 'Results' });
  await act(() => router.navigate('/show/local/7'));

  await user.click(await screen.findByRole('button', { name: 'Search again' }));

  await waitFor(() => expect(router.state.location.pathname).toBe('/search'));
});

it('takes its AniList address once it has one, in place of the other', async () => {
  installMocks({
    catalog_show: ({ show }) => catalogFixture(show as { anilist: number }),
  });
  const router = openApp('/search?q=paper');
  await screen.findByRole('list', { name: 'Results' });
  await act(() => router.navigate('/show/local/7'));
  await title('Paper Harbour');

  await act(async () => usePlayerStore.setState({ named: { 7: 1 } }));

  expect(router.state.location.pathname).toBe('/show/1');
  await act(() => router.navigate(-1));
  expect(router.state.location.pathname).toBe('/search');
});

it('shows a skeleton, then what it waits for', async () => {
  vi.useFakeTimers();
  const { answers } = scenario(['slow']);
  installMocks(answers);
  openApp('/show/1');

  await act(() => vi.advanceTimersByTimeAsync(8400));

  expect(screen.getByText('Asking the source…')).toBeTruthy();
});

it('draws only what is near the view of a long list', async () => {
  const { answers } = scenario(['long']);
  installMocks(answers);
  openApp('/show/1');

  const drawn = await rows();

  expect(drawn.length).toBeLessThan(40);
  expect(drawn[0].getAttribute('aria-setsize')).toBe('100');
});

it('goes to search for an address that names no show', async () => {
  installMocks();
  const router = openApp('/show/nothing');

  await waitFor(() => expect(router.state.location.pathname).toBe('/search'));
});

it('says that no episode is out yet, with nothing to press', async () => {
  const { answers } = scenario(['unreleased']);
  installMocks(answers);
  openApp('/show/1');

  expect(await screen.findByText('No episodes are out yet.')).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Retry' })).toBeNull();
});

it('repeats a refresh that failed, past the cache', async () => {
  let online = true;
  const asked = vi.fn(({ refresh }: Record<string, unknown>) =>
    refresh && !online ? Promise.reject({ code: 'engine.network', retryable: true }) : episodesFixture,
  );
  installMocks({ engine_episodes: asked });
  const user = userEvent.setup();
  openApp('/show/1');
  await rows();
  online = false;
  await refreshShow(user);
  await screen.findByText(/Could not reach the source/);

  online = true;
  await user.click(screen.getByRole('button', { name: 'Retry' }));

  expect(await rows()).toHaveLength(4);
  expect(asked).toHaveBeenCalledTimes(3);
  expect(asked).toHaveBeenLastCalledWith({ show: { anilist: 1 }, mode: 'sub', refresh: true, byUser: true });
});

it.each(['succeeds', 'fails'])('keeps a refresh to the version it was started for, when it %s', async (ending) => {
  let settle = () => {};
  let sub = ['1', '2'];
  const { answers, engine } = scenario(['modes']);
  installMocks(
    {
      ...answers,
      engine_episodes: ({ mode, refresh }) => {
        if (!refresh) return mode === 'sub' ? sub : ['1'];
        return new Promise((resolve, reject) => {
          settle = () =>
            ending === 'fails' ? reject({ code: 'engine.network', retryable: true }) : resolve((sub = ['1', '2', '3']));
        });
      },
    },
    {},
    true,
    engine,
  );
  const user = userEvent.setup();
  openApp('/show/1');
  await rows();
  await refreshShow(user);
  await user.click(screen.getByRole('radio', { name: 'Dub' }));
  await screen.findByText('1 available');

  await act(async () => settle());

  expect(screen.getByText('1 available')).toBeTruthy();
  expect(screen.queryByRole('alert')).toBeNull();
  // It has ended, and belongs to the other version.
  await user.click(screen.getByRole('radio', { name: 'Sub' }));
  expect(await screen.findByText(ending === 'fails' ? /Could not reach the source/ : '3 available')).toBeTruthy();
});

it.each(['/show/1', '/show/local/7'])('asks the source once for the list at %s', async (path) => {
  const asked = vi.fn(() => episodesFixture);
  const { answers, engine } = scenario(['modes']);
  installMocks(
    { ...answers, engine_episodes: asked, settings_get_all: settings({ 'playback.mode': 'dub' }) },
    {},
    true,
    engine,
  );
  openApp(path);

  await rows();

  expect(asked).toHaveBeenCalledTimes(1);
  expect(asked).toHaveBeenCalledWith(expect.objectContaining({ mode: 'dub' }));
});

it('stays where it is when a play gives the show its name', async () => {
  const { player } = scenario([]);
  installMocks({}, player);
  const user = userEvent.setup();
  const router = openApp('/show/local/7');
  const row = playButton((await rows())[2]);
  const area = screen.getByRole('main');
  await user.click(row);
  area.scrollTop = 900;

  await act(() => emit('moonreel://player/state', { ...playingFixture, session_id: 1, episode: '2.5' }));

  await waitFor(() => expect(router.state.location.pathname).toBe('/show/1'));
  expect(area.scrollTop).toBe(900);
  expect(document.activeElement).toBe(row);
});

it('follows a play that finds another show, and keeps what is done there', async () => {
  const kept = vi.fn(() => null);
  // A session that tells nothing by itself: the mock's own would go on to name the old show.
  installMocks({ player_play: () => 1, library_set_entry: kept });
  const user = userEvent.setup();
  const router = openApp('/show/1');
  await user.click(playButton((await rows())[2]));

  const found = { ...playingFixture, session_id: 1, anilist_id: 2, episode: '2.5' };
  await act(() => emit('moonreel://player/state', found));

  await title('The Lantern Keeper: Second Watch');
  expect(router.state.location.pathname).toBe('/show/2');
  expect(router.state.historyAction).toBe('REPLACE');
  await user.click(screen.getByRole('button', { name: 'Add to watchlist' }));
  await user.click(await screen.findByRole('menuitemradio', { name: 'Planning' }));
  await waitFor(() => expect(kept).toHaveBeenCalledWith({ anilistId: 2, patch: { status: 'planning' } }));
  expect(usePlayerStore.getState().asked?.wish.show).toEqual({ anilist: 2 });

  // The show it was taken for is still one to open.
  await act(() => router.navigate('/show/1'));
  await title('The Lantern Keeper');
  expect(router.state.location.pathname).toBe('/show/1');
});

it('starts the page of a corrected show anew, its heading in focus and the wrong one behind it gone', async () => {
  installMocks({ player_play: () => 1 });
  const user = userEvent.setup();
  const router = openApp('/search');
  await screen.findByRole('heading', { level: 1, name: 'Search' });
  await act(() => router.navigate('/show/1'));
  await rows();
  await user.click(screen.getByRole('button', { name: 'Select' }));
  await user.click(screen.getByRole('button', { name: /Ep 2$/ }));

  await act(() => emit('moonreel://player/state', { ...playingFixture, session_id: 1, anilist_id: 2 }));

  const heading = await title('The Lantern Keeper: Second Watch');
  await waitFor(() => expect(document.activeElement).toBe(heading));
  expect(await screen.findByRole('button', { name: 'Select' })).toBeTruthy();
  await act(() => router.navigate(-1));
  expect(router.state.location.pathname).toBe('/search');
});

const pictures = () => document.querySelectorAll<HTMLImageElement>('header img');

it('lets a picture that fails stay away, whichever fails after it', async () => {
  installMocks({}, {}, scenario(['no-pictures']).pictures);
  openApp('/show/1');
  await title('The Lantern Keeper');
  const [banner, art] = pictures();

  await rows();
  const main = screen.getByRole('button', { name: /Ep 2$/ });
  main.focus();
  const genres = screen.getByRole('list', { name: 'Genres' });
  expect(genres.className).not.toContain('text-text-secondary');
  fireEvent.error(banner);
  // White is for the wash; on the canvas they are quieter than the title.
  expect(genres.className).toContain('text-text-secondary');
  // The buttons are the same ones without it.
  expect(document.activeElement).toBe(main);
  fireEvent.error(art);

  expect(pictures()).toHaveLength(0);
});

const poster = () => document.querySelector<HTMLImageElement>('header img');
/** The host's answer: the cached one, and what it says once AniList has been asked. */
const listed = (cached: CatalogShow, refreshed: () => CatalogShow | Promise<CatalogShow>) => {
  let current = cached;
  return vi.fn(async ({ refresh }: Record<string, unknown>) => {
    if (refresh) current = await refreshed();
    return current;
  });
};
const unknown: CatalogShow = { ...catalogFixture({ anilist: 1 }), title: 'Source name', info: null, stale: true };

it('shows the poster of the show', async () => {
  installMocks();
  openApp('/show/1');

  await title('The Lantern Keeper');
  expect(poster()?.getAttribute('src')).toBeTruthy();
  await expectAccessible();
});

it('asks AniList about a show that is not cached and shows what it brings', async () => {
  const catalog = listed(unknown, () => catalogFixture({ anilist: 1 }));
  installMocks({ catalog_show: catalog });
  openApp('/show/1');

  await title('The Lantern Keeper');
  expect(poster()).not.toBeNull();
  expect(catalog.mock.calls.filter(([args]) => args.refresh)).toHaveLength(1);
});

it('does not ask AniList about a show whose data is fresh', async () => {
  const catalog = vi.fn(() => catalogFixture({ anilist: 1 }));
  installMocks({ catalog_show: catalog });
  openApp('/show/1');

  await title('The Lantern Keeper');
  await rows();
  expect(catalog).not.toHaveBeenCalledWith(expect.objectContaining({ refresh: true }));
});

it('says why there is no poster when AniList cannot be asked, and asks again on request', async () => {
  let reachable = false;
  const catalog = listed(unknown, () => {
    if (!reachable) return Promise.reject({ code: 'catalog.network', retryable: true });
    return catalogFixture({ anilist: 1 });
  });
  installMocks({ catalog_show: catalog });
  const user = userEvent.setup();
  openApp('/show/1');

  await title('Source name');
  const alert = await screen.findByRole('alert');
  expect(alert.textContent).toContain('Could not load listings.');
  // The episodes come from the source and are there all the same.
  expect(await rows()).toHaveLength(4);
  reachable = true;
  await user.click(within(alert).getByRole('button', { name: 'Retry' }));

  await title('The Lantern Keeper');
  expect(screen.queryByRole('alert')).toBeNull();
});

const unreachable = () => Promise.reject({ code: 'catalog.network', retryable: true });
const unanswered = () => new Promise<CatalogShow>(() => {});

it('says how old the cached data is when AniList cannot be asked for newer', async () => {
  const threeDaysAgo = Math.floor(Date.now() / 1000) - 3 * 86400;
  const cached = { ...catalogFixture({ anilist: 1 }), stale: true, fetched_at: threeDaysAgo };
  installMocks({ catalog_show: listed(cached, unreachable) });
  openApp('/show/1');

  await screen.findByText('Last updated 3 days ago');
  expect(poster()).not.toBeNull();
  expect(screen.queryByRole('alert')).toBeNull();
});

it('keeps the failure and the focus on its button while it asks again', async () => {
  let asked = 0;
  installMocks({ catalog_show: listed(unknown, () => (asked++ === 0 ? unreachable() : unanswered())) });
  const user = userEvent.setup();
  openApp('/show/1');

  const alert = await screen.findByRole('alert');
  const retry = within(alert).getByRole('button', { name: 'Retry' });
  retry.focus();
  await user.keyboard('{Enter}');

  await waitFor(() => expect(retry.getAttribute('aria-busy')).toBe('true'));
  expect(screen.getByRole('alert')).toBe(alert);
  expect(document.activeElement).toBe(retry);
});

const slowDown = () => Promise.reject({ code: 'catalog.rate_limited', params: { seconds: 30 }, retryable: true });
const gone = () => Promise.reject({ code: 'catalog.not_found', retryable: false });

/** AniList cannot be asked the first time, and `second` is what comes of pressing Retry. */
const retried = async (second: () => CatalogShow | Promise<CatalogShow>) => {
  let asked = 0;
  installMocks({ catalog_show: listed(unknown, () => (asked++ === 0 ? unreachable() : second())) });
  const user = userEvent.setup();
  const router = openApp('/show/1');
  const retry = within(await screen.findByRole('alert')).getByRole('button', { name: 'Retry' });
  retry.focus();
  await user.keyboard('{Enter}');
  return { router, retry, asked: () => asked };
};

it('asks again by itself after the wait AniList named, under the same message and with no button', async () => {
  // Nothing moves the clock but the test.
  vi.useFakeTimers();
  let asked = 0;
  installMocks({ catalog_show: listed(unknown, () => (asked++ === 0 ? slowDown() : unanswered())) });
  openApp('/show/1');
  const after = (milliseconds: number) => act(() => vi.advanceTimersByTimeAsync(milliseconds));

  await after(100);
  const alert = screen.getByRole('alert');
  expect(within(alert).queryByRole('button')).toBeNull();
  await after(29_000);
  expect(asked).toBe(1);
  await after(1000);

  expect(asked).toBe(2);
  expect(screen.getByRole('alert')).toBe(alert);
});

it('does not show the failure of an earlier visit when the show is opened again', async () => {
  let asked = 0;
  installMocks({ catalog_show: listed(unknown, () => (asked++ === 0 ? unreachable() : unanswered())) });
  const router = openApp('/show/1');
  await screen.findByRole('alert');

  await act(() => router.navigate('/search'));
  await act(() => router.navigate('/show/1'));

  await title('Source name');
  await waitFor(() => expect(asked).toBe(2));
  expect(screen.queryByRole('alert')).toBeNull();
});

it('does not show it either when the page was left while Retry was still asking', async () => {
  const { router } = await retried(unanswered);

  await act(() => router.navigate('/search'));
  await act(() => router.navigate('/show/1'));

  await title('Source name');
  expect(screen.queryByRole('alert')).toBeNull();
});

it.each([
  ['AniList asks to slow down', slowDown],
  ['AniList has the show no more', gone],
  ['the answer comes', () => catalogFixture({ anilist: 1 })],
])('moves the focus from Retry to the heading when %s', async (_, second) => {
  const { retry } = await retried(second);

  await waitFor(() => expect(retry.isConnected).toBe(false));
  expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1 }));
});

it('leaves the focus where it is when it is no longer on Retry', async () => {
  let answer: (show: CatalogShow) => void = () => {};
  const { retry } = await retried(() => new Promise<CatalogShow>((resolve) => (answer = resolve)));
  await waitFor(() => expect(retry.getAttribute('aria-busy')).toBe('true'));
  const search = screen.getByRole('combobox');
  search.focus();

  await act(async () => answer(catalogFixture({ anilist: 1 })));

  await waitFor(() => expect(retry.isConnected).toBe(false));
  expect(document.activeElement).toBe(search);
});

/** Fails to identify a show, which leaves the toast that offers the match. */
async function unidentified() {
  installMocks(scenario(['identify-fails']).answers);
  const user = userEvent.setup();
  const router = openApp('/show/local/9');
  await user.click(await screen.findByRole('button', { name: 'Add to watchlist' }));
  await user.click(await screen.findByRole('menuitemradio', { name: 'Planning' }));
  await screen.findAllByText('Show not identified');
  return { user, router };
}

/**
 * The toast's button, which comes after the header's where the page has one. An error's toast is
 * read out from a region of its own, and the one on screen is hidden from readers until then.
 */
const offeredMatch = (buttons: number) =>
  waitFor(() => {
    const found = screen.getAllByRole('button', { name: 'Match to AniList', hidden: true });
    expect(found).toHaveLength(buttons);
    return found[buttons - 1];
  });

const question = () => screen.findByRole('dialog', { name: 'Is this the right show?' });
const toastGone = () => waitFor(() => expect(screen.queryByText('Show not identified')).toBeNull());

it('offers the match with the toast of a show that cannot be identified', async () => {
  const { user, router } = await unidentified();
  const visit = router.state.location.key;

  await user.click(await offeredMatch(2));

  expect(await question()).toBeTruthy();
  expect(router.state.location.key).toBe(visit);
  await toastGone();
});

it('leads from that toast to the show with the question open, when its page has been left', async () => {
  const { user, router } = await unidentified();
  await act(() => router.navigate('/search'));

  await user.click(await offeredMatch(1));

  expect(await question()).toBeTruthy();
  expect(router.state.location.pathname).toBe('/show/local/9');
  await toastGone();
});

it('opens the question from that toast on the page the show has again', async () => {
  const { user, router } = await unidentified();
  await act(() => router.navigate('/search'));
  await act(() => router.navigate('/show/local/9'));
  await screen.findByRole('button', { name: 'Add to watchlist' });
  const visit = router.state.location.key;

  await user.click(await offeredMatch(2));

  expect(await question()).toBeTruthy();
  expect(router.state.location.key).toBe(visit);
});

it('keeps the menu of a row apart from its context menu, so that one is open at a time', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp('/show/1');
  const [first] = await rows();
  await user.click(within(first).getByRole('button', { name: 'Options for episode 1' }));
  const inside = await screen.findByRole('menu');

  await waitFor(() => expect(inside.contains(document.activeElement)).toBe(true));
  await user.keyboard('{ArrowDown}{Shift>}{F10}{/Shift}');

  // Not a second menu at the item, with the same entries.
  expect(screen.getByRole('menu')).toBe(inside);
});

it('keeps the menu of the web view away from an open menu', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp('/show/1');
  const [first] = await rows();

  await user.click(within(first).getByRole('button', { name: 'Options for episode 1' }));
  expect(fireEvent.contextMenu(await screen.findByRole('menu'))).toBe(false);
  await user.keyboard('{Escape}');
  await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());

  fireEvent.contextMenu(playButton(first));
  expect(fireEvent.contextMenu(await screen.findByRole('menu'))).toBe(false);
});

/** The players of the mocks, with another one as what a play would use. */
const used = (backend: string) => () => backendsFixture.map((one) => ({ ...one, used: one.backend === backend }));
const playMenu = async (user: ReturnType<typeof userEvent.setup>) => {
  await user.click(await screen.findByRole('button', { name: 'More ways to play' }));
  return screen.findByRole('menu');
};

it('plays with a player that is picked, for this play only', async () => {
  const play = vi.fn(() => 1);
  installMocks({ player_play: play });
  const user = userEvent.setup();
  openApp('/show/1');

  const menu = await playMenu(user);
  await user.click(await within(menu).findByRole('menuitem', { name: 'VLC' }));

  await waitFor(() => expect(play).toHaveBeenCalledTimes(1));
  expect(request(play).request).toMatchObject({ episode: '2', start: 'resume', backend: 'vlc', queue: [] });
});

it('offers the only player there is where a play would not use it', async () => {
  const only = backendsFixture.map((one) => ({ ...one, available: one.backend === 'syncplay', used: false }));
  installMocks({ player_list_backends: () => only });
  const user = userEvent.setup();
  openApp('/show/1');

  const menu = await playMenu(user);

  expect(await within(menu).findByRole('menuitem', { name: 'Syncplay' })).toBeTruthy();
});

it('plays a range of the list from its first episode', async () => {
  const play = vi.fn(() => 1);
  installMocks({ player_play: play });
  const user = userEvent.setup();
  openApp('/show/1');

  const menu = await playMenu(user);
  const item = within(menu).getByRole('menuitem', { name: 'Play a range…' });
  await waitFor(() => expect(item.getAttribute('aria-disabled')).not.toBe('true'));
  await user.click(item);
  const dialog = await screen.findByRole('dialog', { name: 'Play a range' });
  await expectAccessible(dialog);
  const from = within(dialog).getByRole('textbox', { name: 'First episode' });
  const to = within(dialog).getByRole('textbox', { name: 'Last episode' });
  expect(from).toHaveProperty('value', '2');
  expect(to).toHaveProperty('value', episodesFixture.at(-1));

  // Nothing is wrong with a field that is still empty, though nothing can be played yet.
  await user.clear(to);
  expect(within(dialog).queryByRole('alert')).toBeNull();
  expect(within(dialog).getByRole('button', { name: 'Play' })).toHaveProperty('disabled', true);
  await user.type(to, '1');
  expect(dialog.textContent).toContain('Choose episode 2 or a later one.');
  expect(within(dialog).getByRole('button', { name: 'Play' })).toHaveProperty('disabled', true);
  await user.clear(to);
  await user.type(to, '9');
  expect(dialog.textContent).toContain('There is no episode 9 in this list.');
  await user.clear(to);
  await user.type(to, '3');
  await user.click(within(dialog).getByRole('button', { name: 'Play' }));

  await waitFor(() => expect(play).toHaveBeenCalledTimes(1));
  expect(request(play).request).toMatchObject({ episode: '2', start: 'beginning', queue: ['2', '2.5', '3'] });
});

it('says why a range cannot be played with the player in use, where it can be reached', async () => {
  installMocks({ player_list_backends: used('vlc') });
  const user = userEvent.setup();
  openApp('/show/1');

  const menu = await playMenu(user);
  const item = within(menu).getByRole('menuitem', { name: 'Play a range…' });
  await waitFor(() => expect(item.getAttribute('aria-describedby')).toBeTruthy());
  expect(item.getAttribute('aria-disabled')).toBe('true');
  expect(document.getElementById(item.getAttribute('aria-describedby')!)?.textContent).toBe(
    'Not available in VLC. Switch to mpv.',
  );
  await user.keyboard('{ArrowDown}{ArrowDown}');
  expect(document.activeElement).toBe(item);
  await user.keyboard('{Enter}');

  expect(screen.queryByRole('dialog')).toBeNull();
});

it('marks what is downloaded or waiting, and does not offer to download it again', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp('/show/1');

  const [first, , , fourth] = await rows();
  await waitFor(() => expect(first.textContent).toContain('Downloaded'));
  // The file of the fourth is gone, and its download waits.
  expect(fourth.textContent).toContain('In the download queue');
  await user.click(within(first).getByRole('button', { name: 'Options for episode 1' }));
  const item = await screen.findByRole('menuitem', { name: 'Download…' });
  expect(item.getAttribute('aria-disabled')).toBe('true');
});

it('keeps a possibly incomplete episode in that list while it is fetched again', async () => {
  const files = [downloadedFileFixture(1, { incomplete: { found_s: 60, expected_s: 1440 } })];
  installMocks({
    ...downloadsMock([downloadFixture(1, { state: 'queued' })], { files }),
    engine_episodes: () => Promise.reject({ code: 'engine.network', retryable: true }),
  });
  openApp('/show/1');

  await screen.findByText(/These are the downloaded episodes/);
  await waitFor(async () => expect((await rows())[0]!.textContent).toContain('In the download queue'));
  // Both are said: what the file that is here may be, and that another is on its way.
  expect((await rows())[0]!.textContent).toContain('Possibly incomplete');
  expect(await rows()).toHaveLength(1);
});

it('lists the downloaded episodes where the source cannot be reached', async () => {
  const play = vi.fn(() => 1);
  installMocks({ ...scenario(['offline']).answers, player_play: play });
  const user = userEvent.setup();
  openApp('/show/1');

  const note = await screen.findByText(/These are the downloaded episodes/);
  const listed = await rows();
  expect(listed).toHaveLength(2);
  expect(within(note.parentElement!).getByRole('button', { name: 'Retry' })).toBeTruthy();
  await expectAccessible();
  await user.click(playButton(listed[0]));
  await waitFor(() => expect(play).toHaveBeenCalledTimes(1));
});
