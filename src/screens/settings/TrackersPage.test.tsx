// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => clearMocks());

it('connects AniList via token flow, syncs, and disconnects', async () => {
  const openExternal = vi.fn(() => null);
  installMocks({ app_open_external: openExternal });
  const user = userEvent.setup();
  openApp('/settings/trackers');

  expect(await screen.findByRole('heading', { level: 2, name: 'Trackers' })).toBeTruthy();
  await expectAccessible();

  const clientInputs = screen.getAllByRole('textbox', { name: 'Client ID' });
  await user.type(clientInputs[0], '12345');
  await user.click(screen.getByRole('button', { name: 'Sign in with AniList' }));

  await waitFor(() => expect(openExternal).toHaveBeenCalledOnce());
  const tokenInput = await screen.findByRole('textbox', { name: 'Paste access token' });
  await user.type(tokenInput, 'fake-token');
  await user.click(screen.getByRole('button', { name: 'Complete sign-in' }));

  expect(await screen.findByText('Signed in as LanternWatcher')).toBeTruthy();

  await user.click(screen.getByRole('button', { name: 'Sync now' }));
  expect(await screen.findAllByText(/Synced AniList: 2 pulled, 1 pushed, 0 merged/)).not.toEqual([]);

  await user.click(screen.getByRole('button', { name: 'Disconnect' }));
  await waitFor(() => expect(screen.queryByText('Signed in as LanternWatcher')).toBeNull());
});
