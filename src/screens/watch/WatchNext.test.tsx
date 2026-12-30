// SPDX-License-Identifier: GPL-3.0-or-later
// What comes after an episode: the offer, the queue, the sleep timer and the end of a session.
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import type { PlayerSnapshot } from '../../api/bindings/PlayerSnapshot';
import type { QueueItem } from '../../api/bindings/QueueItem';
import { installMocks } from '../../api/mocks';
import { playingFixture } from '../../api/mocks/player';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(clearMocks);

const second: QueueItem = {
  show: { anilist: 2 },
  title: 'The Lantern Keeper: Second Watch',
  episode: '1',
  mode: 'sub',
  file_id: 201,
};
const over = { state: 'idle', ending: 'finished' } as const;

/** Opens the watch page around `snapshot`, and hands back what the page sends. */
function watch(snapshot: Partial<PlayerSnapshot>, answers = {}) {
  const sent = vi.fn((_: unknown) => null);
  const play = vi.fn((_: unknown) => 2);
  installMocks({
    player_state: () => ({ ...playingFixture, ...snapshot }),
    player_command: sent,
    player_play: play,
    ...answers,
  });
  return { sent, play, router: openApp('/watch'), user: userEvent.setup() };
}

it('offers the next episode with its picture and name, once for a screen reader', async () => {
  const { sent, user } = watch({ state: 'ended' });
  await screen.findByRole('heading', { level: 1, name: 'The Lantern Keeper' });
  await act(() => emit('moonreel://player/next-offer', { episode: '3', seconds: 8, queued: null }));

  const card = await screen.findByRole('region', { name: 'Up next' });
  expect(await within(card).findByText('A name in the book')).toBeTruthy();
  expect(within(card).getByRole('status').textContent).toBe('Next: Episode 3 in 8');
  await user.click(within(card).getByRole('button', { name: 'Play now' }));
  expect(sent).toHaveBeenCalledWith({ command: 'next' });
  await user.click(within(card).getByRole('button', { name: 'Cancel' }));
  expect(sent).toHaveBeenCalledWith({ command: 'cancel_auto_next' });
});

it('names the show of an episode that comes from the queue', async () => {
  watch({ state: 'ended' });
  await screen.findByRole('heading', { level: 1, name: 'The Lantern Keeper' });
  await act(() => emit('moonreel://player/next-offer', { episode: '1', seconds: 8, queued: second }));
  const card = await screen.findByRole('region', { name: 'Up next' });
  expect(within(card).getByText(second.title)).toBeTruthy();
});

it('lists the queue, and plays, removes and clears it', async () => {
  const { sent, user } = watch({ queue: [{ id: 4, item: second }] });
  const queue = await screen.findByRole('region', { name: 'Queue' });
  await expectAccessible();

  await user.click(within(queue).getByRole('button', { name: /^Episode 1/ }));
  await user.click(within(queue).getByRole('button', { name: `Remove ${second.title}, episode 1, from the queue` }));
  await user.click(within(queue).getByRole('button', { name: 'Clear' }));
  expect(sent.mock.calls.map(([args]) => args)).toEqual(
    expect.arrayContaining([
      { command: { queue_play: 4 } },
      { command: { queue_remove: 4 } },
      { command: 'queue_clear' },
    ]),
  );
});

it('sets the sleep timer, and says when it stops', async () => {
  const { sent, user } = watch({});
  await user.click(await screen.findByRole('button', { name: 'Sleep timer' }));
  await user.click(await screen.findByRole('menuitemradio', { name: 'After this episode' }));
  expect(sent).toHaveBeenCalledWith({ command: { set_sleep_timer: 'episode' } });

  await act(() => emit('moonreel://player/state', { ...playingFixture, sleep: { minutes: 12 } }));
  await user.click(await screen.findByRole('button', { name: 'Sleep timer: 12 min left' }));
  await user.click(await screen.findByRole('menuitemradio', { name: 'Off' }));
  expect(sent).toHaveBeenCalledWith({ command: { set_sleep_timer: null } });
});

it('looks at another season, plays from it and adds from it to the queue', async () => {
  const { sent, play, user } = watch({});
  await user.click(await screen.findByRole('combobox', { name: 'Season' }));
  await user.click(await screen.findByRole('option', { name: second.title }));

  const episodes = screen.getByRole('region', { name: 'Episodes' });
  // The second season has five episodes on the computer, and the first has four.
  const fifth = await within(episodes).findByRole('button', { name: /Episode 5/ });
  await user.pointer({ keys: '[MouseRight]', target: fifth });
  await user.click(await screen.findByRole('menuitem', { name: 'Add to queue' }));
  expect(sent).toHaveBeenCalledWith({
    command: { queue_last: [expect.objectContaining({ show: { anilist: 2 }, episode: '5' })] },
  });

  await user.click(fifth);
  await waitFor(() =>
    expect(play).toHaveBeenCalledWith({
      request: expect.objectContaining({ show: { anilist: 2 }, title: second.title, episode: '5' }) as unknown,
    }),
  );
});

it('ends with the next episode where it does not start by itself', async () => {
  const { play, user } = watch({ ...over, episode: '2' });
  expect(await screen.findByText('You watched Episode 2.')).toBeTruthy();
  await user.click(await screen.findByRole('button', { name: 'Play episode 3' }));
  await waitFor(() => expect(play).toHaveBeenCalledOnce());
});

it('ends a show with its next season on the computer', async () => {
  const { play, user } = watch({ ...over, episode: '4' });
  expect(await screen.findByRole('heading', { name: 'Next season' })).toBeTruthy();
  await expectAccessible();
  await user.click(screen.getByRole('button', { name: 'Play episode 1' }));
  await waitFor(() =>
    expect(play).toHaveBeenCalledWith({ request: expect.objectContaining({ show: { anilist: 2 } }) as unknown }),
  );
});

it('ends a show without a next season with three others', async () => {
  watch({ ...over, episode: '4' }, { local_availability: () => [] });
  const others = await screen.findByRole('region', { name: 'More like this' });
  expect(within(others).getAllByRole('listitem')).toHaveLength(3);
  expect(screen.queryByRole('heading', { name: 'Next season' })).toBeNull();
});

it('goes on where the sleep timer stopped it', async () => {
  const { play, user } = watch({ state: 'idle', ending: 'asleep', episode: '2' });
  expect(await screen.findByText('The sleep timer stopped Episode 2.')).toBeTruthy();
  await user.click(await screen.findByRole('button', { name: 'Play episode 2' }));
  await waitFor(() =>
    expect(play).toHaveBeenCalledWith({
      request: expect.objectContaining({ episode: '2', start: 'resume' }) as unknown,
    }),
  );
});
