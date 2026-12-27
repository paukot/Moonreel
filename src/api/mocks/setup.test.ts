// SPDX-License-Identifier: GPL-3.0-or-later
// The mock tools behave as `crates/tools` does where the interface is built against it.
import { clearMocks } from '@tauri-apps/api/mocks';
import { afterEach, expect, it } from 'vitest';
import { installMocks } from '.';
import type { SetupProgress } from '../bindings/SetupProgress';
import type { SetupTool } from '../bindings/SetupTool';
import { settingsCommands } from '../commands/settings';
import { setupCommands } from '../commands/setup';
import { onHostEvent } from '../events';
import { scenario, type ScenarioName } from './scenarios';

afterEach(clearMocks);

const start = (...names: ScenarioName[]) => {
  const { answers, player, pictures, engine, setup } = scenario(names);
  installMocks(answers, player, pictures, engine, setup);
};
const tool = async (id: SetupTool) => {
  const found = (await setupCommands.setup_status()).tools.find((one) => one.id === id);
  if (!found) throw new Error(id);
  return found;
};
/** Everything told until the installation has ended. */
const ended = async () => {
  const told: SetupProgress[] = [];
  let end = () => {};
  const over = new Promise<void>((resolve) => (end = resolve));
  await onHostEvent('moonreel://setup/progress', (progress) => {
    told.push(progress);
    if (['done', 'failed', 'cancelled'].includes(progress.phase)) end();
  });
  return { told, over };
};

it('installs a tool, uses it and removes it', async () => {
  start('tools-missing', 'download-fresh');
  const { told, over } = await ended();

  await setupCommands.setup_install('yt_dlp');
  await over;

  expect(told.map(({ phase }) => phase)).toEqual(['preparing', 'downloading', 'unpacking', 'testing', 'done']);
  expect(await tool('yt_dlp')).toMatchObject({ place: 'found', origin: 'managed', installing: null });
  await setupCommands.setup_remove('yt_dlp');
  expect(await tool('yt_dlp')).toMatchObject({ place: 'missing', managed: null });
});

it('names no other mpv while the Flatpak is asked for', async () => {
  start();
  expect((await tool('mpv')).origin).toBe('system');

  await settingsCommands.settings_set('players.mpv_flatpak', true);

  expect((await tool('mpv')).place).toBe('missing');
});

it('keeps the reason of a failed installation', async () => {
  start('tools-failed');
  const { over } = await ended();

  await setupCommands.setup_install('yt_dlp');
  await over;

  expect((await tool('yt_dlp')).failed?.code).toBe('setup.checksum_mismatch');
});

it('installs nothing in a build that trusts no list', async () => {
  start('tools-nolist');

  expect(await tool('ffmpeg')).toMatchObject({ download: null, no_download: 'untrusted' });
  await expect(setupCommands.setup_install('ffmpeg')).rejects.toMatchObject({ code: 'setup.no_list' });
});

it('cancels an installation that runs', async () => {
  start('tools-installing');
  const { told, over } = await ended();

  await setupCommands.setup_cancel('yt_dlp');
  await over;

  expect(told.map(({ phase }) => phase)).toEqual(['cancelled']);
  expect((await tool('yt_dlp')).installing).toBeNull();
});

it('removes no tool that downloads need', async () => {
  start('tools-old');

  await expect(setupCommands.setup_remove('yt_dlp')).rejects.toMatchObject({ code: 'setup.in_use' });
});

it('uses a chosen file until it is cleared, and none for a curl-impersonate that is off', async () => {
  start();

  const path = await setupCommands.setup_choose_path('curl_impersonate');
  expect(await tool('curl_impersonate')).toMatchObject({ origin: 'user', path });
  await settingsCommands.settings_set('engine.use_curl_impersonate', 'off');
  expect(await tool('curl_impersonate')).toMatchObject({ place: 'missing', user_path: path });
  await setupCommands.setup_clear_path('curl_impersonate');
  expect((await tool('curl_impersonate')).user_path).toBeNull();
});
