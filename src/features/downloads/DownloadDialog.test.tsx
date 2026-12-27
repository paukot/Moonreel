// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import type { WantedShow } from '../../api/bindings/WantedShow';
import { installMocks, type Answers } from '../../api/mocks';
import { downloadedFileFixture, downloadFixture, downloadsMock } from '../../api/mocks/downloads';
import { scenario } from '../../api/mocks/scenarios';
import { settingsFixture } from '../../api/mocks/settings';
import type { SetupScene } from '../../api/mocks/setup';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { useDownloadDialog } from './dialogStore';

afterEach(() => {
  clearMocks();
  useDownloadDialog.setState({ asked: undefined, open: false });
});

const NAME = 'Download The Lantern Keeper';

/** The show page's own button, with what the mocks are to answer. */
async function openDialog(answers: Answers, setup?: SetupScene) {
  installMocks(answers, {}, true, {}, setup);
  const user = userEvent.setup();
  openApp('/show/1');
  const button = await screen.findByRole('button', { name: 'Download' });
  await waitFor(() => expect(button).toHaveProperty('disabled', false));
  await user.click(button);
  const dialog = await screen.findByRole('dialog', { name: NAME });
  return { user, button, dialog, within: within(dialog) };
}

const confirm = (dialog: HTMLElement, name: string | RegExp) => within(dialog).findByRole('button', { name });
const enabled = (button: HTMLElement) => waitFor(() => expect(button).toHaveProperty('disabled', false));
const enqueued = (enqueue: ReturnType<typeof vi.fn>) =>
  (enqueue.mock.calls[0][0] as { items: { episode: string }[] }).items;
const enqueue = () => vi.fn(() => ({ added: [], refused: [] }));

it('adds the unwatched episodes and leaves out what is here already', async () => {
  const add = enqueue();
  // Episode 2 is here; the file of episode 3 is gone, so it is looked for again and asked for.
  const answers = { ...downloadsMock([]), downloads_enqueue: add };
  const rescan = vi.fn(() => ({ checked: 5, missing: 1 }));
  const open = await openDialog({ ...answers, downloads_rescan: rescan });

  expect(open.within.getByRole('radio', { name: 'All unwatched (3)' })).toHaveProperty('ariaChecked', 'true');
  const download = await confirm(open.dialog, 'Download 2');
  await enabled(download);
  expect(open.within.getByRole('status').textContent).toContain('2 episodes');
  expect(open.within.getByRole('status').textContent).toContain('about 1.2 GB');
  expect(open.within.getByRole('status').textContent).toContain('1 already downloaded');
  expect(rescan).toHaveBeenCalledTimes(1);
  await expectAccessible(open.dialog);

  await open.user.click(download);

  await waitFor(() => expect(add).toHaveBeenCalledTimes(1));
  expect(enqueued(add)).toEqual([
    { anilist_id: 1, episode: '2.5', mode: 'sub', quality: 'best', subtitles: 'embed' },
    { anilist_id: 1, episode: '3', mode: 'sub', quality: 'best', subtitles: 'embed' },
  ]);
  await waitFor(() => expect(screen.queryByRole('dialog', { name: NAME })).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(open.button));
});

it('takes a range as it is typed, and says which end is not an episode', async () => {
  const add = enqueue();
  const open = await openDialog({ ...downloadsMock([], { files: [] }), downloads_enqueue: add });
  await enabled(await confirm(open.dialog, 'Download 3'));

  await open.user.click(open.within.getByRole('radio', { name: 'Range' }));
  const to = open.within.getByRole('textbox', { name: 'Last episode' });
  await open.user.clear(to);
  await open.user.type(to, '9');
  expect(open.within.getByText('There is no episode 9 in this list.')).toBeTruthy();

  await open.user.clear(to);
  await open.user.type(to, '3');
  await enabled(await confirm(open.dialog, 'Download 3'));
  await open.user.click(open.within.getByRole('button', { name: 'Download 3' }));

  await waitFor(() => expect(add).toHaveBeenCalledTimes(1));
  expect(enqueued(add).map((item) => item.episode)).toEqual(['2', '2.5', '3']);
});

it('asks once more before adding many', async () => {
  const add = enqueue();
  const long = Array.from({ length: 80 }, (_, at) => String(at + 1));
  const open = await openDialog({
    ...downloadsMock([], { files: [] }),
    downloads_enqueue: add,
    engine_episodes: () => long,
  });

  await open.user.click(await confirm(open.dialog, 'Download 79…'));

  expect(open.within.getByText(/Download 79 episodes\?/)).toBeTruthy();
  expect(document.activeElement).toBe(open.within.getByRole('button', { name: 'Back' }));
  expect(add).not.toHaveBeenCalled();
  await open.user.click(open.within.getByRole('button', { name: 'Download 79' }));
  await waitFor(() => expect(add).toHaveBeenCalledTimes(1));
});

it('does not add what there is no room for', async () => {
  const open = await openDialog(scenario(['download-space']).answers);

  expect(await open.within.findByText(/^Not enough space: about 1.8 GB needed, 400 MB free/)).toBeTruthy();
  expect(await confirm(open.dialog, 'Download 3')).toHaveProperty('disabled', true);
  expect(open.within.getByRole('link', { name: 'Download settings' })).toBeTruthy();
});

it('names an episode that is possibly incomplete and leaves it alone', async () => {
  const add = enqueue();
  const files = [downloadedFileFixture(2, { incomplete: { found_s: 600, expected_s: 1400 } })];
  const open = await openDialog({ ...downloadsMock([], { files }), downloads_enqueue: add });

  const download = await confirm(open.dialog, 'Download 2');
  expect(open.within.getByRole('status').textContent).toContain('Episode 2 is possibly incomplete.');
  await enabled(download);
  await open.user.click(download);
  await waitFor(() => expect(add).toHaveBeenCalledTimes(1));
  expect(enqueued(add).map((item) => item.episode)).toEqual(['2.5', '3']);
});

it('names a possibly incomplete episode that is in the queue again, and counts it there', async () => {
  const files = [downloadedFileFixture(2, { incomplete: { found_s: 600, expected_s: 1400 } })];
  const open = await openDialog(downloadsMock([downloadFixture(2, { episode: '2' })], { files }));
  await enabled(await confirm(open.dialog, 'Download 2'));

  const said = open.within.getByRole('status').textContent;
  expect(said).toContain('1 already in the queue');
  expect(said).toContain('Episode 2 is possibly incomplete.');
  // A second job would be refused.
  expect(said).not.toContain('Download it again');
});

it('shows what a missing download tool needs', async () => {
  const open = await openDialog(scenario(['no-tools']).answers);

  expect((await open.within.findAllByText(/ffmpeg/)).length).toBeGreaterThan(0);
  expect(await open.within.findByRole('button', { name: /^Download( \d+)?$/ })).toHaveProperty('disabled', true);
});

it('stays open and says why when adding fails', async () => {
  const open = await openDialog(scenario(['download-fails']).answers);
  const download = await confirm(open.dialog, 'Download 3');
  await enabled(download);

  await open.user.click(download);

  expect(await open.within.findByRole('alert')).toBeTruthy();
  expect(screen.getByRole('dialog', { name: NAME })).toBeTruthy();
});

it('counts without a size when the size cannot be told', async () => {
  const open = await openDialog(scenario(['download-estimate-fails']).answers);

  await enabled(await confirm(open.dialog, 'Download 3'));
  expect(open.within.getByRole('status').textContent).toBe('3 episodes');
});

it('opens on one episode from its row and on the ticked ones from the select mode', async () => {
  installMocks(scenario(['download-fresh']).answers);
  const user = userEvent.setup();
  openApp('/show/1');
  const list = await screen.findByRole('list', { name: 'Episodes' });

  await user.click(within(list).getByRole('button', { name: 'Options for episode 3' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Download…' }));
  let dialog = await screen.findByRole('dialog', { name: NAME });
  expect(await within(dialog).findByRole('radio', { name: 'Episode 3' })).toHaveProperty('ariaChecked', 'true');
  await user.click(within(dialog).getByRole('button', { name: 'Cancel' }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());

  await user.click(screen.getByRole('button', { name: 'Select' }));
  const row = within(list).getAllByRole('listitem')[3];
  await user.click(within(row).getByRole('checkbox'));
  await user.click(screen.getByRole('button', { name: 'Download…' }));
  dialog = await screen.findByRole('dialog', { name: NAME });
  expect(await within(dialog).findByRole('radio', { name: 'Selected (1)' })).toHaveProperty('ariaChecked', 'true');
  await within(dialog).findByRole('button', { name: 'Download 1' });
});

it('gives no verdict on an earlier choice while the next one is counted', async () => {
  const full = { needed_bytes: 1_800_000_000, free_bytes: 400_000_000, fits: false, tools_missing: null };
  const estimate = vi
    .fn()
    .mockReturnValueOnce(full)
    .mockReturnValue(new Promise(() => {}));
  const open = await openDialog({ ...downloadsMock([], { files: [] }), downloads_estimate: estimate });
  await open.within.findByText(/^Not enough space/);

  await open.user.click(open.within.getByRole('radio', { name: /^Episode / }));
  await waitFor(() => expect(estimate).toHaveBeenCalledTimes(2));

  expect(open.within.queryByText(/^Not enough space/)).toBeNull();
  expect(open.within.getByRole('button', { name: 'Download 1' })).toHaveProperty('disabled', true);
});

it('names the space that is kept free where that is what leaves no room', async () => {
  const estimate = () => ({ needed_bytes: 1_200_000_000, free_bytes: 2_000_000_000, fits: false, tools_missing: null });
  const open = await openDialog({ ...downloadsMock([], { files: [] }), downloads_estimate: estimate });

  expect(await open.within.findByText(/^Not enough space: about 1.2 GB needed, 2 GB free/)).toBeTruthy();
  expect(open.within.getByRole('status').textContent).toContain('Moonreel always keeps 2 GB free.');
});

it('sums up the choice in one line', async () => {
  const open = await openDialog(downloadsMock([], { files: [] }));

  expect(
    await open.within.findByText('3 episodes, about 1.8 GB. 148 GB free in /home/user/Videos/Moonreel.'),
  ).toBeTruthy();
});

it('names no folder for the free space where part files have one of their own', async () => {
  const settings_get_all = () => ({ ...settingsFixture, 'downloads.temp_dir': '/mnt/small' });
  const open = await openDialog({ ...downloadsMock([], { files: [] }), settings_get_all });

  expect(await open.within.findByText('3 episodes, about 1.8 GB. 148 GB free.')).toBeTruthy();
});

it.each(['downloads_files', 'downloads_list'] as const)('says that %s failed, and asks again', async (command) => {
  const host = downloadsMock([], { files: [] });
  let broken = true;
  const answer = (args: Record<string, unknown>) =>
    broken
      ? Promise.reject({ code: 'storage.io', retryable: false })
      : (host[command] as (given: unknown) => unknown)(args);
  const open = await openDialog({ ...host, [command]: answer });

  const retry = await open.within.findByRole('button', { name: 'Retry' });
  expect(open.dialog.textContent).toContain("Could not read or write Moonreel's data.");
  broken = false;
  await open.user.click(retry);

  await enabled(await confirm(open.dialog, 'Download 3'));
});

const show = (title: string, id: WantedShow) =>
  act(() => useDownloadDialog.getState().ask({ show: id, title, choice: 'unwatched' }));

it.each([
  ['catalog_identify', { local: 1 }],
  ['engine_episodes', { anilist: 1 }],
  ['downloads_files', { anilist: 1 }],
] as const)('keeps Retry and the focus while %s is asked again', async (command, id) => {
  const host = downloadsMock([], { files: [] });
  let asks = 0;
  let fail = () => {};
  // Fails at once the first time, and the second time when told to.
  const answer = () =>
    new Promise((_, reject) => {
      fail = () => reject({ code: 'storage.io', retryable: false });
      if (++asks === 1) fail();
    });
  installMocks({ ...host, [command]: answer });
  const user = userEvent.setup();
  openApp('/history');
  await screen.findByRole('heading', { name: 'History' });
  show('The Lantern Keeper', id);
  const dialog = within(await screen.findByRole('dialog', { name: NAME }));

  const retry = await dialog.findByRole('button', { name: 'Retry' });
  await user.click(retry);
  await waitFor(() => expect(asks).toBe(2));

  expect(dialog.getByRole('button', { name: /Retry/ })).toBe(retry);
  expect(document.activeElement).toBe(retry);
  await act(async () => fail());
  expect(document.activeElement).toBe(retry);
});

it('keeps Retry when the other version is chosen while one list, for both, is asked again', async () => {
  let asks = 0;
  const episodes = () =>
    ++asks === 1 ? Promise.reject({ code: 'storage.io', retryable: false }) : new Promise(() => {});
  // The mocks' engine lists the same episodes for both versions.
  installMocks({ ...downloadsMock([], { files: [] }), engine_episodes: episodes });
  const user = userEvent.setup();
  openApp('/history');
  await screen.findByRole('heading', { name: 'History' });
  show('The Lantern Keeper', { anilist: 1 });
  const dialog = within(await screen.findByRole('dialog', { name: NAME }));
  const retry = await dialog.findByRole('button', { name: 'Retry' });
  await user.click(retry);
  await waitFor(() => expect(asks).toBe(2));

  const dub = dialog.getByRole('radio', { name: 'Dub' });
  await user.click(dub);

  expect(dialog.getByRole('button', { name: /Retry/ })).toBe(retry);
  expect(dialog.getByRole('radio', { name: 'Dub' })).toBe(dub);
  expect(document.activeElement).toBe(dub);
  expect(asks).toBe(2);
});

it('gives the focus to the form when a Retry works', async () => {
  const host = downloadsMock([], { files: [] });
  let broken = true;
  const open = await openDialog({
    ...host,
    downloads_files: (args: Record<string, unknown>) =>
      broken
        ? Promise.reject({ code: 'storage.io', retryable: false })
        : (host.downloads_files as (given: unknown) => unknown)(args),
  });
  const retry = await open.within.findByRole('button', { name: 'Retry' });
  broken = false;
  await open.user.click(retry);

  await enabled(await confirm(open.dialog, 'Download 3'));
  expect(document.activeElement).toBe(open.within.getByRole('radio', { name: 'All unwatched (3)' }));
});

it('says that the ffmpeg there is too old, and gives no command for it', async () => {
  const { answers, setup } = scenario(['tools-old']);
  const open = await openDialog(answers, setup);

  expect(await open.within.findByText('ffmpeg is too old for downloads; 5.0.0 or newer is needed.')).toBeTruthy();
  expect(open.within.queryByText(/pacman/)).toBeNull();
  expect(open.within.getByRole('button', { name: 'Install download tools' })).toBeTruthy();
});

it('gives the command where there is no ffmpeg at all', async () => {
  const { answers, setup } = scenario(['tools-missing']);
  const open = await openDialog(answers, setup);

  expect(await open.within.findByText('ffmpeg is needed for downloads.')).toBeTruthy();
  expect(open.within.getByText('sudo pacman -S --needed mpv yt-dlp ffmpeg')).toBeTruthy();
});
