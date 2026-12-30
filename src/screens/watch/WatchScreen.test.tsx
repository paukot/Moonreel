// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, onTestFinished, vi } from 'vitest';
import type { PlayerSnapshot } from '../../api/bindings/PlayerSnapshot';
import type { ScanProgress } from '../../api/bindings/ScanProgress';
import { installMocks } from '../../api/mocks';
import { playingFixture } from '../../api/mocks/player';
import { useScanStore } from '../../features/local/scanStore';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { pressPad } from '../../test/pad';

afterEach(() => {
  clearMocks();
  vi.useRealTimers();
});

const embeddedSnapshot: PlayerSnapshot = {
  ...playingFixture,
  backend: 'embedded',
  is_local_file: true,
  capabilities: {
    ...playingFixture.capabilities,
    overlay_ui: true,
    mini_player: true,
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

it('says why the player failed, in place of its controls', async () => {
  const sent = vi.fn<(args: Record<string, unknown>) => null>(() => null);
  const play = vi.fn(() => 2);
  // Without a layout nothing counts as a control that can take the focus.
  const size = vi.spyOn(Element.prototype, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 10, 10));
  onTestFinished(() => size.mockRestore());
  installMocks({ player_state: () => embeddedSnapshot, player_command: sent, player_play: play });
  openApp('/watch');
  await screen.findByRole('button', { name: 'Pause' });

  await act(() =>
    emit('moonreel://player/state', {
      ...embeddedSnapshot,
      state: 'error',
      skip_offer: null,
      error: { code: 'player.file_failed', retryable: true },
    }),
  );

  expect((await screen.findByRole('alert')).textContent).toContain('The file could not be played to its end.');
  expect(screen.queryByRole('button', { name: 'Pause' })).toBeNull();
  // The controls took the focus with them, and a controller has to go on from somewhere.
  expect(screen.getByRole('region', { name: 'Now playing' }).contains(document.activeElement)).toBe(true);
  await expectAccessible();

  // The keys of the player are not sent to one that is gone.
  sent.mockClear();
  fireEvent.keyDown(document.body, { key: 'ArrowRight' });
  fireEvent.keyDown(document.body, { key: ' ' });
  expect(sent).not.toHaveBeenCalled();

  await userEvent.click(screen.getByRole('button', { name: 'Retry' }));
  await waitFor(() => expect(play).toHaveBeenCalledOnce());

  await userEvent.click(screen.getByRole('button', { name: 'Dismiss' }));
  expect(sent.mock.calls.map(([args]) => args.command)).toContain('stop');
});

it('renders overlay controls, skip button, and sends commands for embedded playback', async () => {
  const sent = vi.fn(() => null);
  installMocks({
    player_state: () => embeddedSnapshot,
    player_command: sent,
    local_show_files: () => [
      {
        id: 1,
        root_id: 1,
        group_id: 1,
        path: '/media/Ep01.mkv',
        file_name: 'Ep01.mkv',
        size_bytes: 1000,
        mtime: 0,
        kind: 'episode',
        episode: '1',
        episode_end: null,
        season: 1,
        part: null,
        variant: null,
        resolution: '1080p',
        video_codec: 'HEVC',
        audio_info: null,
        release_group: null,
        subtitle_paths: [],
      },
      {
        id: 2,
        root_id: 1,
        group_id: 1,
        path: '/media/Ep02.mkv',
        file_name: 'Ep02.mkv',
        size_bytes: 1000,
        mtime: 0,
        kind: 'episode',
        episode: '2',
        episode_end: null,
        season: 1,
        part: null,
        variant: null,
        resolution: '1080p',
        video_codec: 'HEVC',
        audio_info: null,
        release_group: null,
        subtitle_paths: [],
      },
    ],
  });
  const user = userEvent.setup();
  openApp('/watch');

  expect(await screen.findByRole('heading', { level: 1, name: 'The Lantern Keeper' })).toBeTruthy();
  expect(document.documentElement.dataset.videoActive).toBe('true');
  expect(screen.getAllByText('Episode 2').length).toBeGreaterThan(0);
  expect(screen.getByRole('button', { name: 'Skip intro' })).toBeTruthy();
  await expectAccessible();

  await user.click(screen.getByRole('button', { name: 'Skip intro' }));
  await waitFor(() => expect(sent).toHaveBeenCalledWith({ command: 'skip_segment' }));

  await user.keyboard(' ');
  await waitFor(() => expect(sent).toHaveBeenCalledWith({ command: 'toggle_pause' }));

  await user.keyboard('{ArrowRight}');
  await waitFor(() => expect(sent).toHaveBeenCalledWith({ command: { seek_by: 5 } }));

  // VLC shortcuts: Alt+Right (short jump), Shift+Right (3 s), Ctrl+Right (60 s), L (loop), ] (speed +0.1x), S (stop).
  await user.keyboard('{Alt>}{ArrowRight}{/Alt}');
  await waitFor(() => expect(sent).toHaveBeenCalledWith({ command: { seek_by: 10 } }));

  await user.keyboard('{Shift>}{ArrowRight}{/Shift}');
  await waitFor(() => expect(sent).toHaveBeenCalledWith({ command: { seek_by: 3 } }));

  await user.keyboard('{Control>}{ArrowRight}{/Control}');
  await waitFor(() => expect(sent).toHaveBeenCalledWith({ command: { seek_by: 60 } }));

  await user.keyboard('l');
  await waitFor(() => expect(sent).toHaveBeenCalledWith({ command: { set_loop_file: true } }));

  await user.keyboard(']');
  await waitFor(() => expect(sent).toHaveBeenCalledWith({ command: { set_speed: 1.1 } }));

  await user.keyboard('v');
  await waitFor(() => expect(sent).toHaveBeenCalledWith({ command: { set_subtitles_visible: false } }));

  // Episode sidebar lists local episodes and switches on click.
  const ep1 = await screen.findByRole('button', { name: /First light/ });
  await user.click(ep1);
  await waitFor(() => expect(sent).toHaveBeenCalledWith({ command: { play_episode: '1' } }));
});

it('auto-navigates to /watch on embedded start, shrinks to MiniPlayer on leave, and expands back', async () => {
  const sent = vi.fn(() => null);
  installMocks({ player_state: () => null, player_command: sent });
  const user = userEvent.setup();
  const router = openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });

  await act(() => emit('moonreel://player/state', embeddedSnapshot));
  await waitFor(() => expect(router.state.location.pathname).toBe('/watch'));
  expect(document.documentElement.dataset.videoActive).toBe('true');

  await user.click(await screen.findByRole('button', { name: 'Mini player' }));
  await waitFor(() => expect(router.state.location.pathname).toBe('/history'));
  // WebView stays transparent with the Shell cutout while mini-player is active.
  expect(document.documentElement.dataset.videoActive).toBe('true');
  expect(document.querySelector('.mini-player-cutout')).toBeTruthy();

  const mini = await screen.findByRole('complementary', { name: 'Mini player' });
  expect(mini).toBeTruthy();

  await user.click(screen.getByRole('button', { name: 'Expand player' }));
  await waitFor(() => expect(router.state.location.pathname).toBe('/watch'));
  await waitFor(() => expect(sent).toHaveBeenCalledWith({ command: { set_mini_player: false } }));

  // Stopping playback clears videoActive and removes the mini-player cutout.
  await act(() => emit('moonreel://player/state', { ...embeddedSnapshot, state: 'idle' }));
  await waitFor(() => expect(document.documentElement.dataset.videoActive).toBeUndefined());
});

it('does not toggle pause when double-clicking the video stage, while single-click toggles pause', async () => {
  const sent = vi.fn(() => null);
  installMocks({ player_state: () => embeddedSnapshot, player_command: sent });
  openApp('/watch');

  const stage = await screen.findByTestId('video-stage-surface');
  vi.useFakeTimers();

  // Double-click sequence (click 1 -> click 2 -> dblclick) must never fire toggle_pause.
  fireEvent.click(stage, { button: 0, detail: 1 });
  fireEvent.click(stage, { button: 0, detail: 2 });
  fireEvent.doubleClick(stage, { button: 0, detail: 2 });
  act(() => {
    vi.advanceTimersByTime(300);
  });
  expect(sent).not.toHaveBeenCalledWith({ command: 'toggle_pause' });

  // A standalone single click on the live (now fullscreen) stage fires toggle_pause after the debounce window.
  fireEvent.click(screen.getByTestId('video-stage-surface'), { button: 0, detail: 1 });
  act(() => {
    vi.advanceTimersByTime(250);
  });
  expect(sent).toHaveBeenCalledWith({ command: 'toggle_pause' });
});

it('opens the mpv/VLC-style context menu on right-click and dispatches commands', async () => {
  const sent = vi.fn(() => null);
  const richSnapshot: PlayerSnapshot = {
    ...embeddedSnapshot,
    tracks: [
      { id: 1, kind: 'audio', title: 'Japanese', lang: 'jpn', codec: 'aac', selected: true },
      { id: 2, kind: 'audio', title: 'English', lang: 'eng', codec: 'aac', selected: false },
      { id: 1, kind: 'sub', title: 'English Signs', lang: 'eng', codec: 'ass', selected: true },
    ],
    chapters: [
      { index: 0, title: 'Opening', time: 0 },
      { index: 1, title: 'Part A', time: 90 },
    ],
    stats: {
      width: 1920,
      height: 1080,
      video_codec: 'hevc',
      audio_codec: 'aac',
      fps: 23.976,
      hwdec: 'vaapi',
      dropped_frames: 0,
    },
  };
  installMocks({ player_state: () => richSnapshot, player_command: sent });
  const user = userEvent.setup();
  openApp('/watch');

  const stage = await screen.findByTestId('video-stage-surface');
  await user.pointer({ target: stage, keys: '[MouseRight]' });

  expect(await screen.findByRole('menuitem', { name: 'Playback' })).toBeTruthy();
  expect(screen.getByRole('menuitem', { name: 'Chapters' })).toBeTruthy();
  expect(screen.getByRole('menuitem', { name: 'Audio' })).toBeTruthy();
  expect(screen.getByRole('menuitem', { name: 'Subtitles' })).toBeTruthy();
  expect(screen.getByRole('menuitem', { name: 'Video' })).toBeTruthy();
  expect(screen.getByRole('menuitem', { name: 'View' })).toBeTruthy();

  await user.click(screen.getByRole('menuitem', { name: 'Pause' }));
  await waitFor(() => expect(sent).toHaveBeenCalledWith({ command: 'toggle_pause' }));

  // VLC Ctrl+I toggles the media stats HUD overlay.
  await user.keyboard('{Control>}i{/Control}');
  expect(await screen.findByRole('complementary', { name: 'Media info' })).toBeTruthy();
  expect(screen.getByText('1920×1080')).toBeTruthy();
});

it('draws the picture as the A and Z keys say, in the terms of mpv', async () => {
  const sent = vi.fn(() => null);
  const drawn = { ...embeddedSnapshot, aspect_ratio: '1:1', video_zoom: Math.log2(1.1) };
  installMocks({ player_state: () => drawn, player_command: sent });
  const user = userEvent.setup();
  openApp('/watch');
  await screen.findByRole('button', { name: 'Pause' });

  await user.keyboard('a');
  expect(sent).toHaveBeenLastCalledWith({ command: { set_aspect_ratio: '-1' } });
  expect(screen.getByText('Auto')).toBeTruthy();

  await user.keyboard('z');
  expect(sent).toHaveBeenLastCalledWith({ command: { set_video_zoom: 0.3219 } });
  expect(screen.getByText('125%')).toBeTruthy();
});

it('hears its keys while a slider has the focus, and leaves the slider its arrows', async () => {
  const sent = vi.fn(() => null);
  installMocks({ player_state: () => embeddedSnapshot, player_command: sent });
  openApp('/watch');
  const volume = await screen.findByRole('slider', { name: 'Volume' });
  await waitFor(() => expect(sent).toHaveBeenCalledWith({ command: { set_mini_player: false } }));
  volume.focus();
  sent.mockClear();

  expect(fireEvent.keyDown(volume, { key: 'ArrowRight' })).toBe(true);
  expect(sent).not.toHaveBeenCalled();
  fireEvent.keyDown(volume, { key: 'm' });
  expect(sent).toHaveBeenLastCalledWith({ command: { set_muted: true } });
  fireEvent.keyDown(volume, { key: 'ArrowRight', ctrlKey: true });
  expect(sent).toHaveBeenLastCalledWith({ command: { seek_by: 60 } });
});

it('knows an app that was on the whole screen before, and leaves it there', async () => {
  const set = vi.fn(() => null);
  installMocks({
    player_state: () => embeddedSnapshot,
    'plugin:window|is_fullscreen': () => true,
    'plugin:window|set_fullscreen': set,
  });
  const router = openApp('/watch');
  // What only the page around the video has is gone.
  await screen.findByRole('button', { name: 'Pause' });
  await waitFor(() => expect(screen.queryByRole('button', { name: 'Lights off' })).toBeNull());

  await act(() => router.navigate('/'));
  expect(set).not.toHaveBeenCalled();
});

it('hears the end of a scan too', async () => {
  installMocks({ player_state: () => embeddedSnapshot });
  openApp('/watch');
  await screen.findByRole('button', { name: 'Pause' });

  const counted = { files_seen: 3, groups_total: 1, groups_matched: 1 };
  const progress: ScanProgress = { root_id: 1, root_label: 'Anime', phase: 'done', ...counted };
  await act(() => emit('moonreel://library/scan-progress', progress));
  expect(useScanStore.getState().progress?.phase).toBe('done');
});

it('says why a switch, the choice of subtitles or a button of the controller did nothing', async () => {
  const failing = (code: string) => () => Promise.reject({ code, retryable: false });
  installMocks({
    player_state: () => embeddedSnapshot,
    settings_set: failing('storage.io'),
    player_pick_subtitle: failing('player.file_failed'),
    player_command: ({ command }) => (command === 'toggle_pause' ? failing('app.internal')() : null),
  });
  const user = userEvent.setup();
  openApp('/watch');

  await user.click(await screen.findByRole('button', { name: 'Auto Skip' }));
  await screen.findAllByText("Could not read or write Moonreel's data.");
  await user.click(screen.getByRole('button', { name: 'Subtitles' }));
  await user.click(await screen.findByRole('menuitem', { name: /Load external subtitle/ }));
  await screen.findAllByText('The file could not be played to its end. It may be damaged.');
  await pressPad('a');
  await screen.findAllByText('Something went wrong inside Moonreel.');
});

it('gives the playing video the screen soon after the pointer rests, and later after a key', async () => {
  installMocks({
    player_state: () => ({ ...embeddedSnapshot, state: 'playing', paused: false }),
    player_command: () => null,
  });
  openApp('/watch');
  const bar = (await screen.findByRole('button', { name: 'Pause' })).closest('footer');
  const stage = screen.getByTestId('video-stage-surface');
  const hidden = () => bar?.classList.contains('invisible');
  const pass = (ms: number) => act(() => void vi.advanceTimersByTime(ms));
  vi.useFakeTimers();

  fireEvent.mouseMove(stage);
  pass(199);
  expect(hidden()).toBe(false);
  pass(1);
  expect(hidden()).toBe(true);

  // What a volume step did has to be readable, also with a hand on the mouse.
  fireEvent.keyDown(document.body, { key: 'ArrowUp' });
  fireEvent.mouseMove(stage);
  pass(1499);
  expect(hidden()).toBe(false);
  pass(1);
  expect(hidden()).toBe(true);
});

it('keeps the controls over a playing video while one of their menus is open', async () => {
  installMocks({ player_state: () => ({ ...embeddedSnapshot, state: 'playing', paused: false }) });
  openApp('/watch');
  const opener = await screen.findByRole('button', { name: 'Sleep timer' });
  const hidden = () => opener.closest('footer')?.classList.contains('invisible');
  vi.useFakeTimers();

  fireEvent.mouseMove(screen.getByTestId('video-stage-surface'));
  fireEvent.click(opener);
  act(() => void vi.advanceTimersByTime(1000));
  expect(opener.getAttribute('aria-expanded')).toBe('true');
  expect(hidden()).toBe(false);

  fireEvent.click(opener);
  act(() => void vi.advanceTimersByTime(1000));
  expect(hidden()).toBe(true);
});
