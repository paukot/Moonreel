// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(clearMocks);

it('turns the notification about finished downloads off', async () => {
  const set = vi.fn(() => null);
  installMocks({ settings_set: set });
  const user = userEvent.setup();
  openApp('/settings/notifications');

  const wanted = await screen.findByRole('switch', { name: 'Tell me when downloads finish' });
  await expectAccessible();
  await user.click(wanted);

  await waitFor(() => expect(set).toHaveBeenCalledWith({ key: 'notifications.download_finished', value: false }));
});
