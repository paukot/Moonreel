// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, fireEvent, render } from '@testing-library/react';
import { createMemoryRouter } from 'react-router';
import { RouterProvider } from 'react-router/dom';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { playingFixture } from '../../api/mocks/player';
import { MiniPlayer } from './MiniPlayer';
import { usePlayerStore } from './store';

afterEach(() => {
  vi.useRealTimers();
  usePlayerStore.setState({ snapshot: null, offer: null });
  clearMocks();
});

it('expands on double-click without pausing, and toggles pause on single-click', async () => {
  vi.useFakeTimers();
  const sent = vi.fn(() => null);
  installMocks({ player_command: sent });

  usePlayerStore.setState({
    snapshot: {
      ...playingFixture,
      backend: 'embedded',
      state: 'playing',
      paused: false,
      title: 'The Lantern Keeper',
    },
  });

  const router = createMemoryRouter(
    [
      { path: '/', element: <MiniPlayer /> },
      { path: '/watch', element: <div>Watch</div> },
    ],
    { initialEntries: ['/'] },
  );

  const { container } = render(<RouterProvider router={router} />);
  const stage = container.querySelector('.cursor-pointer');
  expect(stage).not.toBeNull();

  // Single click toggles pause after the double-click disambiguation window.
  fireEvent.click(stage!);
  expect(sent).not.toHaveBeenCalled();
  await act(async () => {
    vi.advanceTimersByTime(250);
  });
  expect(sent).toHaveBeenCalledWith({ command: 'toggle_pause' });

  sent.mockClear();

  // Double click cancels the pending pause and navigates to /watch.
  fireEvent.click(stage!);
  fireEvent.doubleClick(stage!);
  await act(async () => {
    vi.advanceTimersByTime(300);
  });
  expect(sent).not.toHaveBeenCalled();
  expect(router.state.location.pathname).toBe('/watch');
});
