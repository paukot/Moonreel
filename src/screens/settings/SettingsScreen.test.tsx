// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../../api/mocks';
import { enginePacksFixture, engineStatusFixture } from '../../api/mocks/engine';
import { anicliFixture } from '../../api/mocks/library';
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

/** Once the page is drawn: its settings are there. */
const page = () => screen.findByRole('switch', { name: 'Add shows to Watching' });
const press = async (name: string) => {
  const user = userEvent.setup();
  await page();
  await user.click(screen.getByRole('button', { name }));
  return user;
};
const dialog = () => screen.findByRole('dialog', { name: 'Import ani-cli history' });

/** The preview as it is, and what the import is asked for. */
function history(commit: () => unknown = () => anicliFixture) {
  return vi.fn(({ preview }: Record<string, unknown>) => (preview ? anicliFixture : commit()));
}

it('names the settings, the page that is open and its three actions', async () => {
  open();

  await page();
  expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Settings');
  const pages = screen.getByRole('navigation', { name: 'Settings pages' });
  expect(within(pages).getByRole('link', { name: 'Library' }).getAttribute('aria-current')).toBe('page');
  // The pages are in groups, each named by the word above it.
  for (const [group, first] of [
    ['App', 'General'],
    ['Watching', 'Playback'],
    ['Library', 'Library'],
    ['System', 'Engine'],
  ]) {
    const list = within(pages).getByRole('list', { name: group });
    expect(within(list).getAllByRole('link')[0].textContent).toBe(first);
  }
  const bar = screen.getByRole('navigation', { name: 'Main' });
  expect(within(bar).getByRole('link', { name: 'Settings' }).getAttribute('aria-current')).toBe('page');
  for (const name of ['Import history…', 'Export…', 'Import…']) screen.getByRole('button', { name });
  await expectAccessible();
});

it.each(['/settings', '/settings/nonsense'])('shows the General page at %s', async (path) => {
  const router = open(undefined, {}, path);

  await screen.findByRole('heading', { level: 2, name: 'General' });
  expect(router.state.location.pathname).toBe('/settings/general');
});

it('opens with Ctrl and comma, and Escape there goes to the bar', async () => {
  const user = userEvent.setup();
  open(undefined, {}, '/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });

  await user.keyboard('{Control>},{/Control}');
  await screen.findByRole('switch', { name: 'Exact match' });
  await user.keyboard('{Escape}');

  const bar = screen.getByRole('navigation', { name: 'Main' });
  expect(document.activeElement).toBe(within(bar).getByRole('link', { name: 'Settings' }));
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
  // A toast that is announced is in the page twice.
  await screen.findAllByText('Could not write /media/user/stick/library.json. Choose another place.');
  await userEvent.click(screen.getByRole('button', { name: 'Import…' }));

  await screen.findAllByText('That file is from a newer Moonreel. Update Moonreel to import it.');
});

it('shows what the history holds and imports it only when told to', async () => {
  const asked = history();
  open(undefined, { history_import_anicli: asked });

  const user = await press('Import history…');
  const box = await dialog();
  await within(box).findByText('14 shows in /home/user/.local/state/ani-cli/ani-hsts.');
  const lines = within(box)
    .getAllByRole('listitem')
    .map((line) => line.textContent);
  expect(lines).toEqual([
    '11 shows will be added to your watchlist.',
    '2 shows on your lists will get more watched episodes.',
    '1 show is here already.',
    '203 episodes will be marked as watched.',
    'Tide of Lanterns (12 episodes)From another source',
    'Paper HarbourThe episode number cannot be read',
  ]);
  expect(asked.mock.calls.map(([args]) => args.preview)).toEqual([true]);
  await expectAccessible();

  await user.click(within(box).getByRole('button', { name: 'Import 13 shows' }));

  await screen.findByText('Imported: 11 new shows, 2 updated shows, and 203 episodes.');
  await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Import ani-cli history' })).toBeNull());
  expect(asked.mock.calls.map(([args]) => args.preview)).toEqual([true, false]);
});

it.each([
  ['history-missing', `There is no ani-cli history at ${anicliFixture.file}.`],
  ['history-known', 'These shows are all here already.'],
] as const)('offers no import for %s', async (name, words) => {
  open(name);

  await press('Import history…');
  const box = await dialog();

  await within(box).findByText(words);
  expect(within(box).queryByRole('button', { name: /^Import/ })).toBeNull();
  within(box).getByRole('button', { name: 'Close' });
  await expectAccessible();
});

it('keeps Retry and the focus while the history cannot be read', async () => {
  const read = unreadable();
  open(undefined, { history_import_anicli: read.answer });
  const user = await press('Import history…');
  const box = await dialog();

  await pressAndFail(user, read);
  await expectAccessible();
  read.recover(() => anicliFixture);
  await user.click(within(box).getByRole('button', { name: 'Retry' }));

  await within(box).findByRole('button', { name: 'Import 13 shows' });
  expect(document.activeElement).toBe(within(box).getByRole('button', { name: 'Cancel' }));
});

it('says in the dialog why the import failed, until it is opened again', async () => {
  open('transfer-fails');
  const user = await press('Import history…');
  const box = await dialog();

  await user.click(await within(box).findByRole('button', { name: 'Import 13 shows' }));
  expect((await within(box).findByRole('alert')).textContent).toBe("Could not read or write Moonreel's data.");
  await expectAccessible();
  await user.click(within(box).getByRole('button', { name: 'Cancel' }));
  await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Import ani-cli history' })).toBeNull());
  await user.click(screen.getByRole('button', { name: 'Import history…' }));

  const again = await dialog();
  await within(again).findByRole('button', { name: 'Import 13 shows' });
  expect(within(again).queryByRole('alert')).toBeNull();
});

it('names only so many of the lines it cannot take', async () => {
  open('worst');

  await press('Import history…');
  const box = await dialog();

  await within(box).findByText('And 4,950 more lines.');
  // Fifty lines, and the four of what the import would do.
  expect(within(box).getAllByRole('listitem')).toHaveLength(54);
});

it('cuts a long title short and never the reason, in the title’s own language', async () => {
  const title = '葬送のフリーレン (28 episodes)';
  open(undefined, {
    history_import_anicli: () => ({ ...anicliFixture, skipped: [{ title, reason: 'legacy_id' }] }),
  });

  await press('Import history…');

  const named = await within(await dialog()).findByText(title);
  expect(named.getAttribute('lang')).toBe('ja');
  expect(named.className).toContain('line-clamp');
  const reason = within(named.closest('li')!).getByText('From another source');
  expect(reason.closest('[class*="line-clamp"]')).toBeNull();
});

it('says that it reads the history, and then what it found, where it is announced', async () => {
  let answer: (preview: typeof anicliFixture) => void = () => {};
  open(undefined, { history_import_anicli: () => new Promise((resolve) => (answer = resolve)) });
  await press('Import history…');
  const status = within(await dialog()).getByRole('status');
  expect(status.textContent).toBe('Reading the history…');

  answer(anicliFixture);

  await waitFor(() => expect(status.textContent).toBe(`14 shows in ${anicliFixture.file}.`));
});

it('offers an import only for what was read since the dialog was opened', async () => {
  let fail = () => {};
  const held = () => new Promise((_, reject) => (fail = () => reject({ code: 'storage.io', retryable: true })));
  let read: () => unknown = () => anicliFixture;
  open(undefined, { history_import_anicli: () => read() });
  const user = await press('Import history…');
  await user.click(await within(await dialog()).findByRole('button', { name: 'Cancel' }));
  await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Import ani-cli history' })).toBeNull());

  read = held;
  await user.click(screen.getByRole('button', { name: 'Import history…' }));
  const again = await dialog();
  within(again).getByText('Reading the history…');
  expect(within(again).queryByRole('button', { name: /^Import/ })).toBeNull();

  await act(async () => fail());
  await within(again).findByRole('button', { name: 'Retry' });
  expect(within(again).queryByRole('button', { name: /^Import/ })).toBeNull();
});

it('shows no failure of an earlier opening while it reads again', async () => {
  let read: () => unknown = () => Promise.reject({ code: 'storage.io', retryable: true });
  open(undefined, { history_import_anicli: () => read() });
  const user = await press('Import history…');
  const box = await dialog();
  await within(box).findByRole('button', { name: 'Retry' });
  await user.click(within(box).getByRole('button', { name: 'Close' }));
  await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Import ani-cli history' })).toBeNull());

  read = () => new Promise(() => {});
  await user.click(screen.getByRole('button', { name: 'Import history…' }));

  const again = await dialog();
  expect(within(again).getByRole('status').textContent).toBe('Reading the history…');
  expect(within(again).queryByRole('button', { name: 'Retry' })).toBeNull();
});

it('speaks of one show as one', async () => {
  const one = { ...anicliFixture, shows: 1, added: 0, updated: 0, unchanged: 1, episodes: 0, skipped: [] };
  let preview: typeof anicliFixture = one;
  open(undefined, { history_import_anicli: () => preview });
  const user = await press('Import history…');
  const box = await dialog();
  await within(box).findByText('This show is here already.');
  await user.click(within(box).getByRole('button', { name: 'Close' }));
  await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Import ani-cli history' })).toBeNull());

  // The file has lost all but one line by the time the button is pressed.
  preview = anicliFixture;
  await user.click(screen.getByRole('button', { name: 'Import history…' }));
  const button = await within(await dialog()).findByRole('button', { name: 'Import 13 shows' });
  preview = one;
  await user.click(button);

  await screen.findAllByText('This show is here already.');
});

const nothing = { added: 0, updated: 0, episodes: 0 };

it.each([
  [{ ...nothing, unchanged: 14 }, 'History imported', 'These shows are all here already.'],
  [
    { ...nothing, found: false, shows: 0, unchanged: 0, skipped: [] },
    'Nothing was imported',
    `There is no ani-cli history at ${anicliFixture.file}.`,
  ],
  [
    { ...nothing, shows: 0, unchanged: 0, skipped: [] },
    'Nothing was imported',
    `The history at ${anicliFixture.file} has nothing in it.`,
  ],
  [
    { ...nothing, shows: 0, unchanged: 0 },
    'Nothing was imported',
    `Nothing in ${anicliFixture.file} could be imported.`,
  ],
])('says what was done when the file has changed since the preview: %#', async (changed, title, message) => {
  open(undefined, { history_import_anicli: history(() => ({ ...anicliFixture, ...changed })) });
  const user = await press('Import history…');

  await user.click(await within(await dialog()).findByRole('button', { name: 'Import 13 shows' }));

  // A toast that is announced is in the page twice.
  await screen.findAllByText(title);
  await screen.findAllByText(message);
});

it.each([
  ['the settings', '/settings/general', 'settings_get_all', () => settingsFixture],
  ['the players', '/settings/players', 'player_list_backends', () => backendsFixture],
  ['the engine versions', '/settings/engine', 'engine_packs', () => enginePacksFixture],
  ['the engine status', '/settings/engine', 'engine_status', () => engineStatusFixture],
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
