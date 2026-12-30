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
import { pressAndFail, unreadable } from '../../test/retry';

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

it.each(['1000', '1 000', '1,000', '1.000', "1'000"])('takes %s as a thousand', async (typed) => {
  const stored: unknown[] = [];
  const { user } = await open({}, { settings_set: ({ value }) => (stored.push(value), null) });
  const field = screen.getByRole('textbox', { name: 'Picture cache' });

  await user.clear(field);
  await user.type(field, `${typed}{Enter}`);

  await waitFor(() => expect(stored).toEqual([1000]));
});

it('shows the log at a level or more serious, and copies it as the file has it', async () => {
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
  expect(lines.at(-1)).toContain('DEBUG moonreel_tools::process: program="mpv"');
});

it('offers diagnostics when the log cannot be read for a fault of Moonreel', async () => {
  const { user } = await open({}, { app_read_log: () => Promise.reject({ code: 'app.internal', retryable: false }) });

  await user.click(button(/^Show log/));

  const failure = await within(await screen.findByRole('dialog')).findByRole('alert');
  expect(within(failure).getByRole('button', { name: 'Export diagnostics' })).toBeTruthy();
});

it('keeps Retry and the focus while the log cannot be read, and then goes to Close', async () => {
  const read = unreadable();
  const { user } = await open({}, { app_read_log: read.answer });
  await user.click(button(/^Show log/));
  const retry = await screen.findByRole('button', { name: 'Retry' });

  await pressAndFail(user, read);
  read.recover(() => logFixture);
  await user.click(retry);

  await waitFor(() => expect(retry.isConnected).toBe(false));
  const close = within(screen.getByRole('dialog')).getByRole('button', { name: 'Close' });
  await waitFor(() => expect(document.activeElement).toBe(close));
});

it('says nothing about the last reading of the log when it is opened again', async () => {
  const read = unreadable();
  const { user } = await open({}, { app_read_log: read.answer });
  await user.click(button(/^Show log/));
  await screen.findByRole('button', { name: 'Retry' });
  await user.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Close' }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());

  read.hang();
  await user.click(button(/^Show log/));

  await screen.findByRole('dialog');
  expect(screen.queryByRole('button', { name: 'Retry' })).toBeNull();
  await read.end();
  await screen.findByRole('button', { name: 'Retry' });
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

it.each([
  [/^Clear image cache/, 'Clear', { scope: 'image_cache' }, 'Image cache cleared.'],
  [/^Clear metadata cache/, 'Clear', { scope: 'metadata_cache' }, 'Metadata cache cleared.'],
])('asks before it does what %s says, with the safe button first', async (open_, confirm, wanted, done) => {
  const asked: unknown[] = [];
  const { user } = await open(
    {},
    {
      app_reset: (args) => {
        asked.push(args);
        return null;
      },
    },
  );

  await user.click(button(open_));
  const dialog = await screen.findByRole('dialog');
  await waitFor(() => expect(document.activeElement).toBe(within(dialog).getByRole('button', { name: 'Cancel' })));
  expect(asked).toEqual([]);
  await expectAccessible();
  await user.click(within(dialog).getByRole('button', { name: confirm }));

  await waitFor(() => expect(screen.getByRole('region', { name: 'Messages' }).textContent).toContain(done));
  expect(asked).toEqual([wanted]);
});

it('resets every page at once, after saying what is lost', async () => {
  const asked: unknown[] = [];
  const { user, store } = await open(
    { 'network.proxy': 'socks5://127.0.0.1:9050' },
    {
      settings_reset: (args) => {
        asked.push(args);
        store({ 'network.proxy': '' });
        return null;
      },
    },
  );

  await user.click(button(/^Reset all settings/));
  const dialog = await screen.findByRole('dialog');
  expect(dialog.textContent).toContain('Your library folders, lists, history and local files stay.');
  await user.click(within(dialog).getByRole('button', { name: 'Reset all' }));

  await waitFor(() => expect((screen.getByRole('textbox', { name: 'Proxy' }) as HTMLInputElement).value).toBe(''));
  // Without a page, which is every page.
  expect(asked).toEqual([{ page: undefined }]);
});

it('takes a refusal away with the value it was about when all settings are reset', async () => {
  const { user } = await open(
    {},
    {
      settings_set: () => Promise.reject({ code: 'app.setting_invalid', retryable: false }),
      settings_reset: () => null,
    },
  );
  for (const name of ['Proxy', 'Picture cache']) {
    const field = screen.getByRole('textbox', { name });
    await user.clear(field);
    await user.type(field, '50{Enter}');
  }
  await waitFor(() => expect(screen.getAllByRole('alert')).toHaveLength(2));

  await user.click(button(/^Reset all settings/));
  const dialog = await screen.findByRole('dialog');
  await user.click(within(dialog).getByRole('button', { name: 'Reset all' }));

  await screen.findAllByText('Settings reset.');
  await waitFor(() => expect(screen.queryAllByRole('alert')).toEqual([]));
});

it('says that the media folders stay before it deletes all data, and stays busy until the app ends', async () => {
  const asked: unknown[] = [];
  const { user } = await open(
    {},
    {
      app_reset: (args) => {
        asked.push(args);
        return null;
      },
    },
  );

  await user.click(button(/^Delete all data/));
  const dialog = await screen.findByRole('dialog');
  expect(dialog.textContent).toContain('Your local media folders stay untouched on disk.');
  await expectAccessible();
  const confirm = within(dialog).getByRole('button', { name: 'Delete all data' });
  await user.dblClick(confirm);

  await waitFor(() => expect(asked).toEqual([{ scope: 'everything' }]));
  await user.keyboard('{Escape}');
  expect(screen.getByRole('dialog')).toBe(dialog);
  expect(confirm.getAttribute('aria-busy')).toBe('true');
  expect((within(dialog).getByRole('button', { name: 'Cancel' }) as HTMLButtonElement).disabled).toBe(true);
});

it('tells once when the data cannot be deleted', async () => {
  const { user } = await open({}, { app_reset: () => Promise.reject({ code: 'storage.io', retryable: false }) });

  await user.click(button(/^Delete all data/));
  await user.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Delete all data' }));

  await waitFor(() => {
    const told = screen.getByRole('region', { name: 'Messages' }).textContent ?? '';
    expect(told.split("Could not read or write Moonreel's data.")).toHaveLength(2);
  });
});
