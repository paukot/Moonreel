// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, expect, it, vi } from 'vitest';
import { onHostEvent } from './events';

afterEach(clearMocks);

it('hands the payload of a host event to the listener until it stops listening', async () => {
  mockIPC(() => null, { shouldMockEvents: true });
  const heard = vi.fn();
  const stop = await onHostEvent('moonreel://notify/toast', heard);

  await emit('moonreel://notify/toast', { code: 'player.backend_start_failed', level: 'warning' });
  stop();
  await emit('moonreel://notify/toast', { code: 'app.internal', level: 'danger' });

  expect(heard.mock.calls).toEqual([[{ code: 'player.backend_start_failed', level: 'warning' }]]);
});
