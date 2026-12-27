// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it } from 'vitest';
import { commands } from '.';
import { COMMAND_NAMES } from '../commands.generated';
import { installMocks } from '../mocks';
import { untestedScriptFixture } from '../mocks/engine';

afterEach(clearMocks);

const { sha256 } = untestedScriptFixture as { sha256: string };

describe('the engine commands', () => {
  const calls = {
    engine_status: () => commands.engine_status(),
    engine_search: () => commands.engine_search('a show', { mode: 'sub', exact: false }),
    engine_episodes: () => commands.engine_episodes({ anilist: 1 }, 'sub'),
    engine_self_test: () => commands.engine_self_test(),
    engine_packs: () => commands.engine_packs(),
    engine_check_updates: () => commands.engine_check_updates(),
    engine_install_pack: () => commands.engine_install_pack('0.0.0-fixture-1'),
    engine_use_pack: () => commands.engine_use_pack(null),
    engine_remove_pack: () => commands.engine_remove_pack('0.0.0-fixture-0'),
    engine_fetch_untested: () => commands.engine_fetch_untested(),
    engine_accept_untested: () => commands.engine_accept_untested(sha256),
    engine_discard_untested: () => commands.engine_discard_untested().then(() => true),
    engine_repair: () => commands.engine_repair(),
  };

  it('all have a fixture', async () => {
    installMocks();
    expect(Object.keys(calls)).toEqual(
      expect.arrayContaining(COMMAND_NAMES.filter((name) => name.startsWith('engine_'))),
    );

    await expect(commands.app_bootstrap()).resolves.toHaveProperty('engine.mode', 'bridge');
    for (const call of Object.values(calls)) await expect(call()).resolves.toBeTruthy();
  });

  it('send their arguments under the names the host expects', async () => {
    const sent: unknown[] = [];
    mockIPC((command, args) => {
      sent.push([command, args]);
      return null;
    });

    await commands.engine_search('a show', { mode: 'dub', exact: true });
    await commands.engine_episodes({ local: 7 }, 'sub', { refresh: true, byUser: true });
    await commands.engine_install_pack('1');
    await commands.engine_use_pack(null);
    await commands.engine_remove_pack('2');
    await commands.engine_accept_untested('abc');

    expect(sent).toEqual([
      ['engine_search', { query: 'a show', opts: { mode: 'dub', exact: true } }],
      ['engine_episodes', { show: { local: 7 }, mode: 'sub', refresh: true, byUser: true }],
      ['engine_install_pack', { id: '1' }],
      ['engine_use_pack', { id: null }],
      ['engine_remove_pack', { id: '2' }],
      ['engine_accept_untested', { sha256: 'abc' }],
    ]);
  });
});
