// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { catalogFixture } from '../../api/mocks/catalog';
import { episodesFixture } from '../../api/mocks/engine';
import { scenario } from '../../api/mocks/scenarios';
import { settingsFixture } from '../../api/mocks/settings';
import { usePlayerStore } from '../../features/player/store';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => {
  clearMocks();
  vi.useRealTimers();
});

const title = (name: string) => screen.findByRole('heading', { level: 1, name });
const rows = async () => within(await screen.findByRole('list', { name: 'Episodes' })).getAllByRole('listitem');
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
  expect(screen.getByText('4 available')).toBeTruthy();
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
  });
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('asks where to start an episode that was left in the middle', async () => {
  const play = vi.fn(() => 1);
  installMocks({ player_play: play });
  const user = userEvent.setup();
  openApp('/show/1');

  await user.click(within((await rows())[1]).getByRole('button'));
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
  await user.click(within((await rows())[1]).getByRole('button'));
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

  await user.click(within((await rows())[1]).getByRole('button'));

  await waitFor(() => expect(request(play).request.start).toBe(start));
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('does not ask about an episode with nothing to resume', async () => {
  const play = vi.fn(() => 1);
  installMocks({ player_play: play });
  const user = userEvent.setup();
  openApp('/show/1');

  await user.click(within((await rows())[2]).getByRole('button'));

  await waitFor(() => expect(request(play).request.start).toBe('beginning'));
});

it('asks for the list again when told to, past the cache', async () => {
  const asked = vi.fn(({ refresh }: Record<string, unknown>) => (refresh ? ['1'] : episodesFixture));
  installMocks({ engine_episodes: asked });
  const user = userEvent.setup();
  openApp('/show/1');
  await rows();

  await user.click(screen.getByRole('button', { name: 'Refresh the episode list' }));

  expect(await screen.findByText('1 available')).toBeTruthy();
  expect(asked).toHaveBeenLastCalledWith({ show: { anilist: 1 }, mode: 'sub', refresh: true });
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
  const { answers } = scenario(['modes']);
  installMocks(answers);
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
    engine_episodes: () => (online ? episodesFixture : Promise.reject({ code: 'engine.network', retryable: true })),
  });
  const user = userEvent.setup();
  openApp('/show/1');

  expect(await screen.findByText(/Could not reach the source/)).toBeTruthy();
  online = true;
  await user.click(screen.getByRole('button', { name: 'Retry' }));

  expect(await rows()).toHaveLength(4);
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
  expect(drawn[0].getAttribute('aria-setsize')).toBe('1100');
});

it('goes to search for an address that names no show', async () => {
  installMocks();
  const router = openApp('/show/nothing');

  await waitFor(() => expect(router.state.location.pathname).toBe('/search'));
});
