// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../../api/mocks';
import { backendsFixture } from '../../api/mocks/player';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { settingsFixture } from '../../api/mocks/settings';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { pressAndFail, unreadable } from '../../test/retry';

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
});

function open(name?: ScenarioName, more: Answers = {}, path = '/settings/library') {
  const { answers, pictures } = scenario(name ? [name] : []);
  installMocks({ ...answers, ...more }, {}, pictures);
  return openApp(path);
}

const page = () => screen.findByRole('switch', { name: 'Add shows to Watching' });
const press = async (name: string) => {
  const user = userEvent.setup();
  await page();
  await user.click(screen.getByRole('button', { name }));
  return user;
};

it('names the settings, the page that is open, local folders, and export/import actions', async () => {
  open();

  await page();
  expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Settings');
  const pages = screen.getByRole('navigation', { name: 'Settings pages' });
  expect(within(pages).getByRole('link', { name: 'Library' }).getAttribute('aria-current')).toBe('page');
  for (const [group, first] of [
    ['Library and watching', 'Library'],
    ['Interface', 'General'],
    ['System', 'Privacy'],
  ]) {
    const list = within(pages).getByRole('list', { name: group });
    expect(within(list).getAllByRole('link')[0].textContent).toBe(first);
  }
  const bar = screen.getByRole('navigation', { name: 'Main' });
  expect(within(bar).getByRole('button', { name: 'Accounts and settings' }).getAttribute('aria-current')).toBe('true');
  await screen.findByRole('button', { name: 'Scan folders' });
  for (const name of ['Add folder', 'Scan folders', 'Export…', 'Import…']) screen.getByRole('button', { name });
  await expectAccessible();
});

it.each(['/settings', '/settings/nonsense'])('shows the Library page at %s', async (path) => {
  const router = open(undefined, {}, path);

  await screen.findByRole('heading', { level: 2, name: 'Library' });
  expect(router.state.location.pathname).toBe('/settings/library');
});

it('filters settings pages by keyword', async () => {
  const user = userEvent.setup();
  open();
  await page();

  const filter = screen.getByRole('textbox', { name: 'Filter settings…' });
  await user.type(filter, 'gamepad');

  const pages = screen.getByRole('navigation', { name: 'Settings pages' });
  expect(within(pages).getByRole('link', { name: 'General' })).toBeTruthy();
  expect(within(pages).queryByRole('link', { name: 'About' })).toBeNull();
});

it('opens with Ctrl and comma, and Escape there goes to the bar', async () => {
  const user = userEvent.setup();
  open(undefined, {}, '/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });

  await user.keyboard('{Control>},{/Control}');
  await screen.findByRole('switch', { name: 'Scan folders on startup' });
  await user.keyboard('{Escape}');

  const bar = screen.getByRole('navigation', { name: 'Main' });
  expect(document.activeElement).toBe(within(bar).getByRole('button', { name: 'Accounts and settings' }));
});

it('changes the page from the select that a narrow window has, in the same place of the history', async () => {
  const user = userEvent.setup();
  const router = open(undefined, {}, '/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });
  await act(() => router.navigate('/settings/library'));

  await user.click(await screen.findByRole('combobox', { name: 'Settings pages' }));
  await user.click(await screen.findByRole('option', { name: 'Players' }));

  await screen.findByRole('heading', { level: 2, name: 'Players' });
  expect(router.state.location.pathname).toBe('/settings/players');
  await act(() => router.navigate(-1));
  expect(router.state.location.pathname).toBe('/history');
});

it('says where an export went, and nothing when no file was chosen', async () => {
  const exported = vi.fn(() => null as unknown);
  open(undefined, { library_export: exported });

  await press('Export…');
  await waitFor(() => expect(exported).toHaveBeenCalledOnce());
  await waitFor(() => expect(screen.getByRole('button', { name: 'Export…' }).getAttribute('aria-busy')).toBeNull());
  expect(screen.queryByText('Library exported')).toBeNull();

  exported.mockReturnValue({ file: '/home/user/library.json', shows: 2, history: 5 });
  await userEvent.click(screen.getByRole('button', { name: 'Export…' }));

  await screen.findByText('2 shows on your lists saved to /home/user/library.json.');
});

it('says what an import added', async () => {
  open();

  await press('Import…');

  await screen.findByText('Imported: 2 new shows, 1 updated show, 14 episodes, and 30 history entries.');
});

it('says when everything in the file was here already', async () => {
  open(undefined, {
    library_import: () => ({ added: 0, updated: 0, episodes: 0, history: 0, hidden: 0 }),
  });

  await press('Import…');

  await screen.findByText('Everything in that file was here already.');
});

it('says why a file was not exported or imported', async () => {
  open('transfer-fails');

  await press('Export…');
  await screen.findAllByText('Could not write /media/user/stick/library.json. Choose another place.');
  await userEvent.click(screen.getByRole('button', { name: 'Import…' }));

  await screen.findAllByText('That file is from a newer Moonreel. Update Moonreel to import it.');
});

it.each([
  ['the settings', '/settings/general', 'settings_get_all', () => settingsFixture],
  ['the players', '/settings/players', 'player_list_backends', () => backendsFixture],
])('puts the focus on the title of the page once Retry has read %s', async (_, path, command, value) => {
  const read = unreadable();
  open(undefined, { [command]: read.answer }, path);
  const user = userEvent.setup();

  const retry = await screen.findByRole('button', { name: 'Retry' });
  await pressAndFail(user, read);
  read.recover(value);
  await user.click(retry);

  await waitFor(() => expect(retry.isConnected).toBe(false));
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('heading', { level: 2 })));
});
