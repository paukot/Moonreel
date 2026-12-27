// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it } from 'vitest';
import { installMocks } from '../api/mocks';
import { scenario } from '../api/mocks/scenarios';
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

it('leaves the open step of the setup where it is', async () => {
  const user = userEvent.setup();
  const { answers, player, pictures, engine, setup } = scenario(['setup-new']);
  installMocks(answers, player, pictures, engine, setup);
  const router = openApp('/setup');
  await user.click(await screen.findByRole('checkbox'));
  await user.click(screen.getByRole('button', { name: 'Continue' }));
  await screen.findByRole('heading', { level: 1, name: 'What Moonreel needs' });

  await asked();

  expect(router.state.location.pathname).toBe('/setup');
  expect(screen.getByRole('heading', { level: 1, name: 'What Moonreel needs' })).toBeTruthy();
});
