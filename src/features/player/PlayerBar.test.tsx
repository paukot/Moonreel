// SPDX-License-Identifier: GPL-3.0-or-later
// The now-playing bar, told of a session by the host and telling it what was pressed.
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, onTestFinished, vi } from 'vitest';
import type { PlayerSnapshot } from '../../api/bindings/PlayerSnapshot';
import { installMocks, type Answers } from '../../api/mocks';
import { downloadsMock } from '../../api/mocks/downloads';
import { backendsFixture, playingFixture } from '../../api/mocks/player';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => clearMocks());

/** The app at `path`, with what the bar sends to the host. */
async function open(answers: Answers = {}, path = '/show/1') {
  const command = vi.fn<(args: Record<string, unknown>) => null>(() => null);
  const play = vi.fn<(args: Record<string, unknown>) => number>(() => 1);
  const state = vi.fn(answers.player_state ?? (() => null));
  installMocks({ player_command: command, player_play: play, ...answers, player_state: state });
  const router = openApp(path);
  await screen.findByRole('heading', { level: 1 });
  // It is asked for once the events are heard.
  await waitFor(() => expect(state).toHaveBeenCalled());
  const sent = () => command.mock.calls.map(([args]) => args.command);
  return { router, play, sent, user: userEvent.setup() };
}

const tell = (change: Partial<PlayerSnapshot> = {}) =>
  act(() => emit('moonreel://player/state', { ...playingFixture, ...change }));
const bar = () => screen.getByRole('region', { name: 'Now playing' });
const press = (name: string) => within(bar()).getByRole('button', { name });
const failure = (code: string, more: Partial<PlayerSnapshot> = {}, params?: Record<string, string>) =>
  tell({ state: 'error', error: { code, params, retryable: true }, ...more });

it('tells the toasts how tall it is, and takes that back as it goes', async () => {
  // Two rows of it, as there is no layout here to measure.
  const height = vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(104);
  onTestFinished(() => height.mockRestore());
  const told = () => document.documentElement.style.getPropertyValue('--now-playing-height');
  await open();
  expect(told()).toBe('');

  await tell();
  await screen.findByRole('region', { name: 'Now playing' });
  expect(told()).toBe('104px');

  await tell({ state: 'idle' });
  await waitFor(() => expect(screen.queryByRole('region', { name: 'Now playing' })).toBeNull());
  expect(told()).toBe('');
});

it('is there while a session is', async () => {
  await open();
  expect(screen.queryByRole('region', { name: 'Now playing' })).toBeNull();

  await tell();
  await screen.findByRole('region', { name: 'Now playing' });
  expect(bar().textContent).toContain('00:42');
  await expectAccessible();
  await tell({ state: 'idle' });

  expect(screen.queryByRole('region', { name: 'Now playing' })).toBeNull();
});

it('finds the session that was running before the page was loaded', async () => {
  await open({ player_state: () => playingFixture });

  expect(await screen.findByRole('region', { name: 'Now playing' })).toBeTruthy();
});

it('sends what is pressed', async () => {
  const { user, sent } = await open();
  await tell();

  await user.click(press('Previous episode'));
  await user.click(press('Pause'));
  await user.click(press('Next episode'));
  await user.click(press('Stop'));
  within(bar()).getByRole('slider', { name: 'Seek' }).focus();
  await user.keyboard('{ArrowRight}');

  expect(sent()).toEqual(['previous', 'toggle_pause', 'next', 'stop', { seek_to: 43 }]);
});

it('has the rest behind one button', async () => {
  const { user, sent, router } = await open({}, '/search');
  await tell();

  await user.click(press('More controls'));
  const more = await screen.findByRole('dialog', { name: 'More controls' });
  await expectAccessible(more);
  await user.click(within(more).getByRole('button', { name: 'Mute' }));
  within(more).getByRole('slider', { name: 'Volume' }).focus();
  await user.keyboard('{ArrowLeft}');
  await user.click(within(more).getByRole('checkbox', { name: 'Subtitles' }));
  await user.click(within(more).getByRole('radio', { name: '720p' }));
  await user.click(within(more).getByRole('radio', { name: '1.5×' }));

  expect(sent()).toEqual([
    { set_muted: true },
    { set_volume: 79 },
    { set_subtitles_visible: false },
    { set_quality: '720' },
    { set_speed: 1.5 },
  ]);

  await user.click(within(more).getByRole('button', { name: 'Episodes' }));
  expect(router.state.location.pathname).toBe('/show/1');
});

it('closes the menu and brings the episodes into view on each press of Episodes', async () => {
  const area = () => screen.getByRole('main');
  // jsdom does not scroll: where the list would be.
  const scrolled = vi.fn(() => {
    area().scrollTop = 270;
  });
  Element.prototype.scrollIntoView = scrolled;
  onTestFinished(() => {
    delete (Element.prototype as { scrollIntoView?: unknown }).scrollIntoView;
  });
  const { user } = await open();
  await screen.findByRole('button', { name: 'Continue Ep 2' });
  await tell();

  for (const times of [1, 2]) {
    area().scrollTop = 5000;
    await user.click(await screen.findByRole('button', { name: 'More controls' }));
    await user.click(await screen.findByRole('button', { name: 'Episodes' }));

    await waitFor(() => expect(scrolled).toHaveBeenCalledTimes(times));
    // Past the frame in which a new screen would be put at its top.
    await act(() => new Promise((done) => requestAnimationFrame(done)));
    expect(area().scrollTop).toBe(270);
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  }
});

it('leaves out what the player cannot do', async () => {
  const { user } = await open();
  await tell({
    capabilities: { ...playingFixture.capabilities, seek: false, volume: false, speed: false, subtitles: false },
  });

  expect(within(bar()).queryByRole('slider')).toBeNull();
  await user.click(press('More controls'));
  const more = await screen.findByRole('dialog', { name: 'More controls' });

  expect(within(more).queryByRole('slider')).toBeNull();
  expect(within(more).queryByRole('checkbox')).toBeNull();
  expect(within(more).queryByRole('radio', { name: '1.5×' })).toBeNull();
});

it('says only where it plays when the player cannot be controlled', async () => {
  await open();
  await tell({ capabilities: { ...playingFixture.capabilities, control: false } });

  expect(bar().textContent).toContain('Playing in mpv');
  expect(within(bar()).getAllByRole('button')).toHaveLength(1);
});

it.each([
  ['resolving', 'Finding the episode…'],
  ['loading', 'Loading the stream…'],
] as const)('says what it is doing while %s, with a way out', async (state, words) => {
  const { user, sent } = await open();
  await tell({ state });

  expect(within(bar()).getByRole('status').textContent).toBe(words);
  await user.click(press('Cancel'));

  expect(sent()).toEqual(['stop']);
});

it('shows the countdown that a reloaded page finds running', async () => {
  const { sent, user } = await open({
    player_state: () => ({ ...playingFixture, state: 'ended', next_offer: { episode: '3', seconds: 4 } }),
  });

  await screen.findByRole('region', { name: 'Now playing' });
  expect(bar().textContent).toContain('Next: Episode 3 in 4');
  await user.click(press('Cancel'));
  expect(sent()).toEqual(['cancel_auto_next']);
});

it('counts down to the next episode', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const { sent } = await open();
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
  await tell({ state: 'ended' });
  await act(() => emit('moonreel://player/next-offer', { episode: '3', seconds: 8 }));

  expect(bar().textContent).toContain('Next: Episode 3 in 8');
  await act(() => vi.advanceTimersByTimeAsync(3000));
  expect(bar().textContent).toContain('Next: Episode 3 in 5');

  await user.click(press('Play now'));
  await user.click(press('Cancel'));
  expect(sent()).toEqual(['next', 'cancel_auto_next']);
});

it.each(['beginning', 'resume', { seconds: 1320 }] as const)('tries again with the start %j', async (start) => {
  const { user, play } = await open();
  await user.click(await screen.findByRole('button', { name: 'Continue Ep 2' }));
  await failure('player.stream_failed', { start });

  await user.click(press('Retry'));

  await waitFor(() => expect(play).toHaveBeenCalledTimes(2));
  expect(play.mock.calls[1][0].request).toMatchObject({ episode: '2', start });
});

it('moves to the show’s AniList address once a play has named it', async () => {
  const { user, router } = await open({}, '/show/local/7');
  await user.click(await screen.findByRole('button', { name: 'Play Ep 1' }));

  await tell({ anilist_id: 1, episode: '1' });

  await waitFor(() => expect(router.state.location.pathname).toBe('/show/1'));
});

it('offers the other version where one is missing', async () => {
  // Nothing of the show is on this computer.
  const { user, play } = await open(downloadsMock([], { files: [] }));
  await user.click(await screen.findByRole('button', { name: 'Continue Ep 2' }));
  await failure('engine.no_sources', { mode: 'dub', start: 'beginning' }, { mode: 'dub' });

  expect(within(bar()).queryByRole('button', { name: 'Retry' })).toBeNull();
  await user.click(press('Play sub'));

  await waitFor(() => expect(play).toHaveBeenCalledTimes(2));
  expect(play.mock.calls[1][0].request).toMatchObject({ mode: 'sub', start: 'beginning' });
});

it('leads back to search when the results have moved', async () => {
  const { user, router, sent } = await open();
  await failure('engine.result_shifted');

  await user.click(press('Search again'));

  expect(router.state.location.search).toBe('?q=The+Lantern+Keeper');
  expect(sent()).toEqual(['stop']);
});

it.each([
  [{ reason: 'not_installed', command: 'sudo apt install mpv', family: 'debian' }, 'sudo apt install mpv'],
  [{ reason: 'not_installed' }, 'Install mpv with your system’s software manager.'],
  [{ reason: 'too_old' }, 'The installed mpv is too old.'],
  [{ reason: 'not_started' }, 'The installed mpv did not start.'],
  [{ reason: 'flatpak_missing' }, 'Moonreel is set to use the Flatpak of mpv, which is not installed.'],
])('says what is wrong when no player starts: %j', async (params, words) => {
  await open();
  await failure('player.no_backend', {}, params);

  expect(bar().textContent?.replace("'", '’')).toContain(words);
  expect(press('Retry')).toBeTruthy();
});

it('can be dismissed after an error', async () => {
  const { user, sent } = await open();
  await failure('player.stream_failed');

  await user.click(press('Dismiss'));

  expect(sent()).toEqual(['stop']);
});

it.each(['engine.invalid_episode', 'engine.episode_not_released'])(
  'asks for the episodes again after %s',
  async (code) => {
    const episodes = vi.fn<(args: Record<string, unknown>) => string[]>(() => ['1', '2']);
    const { user } = await open({ engine_episodes: episodes });
    await user.click(await screen.findByRole('button', { name: 'Continue Ep 2' }));

    await failure(code);

    await waitFor(() => expect(episodes.mock.calls.at(-1)?.[0]).toMatchObject({ refresh: true }));
    // Nobody has asked for it, so no new engine is tested behind it.
    expect(episodes.mock.calls.at(-1)?.[0]).not.toHaveProperty('byUser');
  },
);

it('says once per episode that it plays another quality than the session wants', async () => {
  // The setting says best: the user has picked another for this session.
  await open();
  await tell({ quality_wanted: '1080', quality: '720p', quality_fallback: true });
  await tell({ quality_wanted: '1080', quality: '720p', quality_fallback: true, position: 43 });

  expect(await screen.findByText('1080p is not available. Playing 720p.')).toBeTruthy();
  expect(screen.getAllByText('Another quality')).toHaveLength(1);
});

const intro = { kind: 'op', start: 20, end: 80 } as const;
const outro = { kind: 'mixed_ed', start: 80, end: 90 } as const;

/** The bar while the host offers to skip the intro. */
async function offered(path?: string) {
  const app = await open({}, path);
  await tell({ segments: [intro, outro], skip_offer: intro });
  await screen.findByRole('region', { name: 'Now playing' });
  return app;
}

it('offers to skip for as long as the host does', async () => {
  const { user, sent } = await open();
  await tell({ segments: [intro] });
  await screen.findByRole('region', { name: 'Now playing' });
  const announced = () => within(bar()).getByRole('status').textContent;
  expect(within(bar()).queryByRole('button', { name: 'Skip intro' })).toBeNull();
  expect(announced()).toBe('');

  await tell({ segments: [intro], skip_offer: intro });
  expect(announced()).toBe('The intro can be skipped.');
  await expectAccessible();
  await user.click(press('Skip intro'));

  expect(sent()).toEqual(['skip_segment']);
  await tell({ segments: [intro, outro], skip_offer: outro });
  expect(press('Skip outro')).toBeTruthy();
  await tell({ segments: [intro, outro], skip_offer: { kind: 'recap', start: 0, end: 30 } });
  expect(press('Skip recap')).toBeTruthy();
});

it('says where on the seek bar the segments are', async () => {
  await offered();

  const slider = within(bar()).getByRole('slider', { name: 'Seek' });
  const described = document.getElementById(slider.getAttribute('aria-describedby') ?? '');
  expect(described?.textContent).toBe(
    'Intro from 20 seconds to 1 minute, 20 seconds. Outro from 1 minute, 20 seconds to 1 minute, 30 seconds.',
  );
});

it('offers to skip in the menu of the other controls too', async () => {
  const { user, sent } = await offered();

  await user.click(press('More controls'));
  const more = await screen.findByRole('dialog', { name: 'More controls' });
  await expectAccessible(more);
  await user.click(within(more).getByRole('button', { name: 'Skip intro' }));

  expect(sent()).toEqual(['skip_segment']);
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
});

it('keeps the focus in the bar when the offer goes from under it', async () => {
  await offered();

  press('Skip intro').focus();
  await tell({ segments: [intro] });

  await waitFor(() => expect(document.activeElement).toBe(press('Pause')));
});

it('does not toggle pause with the key that skipped the intro and is still held', async () => {
  const { sent } = await offered();
  press('Skip intro').focus();
  await tell({ segments: [intro] });
  await waitFor(() => expect(document.activeElement).toBe(press('Pause')));

  // A key that is not prevented clicks the button it is on.
  expect(fireEvent.keyDown(press('Pause'), { key: 'Enter', repeat: true })).toBe(false);
  expect(fireEvent.keyDown(press('Pause'), { key: 'Enter' })).toBe(true);
  // Quick clicks on Pause itself all count.
  fireEvent.click(press('Pause'), { detail: 2 });
  expect(sent()).toEqual(['toggle_pause']);
});

it('gives the focus to Play now when skipping has ended the episode', async () => {
  await offered();

  press('Skip intro').focus();
  await tell({ state: 'ended' });
  await act(() => emit('moonreel://player/next-offer', { episode: '3', seconds: 8 }));

  await waitFor(() => expect(document.activeElement).toBe(press('Play now')));
});

/** The countdown, as it is after [Skip outro] has ended the episode. */
async function countingDown() {
  const app = await offered();
  await tell({ state: 'ended' });
  await act(() => emit('moonreel://player/next-offer', { episode: '3', seconds: 8 }));
  return app;
}

it('starts nothing with the second click of the one that skipped the outro', async () => {
  const { sent } = await countingDown();

  fireEvent.click(press('Play now'), { detail: 2 });
  expect(sent()).toEqual([]);

  fireEvent.click(press('Play now'), { detail: 1 });
  expect(sent()).toEqual(['next']);
});

it('starts nothing with a key that is still held', async () => {
  await countingDown();

  // A key that is not prevented clicks the button it is on.
  expect(fireEvent.keyDown(press('Play now'), { key: 'Enter', repeat: true })).toBe(false);
  expect(fireEvent.keyDown(press('Play now'), { key: 'Enter' })).toBe(true);
  // A held Tab goes on to the next control.
  expect(fireEvent.keyDown(press('Play now'), { key: 'Tab', repeat: true })).toBe(true);
});

it('does not end the session with a second press of Enter on Next', async () => {
  const { user, sent } = await offered();

  press('Next episode').focus();
  await user.keyboard('{Enter}');
  await tell({ state: 'resolving' });
  const words = within(bar()).getByText('Finding the episode…');
  await waitFor(() => expect(document.activeElement).toBe(words));
  await expectAccessible();
  await user.keyboard('{Enter}');

  expect(sent()).toEqual(['next']);
  await tell({ state: 'loading' });
  expect(document.activeElement?.textContent).toBe('Loading the stream…');
  await tell();
  await waitFor(() => expect(document.activeElement).toBe(press('Pause')));
});

it('leaves the focus where the user has taken it', async () => {
  await offered();
  press('Next episode').focus();
  // Nothing in this state takes the focus, so the bar still waits to give it back.
  await tell({ state: 'error', error: { code: 'player.stream_failed', retryable: true } });
  const elsewhere = screen.getByRole('link', { name: 'Search' });
  elsewhere.focus();
  elsewhere.blur();

  await tell();

  expect(press('Pause')).toBeTruthy();
  expect(document.activeElement).toBe(document.body);
});

it('keeps the place of the offer while the file has segments', async () => {
  await open();
  await tell({ segments: [intro, outro] });
  await screen.findByRole('region', { name: 'Now playing' });
  const kept = () => [...bar().querySelectorAll('button[aria-hidden="true"]')].map((button) => button.textContent);

  expect(kept()).toEqual(['Skip intro', 'Skip outro']);
  expect(within(bar()).queryByRole('button', { name: /^Skip/ })).toBeNull();

  await tell({ segments: [intro, outro], skip_offer: intro });
  expect(kept()).toEqual(['Skip intro', 'Skip outro']);
  expect(press('Skip intro')).toBeTruthy();

  await tell({ segments: [] });
  expect(kept()).toEqual([]);
});

it('keeps the focus in the menu when the offer goes while it is open', async () => {
  const { user } = await offered();
  await user.click(press('More controls'));
  const more = await screen.findByRole('dialog', { name: 'More controls' });

  within(more).getByRole('button', { name: 'Skip intro' }).focus();
  await tell({ segments: [intro] });

  await waitFor(() => expect(more.contains(document.activeElement)).toBe(true));
});

it('asks whether an episode was watched where the player does not say', async () => {
  const { user, sent } = await open();
  await tell({ backend: 'vlc', capabilities: { ...playingFixture.capabilities, control: false } });
  expect((await screen.findByRole('region', { name: 'Now playing' })).textContent).toContain('Playing in VLC');
  press('Stop').focus();

  await tell({ backend: 'vlc', state: 'ended', asks_if_watched: true });

  expect(bar().textContent).toContain('Mark Episode 2 as watched?');
  // Stop had the focus. A second press of the same key must not answer.
  expect(document.activeElement?.textContent).toBe('Mark Episode 2 as watched?');
  // Read from where the focus is, so not said a second time.
  expect(within(bar()).getByRole('status').textContent).toBe('');
  await expectAccessible();
  await user.click(press('Yes'));
  await user.click(press('No'));

  expect(sent()).toEqual([{ answer_watched: true }, { answer_watched: false }]);
});

it('says the question where the focus does not go to it', async () => {
  await open();
  const launched = { backend: 'vlc', capabilities: { ...playingFixture.capabilities, control: false } } as const;
  await tell(launched);
  const region = await screen.findByRole('region', { name: 'Now playing' });
  const said = within(region).getByRole('status');
  expect(said.textContent).toBe('');

  // The player was closed by itself, with the focus elsewhere.
  await tell({ ...launched, state: 'ended', asks_if_watched: true });

  expect(said.isConnected).toBe(true);
  expect(said.textContent).toBe('Mark Episode 2 as watched?');
  await expectAccessible();
});

it('says which range is being played', async () => {
  await open();

  await tell({ range: { first: '1', last: '3' } });

  expect((await screen.findByRole('region', { name: 'Now playing' })).textContent).toContain('Episode 2 · range 1–3');
});

it('offers a player that was not tried where none started', async () => {
  const only = backendsFixture.map((one) => ({ ...one, available: one.backend === 'syncplay', used: false }));
  const { user, play } = await open({ player_list_backends: () => only });
  await failure('player.no_backend');

  await user.click(await screen.findByRole('button', { name: 'Play with…' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Syncplay' }));

  await waitFor(() => expect(play).toHaveBeenCalledTimes(1));
  expect(play.mock.calls[0][0].request).toMatchObject({ episode: '2', backend: 'syncplay' });
});

it('offers another player where one failed', async () => {
  const { user, play } = await open();
  await failure('player.load_failed');

  await user.click(await screen.findByRole('button', { name: 'Play with…' }));
  // Neither the one that failed nor one that is not there.
  expect((await screen.findAllByRole('menuitem')).map((item) => item.textContent)).toEqual(['VLC']);
  await user.click(screen.getByRole('menuitem', { name: 'VLC' }));

  await waitFor(() => expect(play).toHaveBeenCalledTimes(1));
  expect(play.mock.calls[0][0].request).toMatchObject({ episode: '2', backend: 'vlc' });
});

it('offers the downloaded other version, and plays it only when told to', async () => {
  const { user, play } = await open();
  await user.click(await screen.findByRole('button', { name: 'Continue Ep 2' }));
  await failure('engine.network', { mode: 'dub', episode: '2', start: 'beginning' });

  // The source is at fault, not the version, and yet the sub of this episode is here.
  await waitFor(() => expect(press('Play downloaded sub')).toBeTruthy());
  expect(press('Retry')).toBeTruthy();
  expect(play).toHaveBeenCalledTimes(1);
  await user.click(press('Play downloaded sub'));

  await waitFor(() => expect(play).toHaveBeenCalledTimes(2));
  expect(play.mock.calls[1][0].request).toMatchObject({ mode: 'sub', episode: '2' });
});

it('streams instead of a file that is gone', async () => {
  const { user, play } = await open();
  await user.click(await screen.findByRole('button', { name: 'Continue Ep 2' }));
  await failure('player.file_missing', { start: 'resume' });

  await user.click(press('Stream instead'));

  await waitFor(() => expect(play).toHaveBeenCalledTimes(2));
  expect(play.mock.calls[1][0].request).toEqual(play.mock.calls[0][0].request);
});

it('leads to the library where a file does not play', async () => {
  const { user, router } = await open();
  await failure('player.file_failed');

  await user.click(press('Show downloads'));

  expect(router.state.location.pathname).toBe('/downloads/library');
});
