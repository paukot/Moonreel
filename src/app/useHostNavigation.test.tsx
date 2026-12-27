// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { installMocks } from '../api/mocks';
import { openApp } from '../test/app';

afterEach(clearMocks);

const asked = () => act(() => emit('moonreel://app/navigate', 'downloads'));

it('goes where a click in the tray or on a notification asks, and Back returns', async () => {
  installMocks();
  const router = openApp('/search');
  await screen.findByRole('heading', { level: 1 });

  await asked();
  await waitFor(() => expect(router.state.location.pathname).toBe('/downloads/queue'));
  // Asked again there, it takes its own place.
  await asked();
  await act(() => router.navigate(-1));

  expect(router.state.location.pathname).toBe('/search');
});
