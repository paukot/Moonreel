// SPDX-License-Identifier: GPL-3.0-or-later
// The mock player behaves as the host does where the interface is built against it.
import { clearMocks } from '@tauri-apps/api/mocks';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '.';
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
