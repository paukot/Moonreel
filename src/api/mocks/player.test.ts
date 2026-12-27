// SPDX-License-Identifier: GPL-3.0-or-later
// The mock player behaves as the host does where the interface is built against it.
import { clearMocks } from '@tauri-apps/api/mocks';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '.';
import type { PlaybackRequest } from '../bindings/PlaybackRequest';
import { playerCommands } from '../commands/player';

afterEach(() => {
  clearMocks();
  vi.useRealTimers();
});

it('keeps the skip offer while paused', async () => {
  vi.useFakeTimers();
  installMocks();
  await playerCommands.player_play({
    show: { anilist: 1 },
    title: 'A show',
    episode: '1',
    mode: 'sub',
    quality: 'best',
    start: 'beginning',
    backend: null,
    queue: [],
  });
  // Found, loaded, and six seconds in: the intro begins at five.
  await vi.advanceTimersByTimeAsync(7400);

  await playerCommands.player_command('pause');

  const session = await playerCommands.player_state();
  expect(session?.state).toBe('paused');
  expect(session?.skip_offer?.kind).toBe('op');
});

const request: PlaybackRequest = {
  show: { anilist: 1 },
  title: 'A show',
  episode: '2',
  mode: 'sub',
  quality: 'best',
  start: 'beginning',
  backend: null,
  queue: [],
};

it('ends a range that Next leaves', async () => {
  vi.useFakeTimers();
  installMocks();
  await playerCommands.player_play({ ...request, queue: ['2', '2.5'] });

  await playerCommands.player_command('next');
  expect((await playerCommands.player_state())?.range).toEqual({ first: '2', last: '2.5' });
  await playerCommands.player_command('next');

  expect(await playerCommands.player_state()).toMatchObject({ episode: '3', range: null });
});

it('takes no answer to the question for a no', async () => {
  vi.useFakeTimers();
  installMocks();
  await playerCommands.player_play({ ...request, backend: 'vlc' });
  await vi.advanceTimersByTimeAsync(5000);
  await playerCommands.player_command('stop');
  expect((await playerCommands.player_state())?.asks_if_watched).toBe(true);

  await vi.advanceTimersByTimeAsync(30_000);

  expect(await playerCommands.player_state()).toMatchObject({ state: 'idle', asks_if_watched: false });
});
