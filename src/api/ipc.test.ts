// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it } from 'vitest';
import { commands } from './commands';
import { IpcError, toIpcError } from './ipc';

afterEach(clearMocks);

describe('toIpcError', () => {
  it('keeps everything of a CommandError', () => {
    const error = toIpcError({
      code: 'app.setting_invalid',
      params: { key: 'ui.theme' },
      retryable: true,
      detail: 'the value is not allowed',
    });

    expect(error).toBeInstanceOf(Error);
    expect(error).toMatchObject({
      code: 'app.setting_invalid',
      params: { key: 'ui.theme' },
      retryable: true,
      detail: 'the value is not allowed',
      message: 'app.setting_invalid: the value is not allowed',
    });
  });

  it.each([
    ['text from Tauri itself', 'Command app_log not allowed by ACL', 'Command app_log not allowed by ACL'],
    ['an object that is no CommandError', { code: 7 }, '[object Object]'],
    ['nothing', undefined, 'undefined'],
  ])('turns %s into app.internal', (_name, raw, detail) => {
    expect(toIpcError(raw)).toMatchObject({ code: 'app.internal', retryable: false, detail });
  });
});

describe('a command', () => {
  it('rejects with an IpcError only', async () => {
    mockIPC(() => Promise.reject({ code: 'storage.newer_schema', retryable: false }));

    const failure = await commands.settings_reset().catch((error: unknown) => error);

    expect(failure).toBeInstanceOf(IpcError);
    expect(failure).toMatchObject({ code: 'storage.newer_schema', message: 'storage.newer_schema' });
  });

  it('sends its arguments under the names the host expects', async () => {
    const sent: unknown[] = [];
    mockIPC((command, args) => {
      sent.push([command, args]);
      return null;
    });

    await commands.settings_set('ui.text_scale', 110);
    await commands.settings_reset('playback');
    await commands.app_log('warn', 'a message');
    await commands.app_set_host_strings({ 'host.quit': 'Quit' });

    expect(sent).toEqual([
      ['settings_set', { key: 'ui.text_scale', value: 110 }],
      ['settings_reset', { page: 'playback' }],
      ['app_log', { level: 'warn', message: 'a message' }],
      ['app_set_host_strings', { map: { 'host.quit': 'Quit' } }],
    ]);
  });
});
