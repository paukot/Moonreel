// SPDX-License-Identifier: GPL-3.0-or-later
// The banner slot: one banner at a time, in priority order (docs/02, App shell).
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it } from 'vitest';
import { installMocks } from '../api/mocks';
import { scenario, type ScenarioName } from '../api/mocks/scenarios';
import { openApp } from '../test/app';
import { expectAccessible } from '../test/axe';
import { useBannerStore } from './bannerStore';

afterEach(() => {
  clearMocks();
  useBannerStore.setState(useBannerStore.getInitialState());
});

async function open(names: ScenarioName[] = []) {
  const { answers, player, pictures, app, setup, storage, update } = scenario(names);
  installMocks(answers, player, pictures, app, setup, storage, update);
  openApp('/history');
  await screen.findByRole('heading', { level: 1 });
  return userEvent.setup();
}

it('shows nothing when there is no banner due', async () => {
  await open();
  expect(screen.queryByRole('alert')).toBeNull();
});

it('shows a project notice and lets it be dismissed', async () => {
  const user = await open(['notice']);
  await screen.findByText(/The next version of Moonreel/);
  await expectAccessible();

  await user.click(screen.getByRole('button', { name: 'Dismiss' }));
  expect(screen.queryByText(/The next version of Moonreel/)).toBeNull();
});

it('ranks a project warning above an app update', async () => {
  const user = await open(['notice-warning', 'update']);
  await screen.findByText(/AniList is currently unreachable/);
  expect(screen.queryByText(/Moonreel 0\.2\.0 is available/)).toBeNull();

  await user.click(screen.getByRole('button', { name: 'Dismiss' }));
  await screen.findByText(/Moonreel 0\.2\.0 is available/);
});
