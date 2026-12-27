// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../api/mocks';
import { scenario } from '../api/mocks/scenarios';
import { openApp } from '../test/app';
import { expectAccessible } from '../test/axe';

afterEach(clearMocks);

/** A host that says what the named scenario says about its data. */
function start(name: string, answers: Answers = {}) {
  const { storage } = scenario([name]);
  installMocks(answers, {}, true, {}, {}, storage);
  return openApp('/');
}

const heading = (name: string) => screen.findByRole('heading', { level: 1, name });
const button = (name: string) => screen.getByRole('button', { name });
const noButton = (name: string) => screen.queryByRole('button', { name });

it('takes the place of the app when the database is damaged', async () => {
  start('database-damaged');

  const title = await heading('Database damaged');
  await waitFor(() => expect(document.activeElement).toBe(title));
  screen.getByText("Moonreel's database is damaged.");
  screen.getByText(/^A backup from .*2026.* exists\.$/);
  for (const name of ['Restore backup', 'Start fresh', 'Export diagnostics', 'Quit']) button(name);
  expect(screen.queryByRole('navigation')).toBeNull();
  await expectAccessible();
});

it.each([
  ['Restore backup', 'Restore the backup?', 'app_restore_backup'],
  ['Start fresh', 'Start with an empty database?', 'app_start_fresh'],
])('asks before "%s", with the safe button under the focus', async (name, title, command) => {
  const run = vi.fn(() => null);
  const user = userEvent.setup();
  start('database-damaged', { [command]: run });
  await heading('Database damaged');

  await user.click(button(name));
  const dialog = await screen.findByRole('dialog', { name: title });
  await waitFor(() => expect(document.activeElement?.textContent).toBe('Cancel'));
  expect(run).not.toHaveBeenCalled();
  await expectAccessible();

  await user.click(within(dialog).getByRole('button', { name }));

  await waitFor(() => expect(run).toHaveBeenCalledOnce());
  // The app is ending: nothing can be asked a second time.
  expect(within(dialog).getByRole<HTMLButtonElement>('button', { name: 'Cancel' }).disabled).toBe(true);
});

it('tells when the database could not be replaced, and stays', async () => {
  const user = userEvent.setup();
  start('database-damaged', scenario(['reset-fails']).answers);
  await heading('Database damaged');

  await user.click(button('Start fresh'));
  await user.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Start fresh' }));

  await screen.findAllByText("Could not read or write Moonreel's data.");
  await waitFor(() => expect(screen.queryByRole('dialog', { name: /empty database/ })).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(button('Start fresh')));
});

it('says why it cannot restart', async () => {
  const user = userEvent.setup();
  const refused = () => Promise.reject({ code: 'app.cannot_restart', retryable: false });
  start('database-damaged', { app_restore_backup: refused });
  await heading('Database damaged');

  await user.click(button('Restore backup'));
  await user.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Restore backup' }));

  await screen.findAllByText('Moonreel was moved or renamed since it started. Close it and start it again.');
});

it('offers nothing to restore without a backup', async () => {
  start('database-damaged-no-backup');

  await heading('Database damaged');

  button('Start fresh');
  expect(noButton('Restore backup')).toBeNull();
  expect(screen.queryByText(/A backup from/)).toBeNull();
});

it('leaves the data alone when it could not be updated, and names the copy', async () => {
  start('database-not-updated');

  await heading('Data not updated');

  screen.getByText('Moonreel could not update its data. Your previous data was kept.');
  screen.getByText(/moonreel\.db\.bak-9/);
  button('Export diagnostics');
  button('Quit');
  expect(noButton('Restore backup')).toBeNull();
  expect(noButton('Start fresh')).toBeNull();
});

it('quits', async () => {
  const quit = vi.fn(() => null);
  const user = userEvent.setup();
  start('database-not-updated', { app_quit: quit });
  await heading('Data not updated');

  await user.click(button('Quit'));

  await waitFor(() => expect(quit).toHaveBeenCalledOnce());
});
