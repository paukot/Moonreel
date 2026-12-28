// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import i18next from 'i18next';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../../api/mocks';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { type SetupScene } from '../../api/mocks/setup';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(async () => {
  clearMocks();
  await i18next.changeLanguage('en');
});

function open(names: ScenarioName[] = [], more: Answers = {}, scene: SetupScene = {}) {
  const { answers, player, pictures, app, setup } = scenario(['setup-new', ...names]);
  installMocks({ ...answers, ...more }, player, pictures, app, Object.assign(scene, { ...setup, ...scene }));
  const router = openApp('/');
  return { router, user: userEvent.setup() };
}

const step = (name: string) => screen.findByRole('heading', { level: 1, name });
const press = async (user: ReturnType<typeof userEvent.setup>, name: string | RegExp) =>
  user.click(await screen.findByRole('button', { name }));

it('walks through the 3-step local-library setup (Welcome -> Tools -> Your anime folders)', async () => {
  const finish = vi.fn(() => ({ completed: true, notice_accepted: true, anicli_import_offered: false }));
  const { router, user } = open([], { setup_finish: finish });

  await step('Moonreel');
  await expectAccessible();
  await user.click(screen.getByRole('checkbox'));
  await press(user, 'Continue');

  await screen.findByRole('heading', { level: 2, name: 'Video player' });
  await expectAccessible();
  await press(user, 'Continue');

  await step('Your anime folders');
  await expectAccessible();
  await press(user, 'Finish');

  await waitFor(() => expect(finish).toHaveBeenCalledWith({ anicliOffered: false }));
  await waitFor(() => expect(router.state.location.pathname).toBe('/'));
});

it('lets the user add a local anime folder during setup', async () => {
  const addRoot = vi.fn(() => ({
    id: 2,
    path: '/mnt/anime',
    label: 'anime',
    enabled: true,
    added_at: 1_700_000_000,
    last_scanned_at: null,
  }));
  const { user } = open([], { local_root_add: addRoot });

  await step('Moonreel');
  await user.click(screen.getByRole('checkbox'));
  await press(user, 'Continue');
  await screen.findByRole('heading', { level: 2, name: 'Video player' });
  await press(user, 'Continue');

  await step('Your anime folders');
  await press(user, 'Add folder');

  await waitFor(() => expect(addRoot).toHaveBeenCalledOnce());
});
