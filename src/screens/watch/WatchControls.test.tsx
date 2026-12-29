// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { playingFixture } from '../../api/mocks/player';
import { WatchControls } from './WatchControls';

afterEach(() => clearMocks());

it('unmutes when dragging the volume slider while muted and opens external subtitle picker with 0 embedded tracks', async () => {
  const user = userEvent.setup();
  const sent = vi.fn(() => null);
  const pickSubtitle = vi.fn(() => null);
  installMocks({
    player_command: sent,
    player_pick_subtitle: pickSubtitle,
  });

  render(
    <WatchControls
      snapshot={{
        ...playingFixture,
        backend: 'embedded',
        state: 'playing',
        muted: true,
        volume: 0,
        tracks: [],
      }}
      paused={false}
      showChrome
      onMiniPlayer={vi.fn()}
      onToggleFullscreen={vi.fn()}
    />,
  );

  // Dragging volume up while muted sends set_muted: false along with set_volume.
  const volume = screen.getByRole('slider', { name: 'Volume' });
  fireEvent.change(volume, { target: { value: '65' } });
  expect(sent).toHaveBeenCalledWith({ command: { set_muted: false } });
  expect(sent).toHaveBeenCalledWith({ command: { set_volume: 65 } });

  // Subtitle menu is accessible even when the file has 0 embedded subtitle tracks.
  await user.click(screen.getByRole('button', { name: 'Subtitles' }));
  await user.click(await screen.findByRole('menuitem', { name: /Load external subtitle/i }));
  expect(pickSubtitle).toHaveBeenCalledOnce();
});
