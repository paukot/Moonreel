// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../api/mocks';
import { scenario, type ScenarioName } from '../api/mocks/scenarios';
import { settingsFixture } from '../api/mocks/settings';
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
      install_kind: 'system',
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

/** An answer of the host that comes when the test says so. */
function held<T>(answer: T) {
  let resolve: () => void = () => undefined;
  const promise = new Promise<T>((done) => {
    resolve = () => done(answer);
  });
  return { promise, resolve };
}

const newInstallation = {
  install_kind: 'system',
  can_update: false,
  setup: { completed: false, notice_accepted: false, anicli_import_offered: false },
};

it.each([
  ['the record first', ['record', 'settings']],
  ['the settings first', ['settings', 'record']],
  ['both at once', ['record settings']],
] as const)('shows the setup where the app starts on another screen: %s', async (_, order) => {
  const answers = {
    record: held(newInstallation),
    settings: held({ ...settingsFixture, 'ui.start_screen': 'watchlist' }),
  };
  const router = open('/', ['setup-new'], {
    app_bootstrap: () => answers.record.promise,
    settings_get_all: () => answers.settings.promise,
  });

  for (const together of order) {
    await act(async () => {
      for (const which of together.split(' ')) answers[which as keyof typeof answers].resolve();
      await Promise.all(together.split(' ').map((which) => answers[which as keyof typeof answers].promise));
    });
  }

  await heading('Moonreel');
  expect(router.state.location.pathname).toBe('/setup');
});

it('opens the chosen screen once the record says that the setup is over', async () => {
  const router = open('/', [], {
    settings_get_all: () => ({ ...settingsFixture, 'ui.start_screen': 'watchlist' }),
  });

  await heading('Watchlist');
  expect(router.state.location.pathname).toBe('/watchlist');
});
