// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../../api/mocks';
import { scenario } from '../../api/mocks/scenarios';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => clearMocks());

async function open(answers: Answers = {}) {
  installMocks(answers);
  const user = userEvent.setup();
  openApp('/settings/downloads');
  await screen.findByRole('textbox', { name: 'File names' });
  return user;
}

const field = (name: string) => screen.getByRole('textbox', { name });

it('shows what a template would call a file, and keeps one that is refused out', async () => {
  const set = vi.fn(() => null);
  const user = await open({ settings_set: set });
  expect(await screen.findByText(/^Example: .+\.mp4$/)).toBeTruthy();
  await expectAccessible();

  await user.clear(field('File names'));
  await user.type(field('File names'), 'x.mkv');

  expect((await screen.findByRole('alert')).textContent).toContain('This name cannot be used.');
  expect(screen.queryByText(/^Example:/)).toBeNull();
  expect(set).not.toHaveBeenCalled();
});

it('takes a whole number for a limit, and says what else it does not take', async () => {
  const set = vi.fn(() => null);
  const user = await open({ settings_set: set });

  await user.clear(field('Free space to keep (GB)'));
  await user.type(field('Free space to keep (GB)'), '101{Enter}');
  expect((await screen.findByRole('alert')).textContent).toContain('from 0 to 100');
  expect(set).not.toHaveBeenCalled();

  await user.clear(field('Speed limit (KiB/s)'));
  await user.type(field('Speed limit (KiB/s)'), '500{Enter}');
  await waitFor(() => expect(set).toHaveBeenCalledWith({ key: 'downloads.speed_limit', value: 500 }));
});

it('chooses a folder, and gives the one for unfinished files back', async () => {
  const user = await open();

  await user.click(screen.getByRole('button', { name: 'Change… Folder for unfinished files' }));
  expect(await screen.findByText('/mnt/videos')).toBeTruthy();
  await user.click(screen.getByRole('button', { name: 'Use the download folder' }));

  expect(await screen.findByText('Inside the download folder')).toBeTruthy();
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Change… Folder for unfinished files' }));
});

it('says why a folder is not taken', async () => {
  const user = await open(scenario(['settings-folder-refused']).answers);

  await user.click(screen.getByRole('button', { name: 'Change… Download folder' }));

  expect((await screen.findByRole('alert')).textContent).toBe('This folder cannot be used.');
});

it('asks before it resets the folders and names', async () => {
  const reset = vi.fn(() => null);
  const user = await open({ settings_reset: reset });

  await user.click(screen.getByRole('button', { name: 'Reset this page' }));
  const dialog = await screen.findByRole('dialog', { name: 'Reset this page?' });
  expect(within(dialog).getByText(/No file is moved or deleted/)).toBeTruthy();
  await user.click(within(dialog).getByRole('button', { name: 'Reset' }));

  await waitFor(() => expect(reset).toHaveBeenCalledWith({ page: 'downloads' }));
});

it('keeps what closing the window does during downloads', async () => {
  const set = vi.fn(() => null);
  const user = await open({ settings_set: set });

  await user.click(screen.getByRole('combobox', { name: 'When the window is closed during downloads' }));
  await user.click(await screen.findByRole('option', { name: 'Pause and quit' }));

  await waitFor(() => expect(set).toHaveBeenCalledWith({ key: 'downloads.on_close', value: 'pause' }));
});

it('lets the computer sleep during downloads again', async () => {
  const set = vi.fn(() => null);
  const user = await open({ settings_set: set });

  await user.click(screen.getByRole('switch', { name: 'Keep the computer awake while downloading' }));

  await waitFor(() => expect(set).toHaveBeenCalledWith({ key: 'downloads.prevent_sleep', value: false }));
});
