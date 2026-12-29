// SPDX-License-Identifier: GPL-3.0-or-later
// The banner slot: one banner at a time, in priority order (docs/02, App shell).
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it } from 'vitest';
import { installMocks } from '../api/mocks';
import { scenario, type ScenarioName } from '../api/mocks/scenarios';
import { openApp } from '../test/app';
import { useBannerStore } from './bannerStore';

afterEach(() => {
  clearMocks();
  useBannerStore.setState(useBannerStore.getInitialState());
});

async function open(names: ScenarioName[] = []) {
  const { answers, player, pictures, setup, storage, update } = scenario(names);
  installMocks(answers, player, pictures, setup, storage, update);
  openApp('/history');
  await screen.findByRole('heading', { level: 1 });
  return userEvent.setup();
}

it('shows nothing when there is no banner due', async () => {
  await open();
  expect(screen.queryByRole('alert')).toBeNull();
});
