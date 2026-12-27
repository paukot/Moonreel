// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../api/mocks';
import { scenario, type ScenarioName } from '../api/mocks/scenarios';
import { openApp } from '../test/app';

afterEach(clearMocks);

function open(path: string, names: ScenarioName[] = [], more: Answers = {}) {
  const { answers, player, pictures, engine, setup } = scenario(names);
  installMocks({ ...answers, ...more }, player, pictures, engine, setup);
  return openApp(path);
}

const heading = (name: string) => screen.findByRole('heading', { level: 1, name });

it.each(['/', '/settings/tools', '/history'])('sends a new installation from %s to the setup', async (path) => {
  const router = open(path, ['setup-new']);

  await heading('Moonreel');

  expect(router.state.location.pathname).toBe('/setup');
});

it('lets the setup be for the first run only', async () => {
  const router = open('/setup');

  await heading('Home');

  expect(router.state.location.pathname).toBe('/');
});

it('keeps the app open where nothing could record the setup', async () => {
  const router = open('/setup', ['setup-new'], {
    app_bootstrap: () => ({
      storage_error: { code: 'storage.newer_schema', retryable: false },
      install_kind: 'deb',
      can_update: false,
      setup: { completed: false, notice_accepted: false, anicli_import_offered: false },
    }),
  });

  await heading('Home');

  expect(router.state.location.pathname).toBe('/');
});

it('keeps the app open where the host says nothing of itself, and does not keep asking', async () => {
  const ask = vi.fn(() => Promise.reject({ code: 'app.internal', retryable: false }));
  const router = open('/history', ['setup-new'], { app_bootstrap: ask });

  await heading('History');
  await screen.findByRole('alert');

  expect(router.state.location.pathname).toBe('/history');
  expect(screen.getByRole('heading', { level: 1, name: 'History' })).toBeTruthy();
  // Once by the gate, once more by what it draws.
  expect(ask.mock.calls.length).toBeLessThanOrEqual(2);
});
