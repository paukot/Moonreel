// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { emit } from '@tauri-apps/api/event';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it } from 'vitest';
import { installMocks, type Answers } from '../../api/mocks';
import { playingFixture } from '../../api/mocks/player';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { commands } from '../../api/commands';
import { openApp } from '../../test/app';

afterEach(clearMocks);

function open(path: string, names: ScenarioName[] = [], more: Answers = {}) {
  const { answers, player, pictures, engine, setup } = scenario(names);
  installMocks({ ...answers, ...more }, player, pictures, engine, setup);
  openApp(path);
  return userEvent.setup();
}

const failing = (code: string, params?: Record<string, string>): Answers => ({
  engine_search: () => Promise.reject({ code, params, retryable: false }),
});

const focused = async (name: string) => {
  const row = await screen.findByRole('heading', { level: 3, name });
  await waitFor(() => expect(document.activeElement).toBe(row));
};

it.each([
  ['engine.runtime_missing', undefined, 'Open Tools', 'Shell'],
  ['engine.dependency_missing', { program: 'yt-dlp' }, 'Open Tools', 'Download tools'],
  ['engine.cloudflare_blocked', undefined, 'Install protection helper', 'Site protection help'],
])('leads from a search that failed with %s to its row', async (code, params, label, row) => {
  const user = open('/search?q=lantern', [], failing(code, params));

  await user.click(await screen.findByRole('button', { name: label }));

  await focused(row);
  // The page is where the row is, so it offers no way to itself.
  expect(screen.queryByRole('button', { name: label })).toBeNull();
});

it('offers only to try again where the protection helper is there already', async () => {
  const { setup } = scenario([]);
  installMocks(
    { ...failing('engine.cloudflare_blocked') },
    {},
    true,
    {},
    {
      ...setup,
      own: { curl_impersonate: '2.4.2' },
    },
  );
  // The Tools page first: it reads what is there, so that the error is drawn knowing it.
  const router = openApp('/settings/tools');
  await screen.findByRole('heading', { level: 3, name: 'Site protection help' });
  await act(() => router.navigate('/search?q=lantern'));
  await screen.findByRole('button', { name: 'Retry' });

  expect(screen.queryByRole('button', { name: /protection|Open Tools/ })).toBeNull();
});

it('offers no way to the tools for an error that is about none', async () => {
  open('/search?q=lantern', [], failing('engine.network'));

  await screen.findByRole('button', { name: 'Retry' });

  expect(screen.queryByRole('button', { name: 'Open Tools' })).toBeNull();
});

it('leads from the Engine page to the protection helper', async () => {
  const user = open('/settings/engine');

  expect(await screen.findByText('Not installed')).toBeTruthy();
  await user.click(screen.getByRole('link', { name: 'Open Tools' }));

  await focused('Site protection help');
});

it('leads from the bar of a playback without a player to its row', async () => {
  const user = open('/search');
  await screen.findByRole('heading', { level: 1, name: 'Search' });

  await act(() =>
    emit('moonreel://player/state', {
      ...playingFixture,
      state: 'error',
      error: { code: 'player.no_backend', params: { reason: 'not_installed' }, retryable: false },
    }),
  );
  await user.click(await screen.findByRole('button', { name: 'Open Tools' }));

  await focused('Video player');
});

it('closes the download dialog on the way to the tools', async () => {
  const user = open('/show/1', ['no-tools']);
  const button = await screen.findByRole('button', { name: 'Download' });
  await waitFor(() => expect(button).toHaveProperty('disabled', false));
  await user.click(button);
  const dialog = await screen.findByRole('dialog');

  await user.click(await within(dialog).findByRole('button', { name: 'Install download tools' }));

  await focused('Download tools');
  expect(screen.queryByRole('dialog')).toBeNull();
});

/** Moonreel's copy of the helper is there, and "Use it" is off. */
async function openWithHelperOff(path: string, more: Answers = {}) {
  const { setup } = scenario([]);
  installMocks(more, {}, true, {}, { ...setup, own: { curl_impersonate: '2.4.2' } });
  await commands.settings_set('engine.use_curl_impersonate', 'off');
  openApp(path);
  return userEvent.setup();
}

it('leads to the switch, and offers no installation, where the helper is switched off', async () => {
  const user = await openWithHelperOff('/search?q=lantern', failing('engine.cloudflare_blocked'));

  await user.click(await screen.findByRole('button', { name: 'Open Tools' }));

  await focused('Site protection help');
  const row = screen.getByRole('heading', { level: 3, name: 'Site protection help' }).closest('li') as HTMLElement;
  expect(within(row).getAllByText('Switched off')).not.toHaveLength(0);
  expect(within(row).queryByRole('button', { name: /^Install/ })).toBeNull();
  expect(within(row).getByRole('switch', { name: 'Use it' }).getAttribute('aria-checked')).toBe('false');
});

it('calls a helper that is switched off so on the Engine page', async () => {
  await openWithHelperOff('/settings/engine');

  expect(await screen.findByText('Switched off')).toBeTruthy();
  expect(screen.queryByText('Not installed')).toBeNull();
});
