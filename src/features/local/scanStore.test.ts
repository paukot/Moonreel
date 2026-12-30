// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { ScanPhase } from '../../api/bindings/ScanPhase';
import { installMocks } from '../../api/mocks';
import { useScanProgressListener, useScanStore } from './scanStore';

beforeEach(() => {
  vi.useFakeTimers();
  installMocks();
});
afterEach(() => {
  vi.useRealTimers();
  clearMocks();
});

const tell = (phase: ScanPhase) =>
  act(() =>
    emit('moonreel://library/scan-progress', {
      root_id: 1,
      root_label: 'Anime',
      phase,
      files_seen: 3,
      groups_total: 1,
      groups_matched: 0,
    }),
  );
const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
const isShown = () => useScanStore.getState().lasting;

it('shows a scan only once it has run for a while', async () => {
  renderHook(() => useScanProgressListener());
  await pass(0);

  await tell('walking');
  await pass(500);
  await tell('done');
  await pass(5000);
  expect(isShown()).toBe(false);

  await tell('walking');
  await pass(600);
  // It goes on, and is not counted anew.
  await tell('matching');
  expect(isShown()).toBe(false);
  await pass(400);
  expect(isShown()).toBe(true);
  await tell('done');
  expect(isShown()).toBe(false);
});
