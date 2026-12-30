// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => clearMocks());

const title = (name: string) => screen.findByRole('heading', { level: 1, name });
const rows = async () => within(await screen.findByRole('list', { name: 'Episodes' })).getAllByRole('listitem');

it('shows local episodes, tags, extras, and Reveal in folder for a matched local show', async () => {
  const reveal = vi.fn(() => null);
  installMocks({
    local_reveal_file: reveal,
    local_show_files: () => [
      {
        id: 101,
        group_id: 1,
        anilist_id: 999,
        path: '/mnt/anime/Lantern/ep01.mkv',
        size_bytes: 850_000_000,
        mtime_unix: 1_735_000_000,
        episode: '1',
        episode_sort: 1,
        kind: 'episode',
        variant: null,
        sidecar_path: null,
        resolution: '1080p',
        audio_tags: 'Dual Audio',
        video_codec: 'HEVC',
        release_group: 'EMBER',
        missing: false,
        added_at: 1_735_000_000,
      },
      {
        id: 102,
        group_id: 1,
        anilist_id: 999,
        path: '/mnt/anime/Lantern/ep02.mkv',
        size_bytes: 850_000_000,
        mtime_unix: 1_735_000_000,
        episode: '2',
        episode_sort: 2,
        kind: 'episode',
        variant: null,
        sidecar_path: null,
        resolution: '1080p',
        audio_tags: 'Dual Audio',
        video_codec: 'HEVC',
        release_group: 'EMBER',
        missing: false,
        added_at: 1_735_000_000,
      },
      {
        id: 103,
        group_id: 1,
        anilist_id: 999,
        path: '/mnt/anime/Lantern/Extras/NCOP.mkv',
        size_bytes: 120_000_000,
        mtime_unix: 1_735_000_000,
        episode: null,
        episode_sort: null,
        kind: 'extra',
        variant: 'NCOP',
        sidecar_path: null,
        resolution: '1080p',
        audio_tags: null,
        video_codec: 'HEVC',
        release_group: 'EMBER',
        missing: false,
        added_at: 1_735_000_000,
      },
    ],
  });
  const user = userEvent.setup();
  openApp('/show/999');

  await title('The Lantern Keeper');
  // The other two are out, and not on this computer.
  await waitFor(async () =>
    expect((await rows()).map((row) => /Not on this computer/.test(row.textContent))).toEqual([
      false,
      false,
      true,
      true,
    ]),
  );
  expect(screen.getByText('2 episodes on disk')).toBeTruthy();
  await expectAccessible();
  await user.click(screen.getByRole('tab', { name: 'Extras & Specials' }));

  await user.click(await screen.findByRole('button', { name: 'Reveal in folder' }));
  await waitFor(() => expect(reveal).toHaveBeenCalledWith({ fileId: 103 }));
});

it('shows an empty local-files prompt with Manage folders action for a show not on disk', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp('/show/21');

  await title('Tide Tables');
  expect(await screen.findByText('No local video files matched to this show yet.')).toBeTruthy();
  await expectAccessible();

  await user.click(screen.getByRole('button', { name: 'Manage folders' }));
  await waitFor(() => expect(router.state.location.pathname).toBe('/library'));
});

it('starts local playback when clicking a local episode row', async () => {
  const play = vi.fn((_args: Record<string, unknown>) => 1);
  installMocks({ player_play: play });
  const user = userEvent.setup();
  openApp('/show/999');

  const list = await rows();
  await user.click(within(list[0]).getAllByRole('button')[0]);

  await waitFor(() => expect(play).toHaveBeenCalledOnce());
  expect((play.mock.calls[0][0] as { request: Record<string, unknown> }).request).toMatchObject({
    show: { anilist: 999 },
    episode: '1',
  });
});
