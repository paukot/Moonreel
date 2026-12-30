// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { commands } from '.';
import type { PlaybackRequest } from '../bindings/PlaybackRequest';
import { onHostEvent } from '../events';
import { installMocks } from '../mocks';

const request: PlaybackRequest = {
  show: { anilist: 1 },
  title: 'The Lantern Keeper',
  episode: '2.5',
  mode: 'sub',
  quality: 'best',
  start: 'resume',
  backend: null,
  queue: [],
};

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
  clearMocks();
});

it('sends the arguments under the names the host expects', async () => {
  const sent: unknown[] = [];
  mockIPC((command, args) => {
    sent.push([command, args]);
    return null;
  });

  await commands.player_play(request);
  await commands.player_command({ seek_to: 12 });

  expect(sent).toEqual([
    ['player_play', { request }],
    ['player_command', { command: { seek_to: 12 } }],
  ]);
});

describe('the made-up session', () => {
  it('plays through to the next episode and ends after the last', async () => {
    installMocks();
    const seen: string[] = [];
    await onHostEvent('moonreel://player/state', ({ episode, state }) => {
      const line = `${episode} ${state}`;
      if (seen.at(-1) !== line) seen.push(line);
    });
    const offered = vi.fn();
    await onHostEvent('moonreel://player/next-offer', offered);
    const changed = vi.fn();
    await onHostEvent('moonreel://library/changed', changed);

    expect(await commands.player_state()).toBeNull();
    expect(await commands.player_play(request)).toBe(1);
    await vi.advanceTimersByTimeAsync(300_000);

    expect(seen).toEqual([
      ...['2.5 resolving', '2.5 loading', '2.5 playing', '2.5 ended'],
      ...['3 resolving', '3 loading', '3 playing', '3 idle'],
    ]);
    expect(offered).toHaveBeenCalledExactlyOnceWith({ episode: '3', seconds: 8, queued: null });
    expect(changed).toHaveBeenCalledTimes(2);
  });

  it('follows commands', async () => {
    installMocks();
    await commands.player_play(request);
    await vi.advanceTimersByTimeAsync(1500);

    await commands.player_command('pause');
    await commands.player_command({ seek_to: 40 });
    await vi.advanceTimersByTimeAsync(5000);
    expect(await commands.player_state()).toMatchObject({ state: 'paused', position: 40 });

    await commands.player_command('resume');
    await vi.advanceTimersByTimeAsync(2000);
    expect(await commands.player_state()).toMatchObject({ state: 'playing', position: 42 });

    await commands.player_command('stop');
    await vi.advanceTimersByTimeAsync(5000);
    expect(await commands.player_state()).toMatchObject({ state: 'idle', position: 42 });
  });
});
