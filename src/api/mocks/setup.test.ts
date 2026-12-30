// SPDX-License-Identifier: GPL-3.0-or-later
// The mock tools behave as `crates/tools` does where the interface is built against it.
import { clearMocks } from '@tauri-apps/api/mocks';
import { afterEach, expect, it } from 'vitest';
import { installMocks } from '.';
import type { SetupTool } from '../bindings/SetupTool';
import { settingsCommands } from '../commands/settings';
import { setupCommands } from '../commands/setup';
import { scenario, type ScenarioName } from './scenarios';

afterEach(clearMocks);

const start = (...names: ScenarioName[]) => {
  const { answers, player, pictures, setup } = scenario(names);
  installMocks(answers, player, pictures, setup);
};
const tool = async (id: SetupTool) => {
  const found = (await setupCommands.setup_status()).tools.find((one) => one.id === id);
  if (!found) throw new Error(id);
  return found;
};

it('names no other mpv while the Flatpak is asked for', async () => {
  start();
  expect((await tool('mpv')).origin).toBe('system');

  await settingsCommands.settings_set('players.mpv_flatpak', true);

  expect((await tool('mpv')).place).toBe('missing');
});

it('uses a chosen file until it is cleared', async () => {
  start();

  const path = await setupCommands.setup_choose_path('syncplay');
  expect(await tool('syncplay')).toMatchObject({ origin: 'user', path });
  await setupCommands.setup_clear_path('syncplay');
  expect((await tool('syncplay')).user_path).toBeNull();
});
