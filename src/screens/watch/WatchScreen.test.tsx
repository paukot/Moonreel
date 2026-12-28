// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import type { PlayerSnapshot } from '../../api/bindings/PlayerSnapshot';
import { installMocks } from '../../api/mocks';
import { playingFixture } from '../../api/mocks/player';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => clearMocks());

const embeddedSnapshot: PlayerSnapshot = {
  ...playingFixture,
  backend: 'embedded',
  is_local_file: true,
  capabilities: {
    ...playingFixture.capabilities,
    overlay_ui: true,
    mini_player: true,
    quality_switch: false,
  },
  segments: [{ kind: 'op', start: 5, end: 25 }],
  skip_offer: { kind: 'op', start: 5, end: 25 },
};

it('shows empty state when no session is active', async () => {
  installMocks({ player_state: () => null });
  openApp('/watch');

  expect(await screen.findByText('The player appears here.')).toBeTruthy();
  await expectAccessible();
});

it('renders overlay controls, skip button, and sends commands for embedded playback', async () => {
  const sent = vi.fn(() => null);
  installMocks({ player_state: () => embeddedSnapshot, player_command: sent });
  const user = userEvent.setup();
  openApp('/watch');

  expect(await screen.findByRole('heading', { level: 1, name: 'The Lantern Keeper' })).toBeTruthy();
  expect(screen.getByText('Episode 2')).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Skip intro' })).toBeTruthy();
  await expectAccessible();

  await user.click(screen.getByRole('button', { name: 'Skip intro' }));
  await waitFor(() => expect(sent).toHaveBeenCalledWith({ command: 'skip_segment' }));

  await user.keyboard(' ');
  await waitFor(() => expect(sent).toHaveBeenCalledWith({ command: 'toggle_pause' }));

  await user.keyboard('{ArrowRight}');
  await waitFor(() => expect(sent).toHaveBeenCalledWith({ command: { seek_by: 10 } }));
});

it('shows MiniPlayer on non-watch routes when embedded backend is active and expands back to /watch', async () => {
  const sent = vi.fn(() => null);
  installMocks({ player_state: () => null, player_command: sent });
  const user = userEvent.setup();
  const router = openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });

  await act(() => emit('moonreel://player/state', embeddedSnapshot));

  const mini = await screen.findByRole('complementary', { name: 'Mini player' });
  expect(mini).toBeTruthy();

  await user.click(screen.getByRole('button', { name: 'Expand player' }));
  await waitFor(() => expect(router.state.location.pathname).toBe('/watch'));
  await waitFor(() => expect(sent).toHaveBeenCalledWith({ command: { set_mini_player: false } }));
});
