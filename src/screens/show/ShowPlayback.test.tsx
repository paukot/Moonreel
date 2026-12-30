// SPDX-License-Identifier: GPL-3.0-or-later
// What the show page asks of the player beyond a play: a shuffle, the queue, and what is kept per show.
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { playingFixture } from '../../api/mocks/player';
import type { QueueItem } from '../../api/bindings/QueueItem';
import { openApp } from '../../test/app';

afterEach(clearMocks);

it('shuffles all episodes on the computer: one is played, and the others wait', async () => {
  const play = vi.fn((_: { request: { episode: string } }) => 1);
  const sent = vi.fn((_: { command: 'queue_clear' | { queue_last: QueueItem[] } }) => null);
  installMocks({ player_play: play as never, player_command: sent as never });
  const user = userEvent.setup();
  openApp('/show/1');
  await user.click(await screen.findByRole('button', { name: 'More ways to play' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Shuffle' }));

  await waitFor(() => expect(sent).toHaveBeenCalledTimes(2));
  const [clear, rest] = sent.mock.calls.map(([{ command }]) => command);
  expect(clear).toBe('queue_clear');
  const waiting = typeof rest === 'object' ? rest.queue_last.map((item) => item.episode) : [];
  const first = play.mock.calls[0]![0].request.episode;
  expect([first, ...waiting].sort()).toEqual(['1', '2', '3', '4']);
});

it('has the queue in the menu of an episode only while something plays', async () => {
  const sent = vi.fn(() => null);
  installMocks({ player_state: () => playingFixture, player_command: sent });
  const user = userEvent.setup();
  openApp('/show/1');
  const row = await screen.findByRole('button', { name: /First light/ });
  await user.pointer({ keys: '[MouseRight]', target: row });
  await user.click(await screen.findByRole('menuitem', { name: 'Play next' }));
  expect(sent).toHaveBeenCalledWith({
    command: { queue_next: [expect.objectContaining({ show: { anilist: 1 }, episode: '1' })] },
  });
  expect(await screen.findByText('The Lantern Keeper, episode 1, plays next.')).toBeTruthy();
});

it('forgets the tracks and speed of a show that has its own', async () => {
  let own: object | null = { audio: null, subtitles: 'off', subtitle_delay: null, speed: 1.25 };
  // The menu asks again each time it opens.
  const forget = vi.fn(() => (own = null));
  installMocks({
    player_show_playback: () => own,
    player_forget_playback: forget,
  });
  const user = userEvent.setup();
  openApp('/show/1');
  await user.click(await screen.findByRole('button', { name: 'More' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Forget tracks and speed' }));
  expect(forget).toHaveBeenCalledWith({ anilistId: 1 });

  await user.click(screen.getByRole('button', { name: 'More' }));
  await screen.findByRole('menuitem', { name: 'Copy title' });
  expect(screen.queryByRole('menuitem', { name: 'Forget tracks and speed' })).toBeNull();
});
