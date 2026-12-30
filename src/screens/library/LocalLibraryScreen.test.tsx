// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { commands } from '../../api/commands';
import { installMocks, type Answers } from '../../api/mocks';
import { localShowsFixture } from '../../api/mocks/localLibrary';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { NO_SHELF_FILTERS, useShelfStore } from '../../features/local/shelf';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { pressAndFail, unreadable } from '../../test/retry';

beforeEach(() => useShelfStore.setState({ tab: 'shows', view: 'grid', sort: 'recent', filters: NO_SHELF_FILTERS }));
afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
});

function open(name?: ScenarioName, more: Answers = {}) {
  const { answers, pictures } = scenario(name ? [name] : []);
  installMocks({ ...answers, ...more }, {}, pictures);
  return openApp('/library');
}

const shows = async () => within(await screen.findByRole('list', { name: 'Shows' })).getAllByRole('listitem');
const ALL = localShowsFixture().length;

it('says what each folder holds, and how much there is in all', async () => {
  open();
  await shows();

  const folder = within(screen.getByRole('list', { name: 'Library folders' })).getByRole('listitem');
  expect(folder.textContent).toContain('Downloads');
  expect(folder.textContent).toContain('41 files');
  expect(screen.getAllByText(`${ALL} shows`)).toHaveLength(2);
  await expectAccessible();
});

it('narrows the shows to those with episodes missing, and back', async () => {
  open();
  const user = userEvent.setup();
  expect(await shows()).toHaveLength(ALL);

  await user.click(screen.getByRole('button', { name: 'Incomplete' }));
  await waitFor(async () => expect((await shows()).length).toBeLessThan(ALL));

  await user.type(screen.getByRole('searchbox', { name: 'Filter your library…' }), 'no such show');
  await user.click(await screen.findByRole('button', { name: 'Clear filters' }));
  expect(await shows()).toHaveLength(ALL);
});

it('has a table with the episodes, the size and the day each was added', async () => {
  open();
  const user = userEvent.setup();
  await shows();

  await user.click(screen.getByRole('radio', { name: 'Table' }));

  const [first] = await shows();
  expect(first!.textContent).toMatch(/Episodes on disk: .*Size: .*Added: /);
  await expectAccessible();
});

it('shows what takes the room, the largest first', async () => {
  open();
  const user = userEvent.setup();
  await shows();

  await user.click(screen.getByRole('tab', { name: 'Disk use' }));

  const list = await screen.findByRole('list', { name: 'By show' });
  expect(within(list).getAllByRole('listitem')).toHaveLength(ALL);
  expect(screen.getByRole('heading', { name: 'By folder' })).toBeTruthy();
  await expectAccessible();
});

it('names a folder without a show by a search of AniList', async () => {
  const matched = vi.spyOn(commands, 'local_group_match');
  open();
  const user = userEvent.setup();
  await user.click(await screen.findByRole('tab', { name: 'Unmatched (1)' }));

  await user.click(await screen.findByRole('button', { name: /^Unknown Fan Project/ }));
  const dialog = await screen.findByRole('dialog', { name: 'Match “Unknown Fan Project”' });
  const field = within(dialog).getByRole('textbox', { name: 'Search AniList title…' });
  await user.clear(field);
  await user.type(field, 'lantern');
  const [first] = within(await within(dialog).findByRole('list', { name: 'Shows on AniList' })).getAllByRole('button');
  await expectAccessible(dialog);
  await user.click(first!);

  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(matched).toHaveBeenCalledWith(99, expect.any(Number));
});

it('invites to add a folder where there is none', async () => {
  open('empty');

  expect(await screen.findByText(/^No folder yet/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Scan folders' })).toBeNull();
  await expectAccessible();
});

const fails = () => Promise.reject({ code: 'storage.io', retryable: true });

it.each([
  ['local_root_add', 'Add folder'],
  ['local_scan', 'Scan folders'],
  ['local_root_remove', /^Remove /],
  ['local_purge_missing', /missing/],
] as const)('says why %s failed', async (command, name) => {
  const [gone] = localShowsFixture();
  const { anilist_id } = gone!.card.show;
  const availability = { ...gone!.card.availability!, missing_count: 2 };
  open(undefined, { local_availability: () => [{ anilist_id, availability, info: null }], [command]: fails });
  const user = userEvent.setup();
  await shows();

  await user.click(screen.getAllByRole('button', { name })[0]!);

  await screen.findAllByText("Could not read or write Moonreel's data.");
});

it.each([
  ['shows', 'local_shows', 'disk', localShowsFixture],
  ['folders without a show', 'local_unmatched_list', 'unmatched', () => []],
] as const)('gives the focus on once Retry has read the %s', async (_, command, tab, value) => {
  const read = unreadable();
  useShelfStore.setState({ tab });
  open(undefined, { [command]: read.answer });
  const user = userEvent.setup();

  await pressAndFail(user, read);
  read.recover(value);
  await user.click(screen.getByRole('button', { name: 'Retry' }));

  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1 })));
});
