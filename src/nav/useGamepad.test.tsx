// SPDX-License-Identifier: GPL-3.0-or-later
// What the buttons of a controller do on the screens, and what the bar at the foot says of them.
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { PlayerSnapshot } from '../api/bindings/PlayerSnapshot';
import { installMocks, type Answers } from '../api/mocks';
import { playingFixture } from '../api/mocks/player';
import { settingsFixture } from '../api/mocks/settings';
import { openApp } from '../test/app';
import { pressPad } from '../test/pad';
import { useInputModeStore } from './inputMode';

afterEach(() => {
  clearMocks();
  useInputModeStore.setState(useInputModeStore.getInitialState(), true);
});

const hints = () => screen.findByRole('region', { name: 'Controller hints' });
/** A button and what it does, as they are read out one after the other. */
const says = async (hint: string) => waitFor(async () => expect((await hints()).textContent).toContain(hint));

/** Home, with the focus on the first card of its first row. */
async function onCard() {
  const row = await screen.findByRole('list', { name: 'Continue watching' });
  const card = await within(row).findByRole('button', { name: 'The Lantern Keeper' });
  act(() => card.focus());
  return card;
}

const watched: PlayerSnapshot = {
  ...playingFixture,
  backend: 'embedded',
  is_local_file: true,
  capabilities: { ...playingFixture.capabilities, overlay_ui: true, mini_player: true },
};

it('opens the list editor of the focused show, and gives the focus back', async () => {
  installMocks();
  openApp('/');
  const card = await onCard();

  await pressPad('x');
  expect(await screen.findByRole('dialog')).toBeTruthy();

  await pressPad('b');
  await waitFor(() => expect(document.activeElement).toBe(card));
});

it('opens the menu of the focused card, and the settings from anything else', async () => {
  installMocks();
  const router = openApp('/');
  await onCard();

  await pressPad('start');
  expect(await screen.findByRole('menu')).toBeTruthy();
  // Nothing under what is open.
  await pressPad('start');
  await pressPad('y');
  expect(router.state.location.pathname).toBe('/');

  await pressPad('b');
  await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
  act(() => screen.getByRole('link', { name: 'Home' }).focus());
  await pressPad('start');
  await waitFor(() => expect(router.state.location.pathname).toMatch(/^\/settings/));
});

it('goes from the page to its item in the bar with B, as Escape does', async () => {
  installMocks();
  const router = openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });

  await pressPad('b');

  expect(router.state.location.pathname).toBe('/history');
  expect(document.activeElement).toBe(screen.getByRole('link', { name: 'History' }));
});

it('names what the buttons do where the focus is', async () => {
  installMocks();
  openApp('/');
  await onCard();
  await pressPad('scroll_down');

  await says('XEdit entry');
  await says('LBRBSwitch tab');

  act(() => screen.getByRole('link', { name: 'Home' }).focus());
  await waitFor(async () => expect((await hints()).textContent).not.toContain('Edit entry'));
});

it.each([
  ['playstation', 'CrossSelect'],
  ['nintendo', 'BSelect'],
  ['steamdeck', 'L1R1Switch tab'],
] as const)('draws the buttons of the %s controller in use', async (make, hint) => {
  installMocks();
  openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });

  await pressPad('scroll_down', { make });

  await says(hint);
});

it('draws the buttons the settings name, whatever is in use', async () => {
  installMocks({ settings_get_all: () => ({ ...settingsFixture, 'ui.gamepad_glyphs': 'playstation' }) });
  openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });

  await pressPad('scroll_down');

  await says('CircleBack');
});

it('says nothing in the setup of what is not there', async () => {
  installMocks({}, {}, true, { record: { completed: false, notice_accepted: false } });
  openApp('/setup');
  await pressPad('scroll_down');

  await says('ASelect');
  expect((await hints()).textContent).not.toContain('Search');
});

it('steers the player, and moves among its controls after Y until B', async () => {
  const sent = vi.fn(() => null);
  installMocks({ player_state: () => watched, player_command: sent } satisfies Answers);
  const router = openApp('/watch');
  await screen.findByRole('heading', { level: 1 });
  await waitFor(() => expect(useInputModeStore.getState().player).toBe('steers'));

  await pressPad('a');
  expect(sent).toHaveBeenLastCalledWith({ command: 'toggle_pause' });
  await says('YControls');

  sent.mockClear();
  await pressPad('y');
  await pressPad('left');
  expect(sent).not.toHaveBeenCalled();
  await says('YSearch');

  await pressPad('b');
  expect(router.state.location.pathname).toBe('/watch');
  expect(useInputModeStore.getState().player).toBe('steers');
});
