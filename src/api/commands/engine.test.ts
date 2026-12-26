// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it } from 'vitest';
import { commands } from '.';
import { COMMAND_NAMES } from '../commands.generated';
import { installMocks } from '../mocks';

afterEach(clearMocks);

describe('the engine commands', () => {
  const calls = {
    engine_status: () => commands.engine_status(),
    engine_search: () => commands.engine_search('a show', { mode: 'sub', exact: false }),
    engine_episodes: () => commands.engine_episodes({ anilist: 1 }, 'sub'),
    engine_self_test: () => commands.engine_self_test(),
  };

  it('all have a fixture', async () => {
    installMocks();
    expect(Object.keys(calls)).toEqual(
      expect.arrayContaining(COMMAND_NAMES.filter((name) => name.startsWith('engine_'))),
    );

    for (const call of Object.values(calls)) await expect(call()).resolves.toBeTruthy();
    await expect(commands.app_bootstrap()).resolves.toHaveProperty('engine.mode', 'bridge');
  });

  it('send their arguments under the names the host expects', async () => {
    const sent: unknown[] = [];
    mockIPC((command, args) => {
      sent.push([command, args]);
      return null;
    });

    await commands.engine_search('a show', { mode: 'dub', exact: true });
    await commands.engine_episodes({ local: 7 }, 'sub', true);

    expect(sent).toEqual([
      ['engine_search', { query: 'a show', opts: { mode: 'dub', exact: true } }],
      ['engine_episodes', { show: { local: 7 }, mode: 'sub', refresh: true }],
    ]);
  });
});
