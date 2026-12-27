// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../../api/mocks';
import { catalogFixture } from '../../api/mocks/catalog';
import { downloadedFileFixture, downloadsMock } from '../../api/mocks/downloads';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { settingsFixture } from '../../api/mocks/settings';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
});

function open(name?: ScenarioName, more: Answers = {}) {
  const { answers } = scenario(name ? [name] : []);
  installMocks({ ...answers, ...more });
  openApp('/downloads/library');
}

/** A library of the usual files, with a command of it watched. */
function watched<Name extends keyof ReturnType<typeof downloadsMock>>(name: Name, scenarioName?: ScenarioName) {
  const chosen = scenarioName ? scenario([scenarioName]).answers : downloadsMock();
  const spy = vi.fn(chosen[name]!);
  installMocks({ ...chosen, [name]: spy });
  openApp('/downloads/library');
  return spy;
}

/** A show of which these episodes are watched. */
const watchedOf = (episodes: string[]) => () => ({
  ...catalogFixture({ anilist: 1 }),
  episodes: episodes.map((episode) => ({ episode, position: 0, duration: null, watched: true, resume_at: null })),
});

const list = () => screen.findByRole('list', { name: 'Downloaded episodes' });
const items = async () => within(await list()).getAllByRole('listitem');
const press = async (name: string | RegExp) => userEvent.click(await screen.findByRole('button', { name }));
const heading = () => screen.getByRole('heading', { level: 1 });
const SECOND = 'The Lantern Keeper: Second Watch';
const LANTERN = 'The Lantern Keeper';

it('lists the files by show, the newest show first', async () => {
  open();

  const rows = await items();

  expect(rows).toHaveLength(7);
  expect(rows[0]!.textContent).toContain('2 episodes');
  expect(rows[1]!.textContent).toContain('Episode 1');
  expect(rows[1]!.textContent).toContain('No subtitles');
  expect(rows[2]!.textContent).toContain('Possibly incomplete');
  expect(rows[2]!.textContent).toContain('12 min of about 24 min');
  expect(rows[6]!.textContent).toContain('File not found');
  expect(screen.getByText('/home/user/Videos/Moonreel', { exact: false })).toBeDefined();
  await expectAccessible();
});

it('sizes a show by the files that are there, and counts an episode once', async () => {
  const files = [
    downloadedFileFixture(1),
    downloadedFileFixture(2, { episode: '1', mode: 'dub' }),
    downloadedFileFixture(3, { missing: true }),
  ];
  open(undefined, downloadsMock([], { files }));
  await list();

  const header = screen.getByRole('button', { name: /^The Lantern Keeper/ });

  expect(header.textContent).toContain('2 episodes');
  expect(header.textContent).toContain('1.2 GB');
});

it('closes a show by its header', async () => {
  open();
  await list();

  const header = screen.getByRole('button', { name: /^The Lantern Keeper: Second Watch/ });
  expect(header.getAttribute('aria-expanded')).toBe('true');
  await userEvent.click(header);

  await waitFor(async () => expect(await items()).toHaveLength(5));
});

it('leaves the shows after the third closed', async () => {
  const files = [1, 2, 3, 4].map((id) =>
    downloadedFileFixture(id, { anilist_id: id, title: `Show ${id}`, added_at: 100 - id }),
  );
  open(undefined, downloadsMock([], { files }));

  await list();

  expect(screen.getByRole('button', { name: /^Show 4/ }).getAttribute('aria-expanded')).toBe('false');
  expect(screen.getByRole('button', { name: /^Show 3/ }).getAttribute('aria-expanded')).toBe('true');
});

it('puts a file in the trash after asking', async () => {
  const remove = watched('downloads_delete_file');

  await press(`Delete ${LANTERN}, episode 1, Sub`);
  const dialog = await screen.findByRole('dialog', { name: 'Delete this episode?' });
  expect(remove).not.toHaveBeenCalled();
  await userEvent.click(within(dialog).getByRole('button', { name: 'Move to trash' }));

  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(remove).toHaveBeenCalledWith({ id: 1, permanently: false });
  await waitFor(async () => expect(await items()).toHaveLength(6));
  // Its row is gone: the one that took its place has the focus.
  await waitFor(async () => expect(document.activeElement).toBe(within((await items())[4]!).getAllByRole('button')[0]));
});

it('gives the heading the focus when the last file is deleted', async () => {
  open(undefined, downloadsMock([], { files: [downloadedFileFixture(1)] }));

  await press(`Delete ${LANTERN}, episode 1, Sub`);
  await press('Move to trash');

  await screen.findByText('Downloaded episodes appear here.');
  await waitFor(() => expect(document.activeElement).toBe(heading()));
});

it('gives the focus back to what asked when nothing is deleted', async () => {
  open();

  await press(`Delete ${LANTERN}, episode 1, Sub`);
  await press('Cancel');

  const asked = screen.getByRole('button', { name: `Delete ${LANTERN}, episode 1, Sub` });
  await waitFor(() => expect(document.activeElement).toBe(asked));
});

it('asks again before it deletes what the trash cannot take', async () => {
  const remove = watched('downloads_delete_file', 'library-no-trash');

  await press(`Delete ${LANTERN}, episode 1, Sub`);
  await press('Move to trash');
  const dialog = await screen.findByRole('dialog', { name: 'Delete permanently?' });
  expect(remove.mock.calls.map(([args]) => args.permanently)).toEqual([false]);
  expect(dialog.textContent).toContain('episode 1 of The Lantern Keeper, Sub');
  await userEvent.click(within(dialog).getByRole('button', { name: 'Delete permanently' }));

  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(remove).toHaveBeenLastCalledWith({ id: 1, permanently: true });
});

it.each([
  [
    'a second Enter',
    async (trash: HTMLElement) => {
      trash.focus();
      await userEvent.keyboard('{Enter}');
    },
  ],
  ['a double click', async (trash: HTMLElement) => userEvent.dblClick(trash)],
])('never deletes for good by %s', async (_, press_) => {
  // A library of its own: that of the scenario is shared by the tests of this file.
  const host = downloadsMock();
  const unavailable = { code: 'downloads.trash_unavailable', retryable: false };
  const remove = vi.fn((args: Record<string, unknown>) =>
    args.permanently ? host.downloads_delete_file(args) : Promise.reject(unavailable),
  );
  open(undefined, { ...host, downloads_delete_file: remove });
  await press(`Delete ${LANTERN}, episode 1, Sub`);
  const trash = await screen.findByRole('button', { name: 'Move to trash' });

  await press_(trash);
  await screen.findByRole('dialog', { name: 'Delete permanently?' });
  // The button that was pressed is gone, and the one that changes nothing has the focus.
  expect(trash.isConnected).toBe(false);
  const cancel = screen.getByRole('button', { name: 'Cancel' });
  await waitFor(() => expect(document.activeElement).toBe(cancel));
  // A key that is still held does not answer the new question.
  expect(fireEvent.keyDown(cancel, { key: 'Enter', repeat: true })).toBe(false);
  await userEvent.keyboard('{Enter}');

  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(remove.mock.calls.map(([args]) => args.permanently)).toEqual([false]);
});

it('offers no Delete all where no file of the show is there', async () => {
  open(undefined, downloadsMock([], { files: [downloadedFileFixture(1, { missing: true })] }));
  await list();

  await press(`More actions for ${LANTERN}`);

  expect(await screen.findByRole('menuitem', { name: 'Play next unwatched' })).toBeDefined();
  expect(screen.queryByRole('menuitem', { name: 'Delete all' })).toBeNull();
});

it('says once how many files stayed', async () => {
  const denied = { code: 'downloads.permission_denied', params: { path: '/videos' }, retryable: false };
  open(undefined, { ...downloadsMock(), downloads_delete_file: () => Promise.reject(denied) });

  await press(`More actions for ${LANTERN}`);
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Delete all' }));
  await press('Move to trash');

  // The words are drawn once and read out once, in one toast.
  await screen.findAllByText('Moonreel cannot write to this folder. 2 files stayed.');
  expect(document.querySelectorAll('[role="alertdialog"]')).toHaveLength(1);
});

it('deletes all files of a show that are there', async () => {
  const remove = watched('downloads_delete_file');

  await press(`More actions for ${LANTERN}`);
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Delete all' }));
  const dialog = await screen.findByRole('dialog', { name: 'Delete all downloads of this show?' });
  expect(dialog.textContent).toContain('2 files of The Lantern Keeper, 1.2 GB, go to the trash.');
  await userEvent.click(within(dialog).getByRole('button', { name: 'Move to trash' }));

  await waitFor(() => expect(remove).toHaveBeenCalledTimes(2));
});

it.each(['sub', 'dub'] as const)(
  'plays the first episode that is not watched, as %s where it is there twice',
  async (usual) => {
    const files = [
      downloadedFileFixture(1),
      downloadedFileFixture(2),
      downloadedFileFixture(3, { episode: '2', mode: 'dub' }),
      downloadedFileFixture(4, { episode: '3' }),
    ];
    const play = vi.fn(() => 1);
    open(undefined, {
      ...downloadsMock([], { files }),
      catalog_show: watchedOf(['1']),
      settings_get_all: () => ({ ...settingsFixture, 'playback.mode': usual, 'playback.resume': 'never' }),
      player_play: play,
    });
    await list();

    await press(`More actions for ${LANTERN}`);
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Play next unwatched' }));

    await waitFor(() => expect(play).toHaveBeenCalled());
    expect(play.mock.calls).toEqual([
      [{ request: expect.objectContaining({ show: { anilist: 1 }, episode: '2', mode: usual, start: 'beginning' }) }],
    ]);
  },
);

it('says so when every downloaded episode is watched', async () => {
  const play = vi.fn(() => 1);
  open(undefined, { ...downloadsMock(), catalog_show: watchedOf(['1', '2', '3']), player_play: play });
  await list();

  await press(`More actions for ${LANTERN}`);
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Play next unwatched' }));

  await screen.findAllByText('Every downloaded episode is watched.');
  expect(play).not.toHaveBeenCalled();
});

it('forgets a missing file without asking, and without touching any file', async () => {
  const forget = watched('downloads_forget_file');

  await press(`Remove episode 3 of ${LANTERN}, Sub, from the list`);

  await waitFor(() => expect(forget).toHaveBeenCalledWith({ id: 3 }));
  expect(screen.queryByRole('dialog')).toBeNull();
  await waitFor(async () => expect(await items()).toHaveLength(6));
});

it('says when a missing file is there again', async () => {
  open(undefined, { ...downloadsMock(), downloads_forget_file: () => false });

  await press(`Remove episode 3 of ${LANTERN}, Sub, from the list`);

  await screen.findAllByText('The file is there again, so it stays in the list.');
});

it('adds a short file to the queue again', async () => {
  const enqueue = watched('downloads_enqueue');

  await press(`Download episode 2 of ${SECOND}, Sub, again`);

  await screen.findByText('Added to the queue');
  expect(enqueue).toHaveBeenCalledWith({
    items: [{ anilist_id: 2, episode: '2', mode: 'sub', quality: 'best', subtitles: 'embed' }],
  });
});

it('looks for the files again and forgets the missing ones', async () => {
  open();

  await press('Rescan');
  await screen.findByText('5 files checked, 1 missing');
  await press('Clean up missing');

  await screen.findByText('1 file removed from the list');
  // Nothing is left for it to do, and it still holds the focus it was pressed with.
  const clean = screen.getByRole('button', { name: 'Clean up missing' });
  await waitFor(() => expect(clean.getAttribute('aria-disabled')).toBe('true'));
  expect(clean.hasAttribute('disabled')).toBe(false);
});

it('says what went wrong with a delete and keeps the row', async () => {
  open('library-delete-fails');

  await press(`Delete ${LANTERN}, episode 1, Sub`);
  await press('Move to trash');

  await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Delete this episode?' })).toBeNull());
  // The file may have gone before the database failed: nothing is said of where it is.
  await screen.findAllByText("Could not read or write Moonreel's data.");
  expect(screen.queryByText(/stayed/)).toBeNull();
  expect(await items()).toHaveLength(7);
});

it('says that nothing is downloaded', async () => {
  open('empty');

  expect(await screen.findByText('Downloaded episodes appear here.')).toBeDefined();
  await expectAccessible();
});

it('does not call an episode watched whose file is only missing', async () => {
  const files = [downloadedFileFixture(1, { missing: true })];
  const play = vi.fn(() => 1);
  open(undefined, { ...downloadsMock([], { files }), catalog_show: watchedOf([]), player_play: play });
  await list();

  await press(`More actions for ${LANTERN}`);
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Play next unwatched' }));

  await screen.findAllByText('Episode 1 is not watched, but its file was not found.');
  expect(play).not.toHaveBeenCalled();
});

it('says that the file stayed where the database is from a newer version', async () => {
  const newer = { code: 'storage.newer_schema', retryable: false };
  open(undefined, { ...downloadsMock(), downloads_delete_file: () => Promise.reject(newer) });

  await press(`Delete ${LANTERN}, episode 1, Sub`);
  await press('Move to trash');

  await screen.findAllByText('This data was written by a newer Moonreel. 1 file stayed.');
});
