// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import type { Settings } from '../../api/bindings/Settings';
import { installMocks, type Answers } from '../../api/mocks';
import { logFixture, settingsFixture } from '../../api/mocks/settings';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => {
  clearMocks();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

async function open(stored: Partial<Settings> = {}, more: Answers = {}) {
  let settings: Settings = { ...settingsFixture, ...stored };
  installMocks({
    settings_get_all: () => settings,
    settings_set: ({ key, value }) => {
      settings = { ...settings, [String(key)]: value };
      return null;
    },
    ...more,
  });
  openApp('/settings/advanced');
  await screen.findByRole('textbox', { name: 'Proxy' });
  return { user: userEvent.setup(), store: (next: Partial<Settings>) => (settings = { ...settings, ...next }) };
}

const button = (name: RegExp) => screen.getByRole('button', { name });

it('says what numbers the picture cache takes', async () => {
  const { user } = await open(
    {},
    { settings_set: () => Promise.reject({ code: 'app.setting_invalid', retryable: false }) },
  );
  const field = screen.getByRole('textbox', { name: 'Picture cache' });

  await user.clear(field);
  await user.type(field, '50{Enter}');

  expect((await screen.findByRole('alert')).textContent).toBe('Type a number from 100 to 5000.');
});

it('shows the log at a level or graver, and copies it as the file has it', async () => {
  const { user } = await open();

  await user.click(button(/^Show log/));
  const log = await screen.findByRole('dialog');
  const entries = () => within(within(log).getByRole('list', { name: /^Log entries/ })).getAllByRole('listitem');
  await waitFor(() => expect(entries()).toHaveLength(3));
  expect(entries()[0]?.textContent).toContain('a picture could not be kept');
  await expectAccessible();

  await user.click(within(log).getByRole('combobox'));
  await user.click(await screen.findByRole('option', { name: 'Debug' }));
  await waitFor(() => expect(entries()).toHaveLength(logFixture.length));

  await user.click(within(log).getByRole('button', { name: 'Copy' }));
  const copied = await navigator.clipboard.readText();
  const lines = copied.split('\n');
  expect(lines[0]).toBe('2026-12-26T14:00:00.000Z ERROR moonreel_desktop_lib::logging: panicked message="no message"');
  expect(lines.at(-1)).toContain('DEBUG moonreel_tools::process: program="ani-cli"');
});

it('offers diagnostics when the log cannot be read for a fault of Moonreel', async () => {
  const { user } = await open({}, { app_read_log: () => Promise.reject({ code: 'app.internal', retryable: false }) });

  await user.click(button(/^Show log/));

  const failure = await within(await screen.findByRole('dialog')).findByRole('alert');
  expect(within(failure).getByRole('button', { name: 'Export diagnostics' })).toBeTruthy();
});

it('opens the folder of the logs, and tells once when it cannot', async () => {
  let asked = 0;
  const { user } = await open(
    {},
    {
      app_open_logs_folder: () => {
        asked += 1;
        return Promise.reject({ code: 'app.internal', retryable: false });
      },
    },
  );

  await user.click(button(/^Open logs folder/));

  await waitFor(() => {
    const told = screen.getByRole('region', { name: 'Messages' }).textContent ?? '';
    expect(told.split('Something went wrong inside Moonreel.')).toHaveLength(2);
  });
  expect(asked).toBe(1);
});

it('writes diagnostics without titles unless the box is cleared, and stays when no place was chosen', async () => {
  const asked: unknown[] = [];
  let chosen = false;
  const { user } = await open(
    {},
    {
      app_export_diagnostics: ({ removeTitles }) => {
        asked.push(removeTitles);
        return chosen;
      },
    },
  );

  await user.click(button(/^Export diagnostics/));
  const dialog = await screen.findByRole('dialog');
  const box = within(dialog).getByRole('checkbox', { name: 'Remove show titles' });
  expect(box.getAttribute('aria-checked')).toBe('true');
  await expectAccessible();
  const save = within(dialog).getByRole('button', { name: 'Export' });
  await user.click(save);
  await waitFor(() => expect(save.getAttribute('aria-busy')).toBeNull());
  expect(screen.getByRole('dialog')).toBe(dialog);

  await user.click(box);
  chosen = true;
  await user.click(save);

  await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Export diagnostics' })).toBeNull());
  expect(asked).toEqual([true, false]);
  expect(screen.getByRole('region', { name: 'Messages' }).textContent).toContain('Diagnostics saved.');
});

it('says in the dialog why the file could not be written', async () => {
  const { user } = await open(
    {},
    {
      app_export_diagnostics: () =>
        Promise.reject({ code: 'app.export_failed', params: { path: '/media/stick/report.zip' }, retryable: false }),
    },
  );

  await user.click(button(/^Export diagnostics/));
  await user.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Export' }));

  const alert = await within(screen.getByRole('dialog')).findByRole('alert');
  expect(alert.textContent).toContain('/media/stick/report.zip');
});

it('reads the settings again while the level is Debug, which the host ends by itself', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const { store } = await open({ 'advanced.log_level': 'debug' });
  const level = screen.getByRole('combobox', { name: 'Log level' });
  expect(level.textContent).toContain('Debug');

  store({ 'advanced.log_level': 'info' });
  await act(() => vi.advanceTimersByTimeAsync(60_000));

  await waitFor(() => expect(level.textContent).toContain('Info'));
});
