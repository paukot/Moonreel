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

it.each(['Shows', 'By show'])('does not say on each card that it is on disk (%s)', async (name) => {
  open();
  await shows();
  if (name === 'By show') await userEvent.setup().click(screen.getByRole('tab', { name: 'Disk use' }));

  const list = await screen.findByRole('list', { name });
  expect(within(list).getAllByRole('listitem')).toHaveLength(ALL);
  expect(list.textContent).not.toMatch(/\d eps|On disk/);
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

it('opens the folder of a show that takes room', async () => {
  const revealed = vi.spyOn(commands, 'local_reveal_file');
  open();
  const user = userEvent.setup();
  await user.click(await screen.findByRole('tab', { name: 'Disk use' }));
  const [first] = within(await screen.findByRole('list', { name: 'By show' })).getAllByRole('listitem');

  await user.click(within(first!).getByRole('button', { name: /^Open the folder of / }));

  await waitFor(() => expect(revealed).toHaveBeenCalledWith(expect.any(Number)));
});

it('names a folder without a show by a search of AniList', async () => {
  const matched = vi.spyOn(commands, 'local_group_match');
  open();
  const user = userEvent.setup();
  await user.click(await screen.findByRole('tab', { name: 'Unmatched (4)' }));

  await user.click(await screen.findByRole('button', { name: 'Match Unknown Fan Project OVA' }));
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

const addressOf = (image: HTMLElement) => decodeURIComponent(image.getAttribute('src') ?? '');

const folders = async () =>
  within(await screen.findByRole('list', { name: 'Folders without a show' })).getAllByRole('listitem');

it('says what a folder is taken for, and settles it with one press', async () => {
  const matched = vi.spyOn(commands, 'local_group_match');
  open();
  const user = userEvent.setup();
  await user.click(await screen.findByRole('tab', { name: 'Unmatched (4)' }));
  const guessed = (await folders())[3]!;
  expect(guessed.textContent).toContain('Probably The Lantern Keeper: Second Watch');
  expect(screen.getAllByText('Confirm')).toHaveLength(1);
  await expectAccessible();

  await user.click(within(guessed).getByRole('button', { name: /^Confirm The Lantern Keeper/ }));

  await waitFor(async () => expect(await folders()).toHaveLength(3));
  expect(matched).toHaveBeenCalledWith(96, 2);
  // The list goes on by the keys where it was.
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Match TLK Season 2' })));
});

it('has a frame of an episode as the cover of a folder', async () => {
  // Without pictures each has the address that was asked for.
  open('no-pictures');
  const user = userEvent.setup();
  await user.click(await screen.findByRole('tab', { name: 'Unmatched (4)' }));

  const cover = await screen.findByRole('img', { name: 'Unknown Fan Project' });
  expect(addressOf(cover)).toContain('episode-thumb');
});

it('says why a folder could not be settled', async () => {
  open(undefined, { local_group_match: () => Promise.reject({ code: 'storage.io', retryable: true }) });
  const user = userEvent.setup();
  await user.click(await screen.findByRole('tab', { name: 'Unmatched (4)' }));
  await user.click(await screen.findByRole('button', { name: /^Confirm The Lantern Keeper/ }));

  expect(await screen.findAllByText("Could not read or write Moonreel's data.")).not.toHaveLength(0);
  expect(await folders()).toHaveLength(4);
});

it('searches for the next folder of a name by what the last one was found by', async () => {
  const searched = vi.spyOn(commands, 'catalog_search_metadata');
  open();
  const user = userEvent.setup();
  await user.click(await screen.findByRole('tab', { name: 'Unmatched (4)' }));
  await user.click(await screen.findByRole('button', { name: 'Match TLK Season 1' }));
  let dialog = await screen.findByRole('dialog', { name: 'Match “TLK”' });
  expect(within(dialog).getByText('TLK S01-S02/S01')).toBeTruthy();
  const field = within(dialog).getByRole('textbox', { name: 'Search AniList title…' });
  await user.clear(field);
  await user.type(field, 'keeper');
  await waitFor(() => expect(searched).toHaveBeenLastCalledWith('keeper'));
  await user.click(await within(dialog).findByRole('button', { name: /Second Watch/ }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());

  // The next folder has taken the place of the first, and the focus.
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Match TLK Season 2' })));
  await user.keyboard('{Enter}');
  dialog = await screen.findByRole('dialog', { name: 'Match “TLK”' });
  expect(within(dialog).getByRole<HTMLInputElement>('textbox').value).toBe('keeper');
  expect(await within(dialog).findByRole('button', { name: /Second Watch/ })).toBeTruthy();

  await user.keyboard('{Escape}');
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Match TLK Season 2' })));
});

it('opens the page of a folder without a show', async () => {
  const router = open();
  const user = userEvent.setup();
  await user.click(await screen.findByRole('tab', { name: 'Unmatched (4)' }));
  await user.click(await screen.findByRole('button', { name: 'Unknown Fan Project' }));

  await waitFor(() => expect(router.state.location.pathname).toBe('/show/local/99'));
});

it('can still name another show for a folder that was guessed', async () => {
  open();
  const user = userEvent.setup();
  await user.click(await screen.findByRole('tab', { name: 'Unmatched (4)' }));
  await user.click(await screen.findByRole('button', { name: 'Options for Lantern' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Choose another show' }));

  const dialog = await screen.findByRole('dialog', { name: 'Match “Lantern”' });
  await waitFor(() => expect(dialog.contains(document.activeElement)).toBe(true));
  await user.keyboard('{Escape}');
  // Not on the button that would settle the guess.
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Lantern' })));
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
