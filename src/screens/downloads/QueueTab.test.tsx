// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import type { DownloadJob } from '../../api/bindings/DownloadJob';
import { installMocks, type Answers } from '../../api/mocks';
import { downloadFixture, downloadsMock } from '../../api/mocks/downloads';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { titleLang } from '../../features/show/facts';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

// Once for each time a row is drawn.
vi.mock(import('../../features/show/facts'), async (load) => {
  const real = await load();
  return { ...real, titleLang: vi.fn(real.titleLang) };
});

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
});

function open(name?: ScenarioName, more: Answers = {}) {
  const { answers } = scenario(name ? [name] : []);
  installMocks({ ...answers, ...more });
  openApp('/downloads/queue');
}

/** A queue of these jobs, with its commands watched. */
function queueOf(jobs: DownloadJob[]) {
  const host = downloadsMock(jobs);
  const command = vi.fn(host.downloads_command);
  open(undefined, { ...host, downloads_command: command });
  const sent = () => command.mock.calls.map(([args]) => [args.target, args.command]);
  return { host, sent };
}

const list = () => screen.findByRole('list', { name: 'Download queue' });
const rows = async () => within(await list()).getAllByRole('listitem');
const press = async (name: string) => userEvent.click(await screen.findByRole('button', { name }));

it('shows where every job stands', async () => {
  open();

  const [downloading, resolving, waiting, paused, failed, done] = await rows();

  expect(downloading!.textContent).toContain('40%');
  expect(downloading!.textContent).toContain('6.3 MB/s');
  expect(downloading!.textContent).toContain('35 sec left');
  expect(within(downloading!).getByRole('progressbar').getAttribute('aria-valuenow')).toBe('40');
  expect(resolving!.textContent).toContain('Finding the episode…');
  expect(waiting!.textContent).toContain('Waiting');
  expect(paused!.textContent).toContain('Paused');
  expect(failed!.textContent).toContain('The download stopped unexpectedly.');
  expect(done!.textContent).toContain('Done');
  await expectAccessible();
});

it('pauses and resumes a job', async () => {
  const { sent } = queueOf([downloadFixture(1)]);

  await press('Pause The Lantern Keeper, episode 1');
  await press('Resume The Lantern Keeper, episode 1');

  expect(sent()).toEqual([
    [{ job: 1 }, 'pause'],
    [{ job: 1 }, 'resume'],
  ]);
});

const button = (name: string) => screen.findByRole('button', { name });
const focusOn = async (name: string) => waitFor(async () => expect(document.activeElement).toBe(await button(name)));

/** Presses a button with the keyboard. */
async function enter(name: string) {
  (await button(name)).focus();
  await userEvent.keyboard('{Enter}');
}

it('keeps the focus on the button that pauses and resumes', async () => {
  queueOf([downloadFixture(1)]);
  const pause = await button('Pause The Lantern Keeper, episode 1');

  await enter('Pause The Lantern Keeper, episode 1');
  await focusOn('Resume The Lantern Keeper, episode 1');
  expect(document.activeElement).toBe(pause);
  await userEvent.keyboard('{Enter}');

  await focusOn('Pause The Lantern Keeper, episode 1');
});

it.each([
  ['Retry', { state: 'failed', error: { code: 'downloads.stalled', retryable: true } }],
  ['Retry now', { state: 'queued', retry_at: 4_000_000_000 }],
] as const)("gives the row's menu the focus once %s has gone", async (name, job) => {
  queueOf([downloadFixture(1, job)]);

  await enter(name);

  await focusOn('More actions for The Lantern Keeper, episode 1');
});

it('gives the focus to what is under the banner once it has gone', async () => {
  // A queue of its own: that of the scenario is shared by the tests of this file.
  const full = { code: 'downloads.disk_full', params: { free: 1, needed: 2 }, retryable: false };
  open(undefined, downloadsMock([downloadFixture(1)], { paused_by: full }));

  await enter('Resume');

  await focusOn('Pause all');
});

it('counts down to the next try, and then says that the job waits', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const retry_at = Math.floor(Date.now() / 1000) + 170;
  queueOf([downloadFixture(1, { state: 'queued', retry_at })]);
  const row = async () => (await rows())[0]!.textContent;

  await waitFor(async () => expect(await row()).toContain('Trying again in 3 minutes'));
  await act(() => vi.advanceTimersByTimeAsync(80_000));
  expect(await row()).toContain('Trying again in 1 minute');
  await act(() => vi.advanceTimersByTimeAsync(100_000));
  expect(await row()).toContain('Waiting');
  expect(await row()).not.toContain('Trying again');
  vi.useRealTimers();
});

it('promises no next try while the queue is paused', async () => {
  const retry_at = Math.floor(Date.now() / 1000) + 150;
  open(undefined, downloadsMock([downloadFixture(1, { state: 'queued', retry_at })], { paused: true }));

  await waitFor(async () => expect((await rows())[0]!.textContent).toContain('Waiting'));
  expect((await rows())[0]!.textContent).not.toContain('Trying again');
});

it('says of an ffmpeg job that pausing it starts over', async () => {
  queueOf([downloadFixture(1, { state: 'downloading', tool: 'ffmpeg' })]);

  expect(
    await screen.findByRole('button', { name: 'Pause The Lantern Keeper, episode 1. It starts over when resumed.' }),
  ).toBeDefined();
});

it('asks before a cancel that loses what was downloaded, and not otherwise', async () => {
  const { sent } = queueOf([downloadFixture(1, { state: 'paused', received_bytes: 5 }), downloadFixture(2)]);

  await press('Cancel The Lantern Keeper, episode 2');
  expect(sent()).toEqual([[{ job: 2 }, 'cancel']]);

  await press('Cancel The Lantern Keeper, episode 1');
  const dialog = await screen.findByRole('dialog', { name: 'Cancel this download?' });
  expect(sent()).toHaveLength(1);
  await userEvent.click(within(dialog).getByRole('button', { name: 'Cancel download' }));

  expect(sent()).toEqual([
    [{ job: 2 }, 'cancel'],
    [{ job: 1 }, 'cancel'],
  ]);
  // Nothing is left: the heading has the focus.
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1 })));
});

it('names a show without a title in the question before a cancel', async () => {
  queueOf([downloadFixture(1, { state: 'paused', received_bytes: 5, title: '' })]);

  await press('Cancel Untitled show, episode 1');

  const dialog = await screen.findByRole('dialog', { name: 'Cancel this download?' });
  expect(dialog.textContent).toContain('Untitled show, episode 1');
});

it('offers what answers each failure', async () => {
  open('queue-errors');

  const items = await rows();
  const buttons = (at: number) =>
    within(items[at]!)
      .getAllByRole('button')
      .map((button) => button.textContent)
      .filter(Boolean);

  expect(buttons(0)).toEqual(['Retry', 'Use sub']);
  expect(items[0]!.textContent).toContain('There is no dub version from the current source.');
  expect(buttons(1)).toEqual(['Retry']);
  expect(buttons(2)).toEqual(['Retry', 'Keep anyway']);
  expect(items[2]!.textContent).toContain(
    'This episode was not downloaded properly. The file is 12 min long; about 24 min was expected.',
  );
  expect(buttons(3)).toEqual(['Add to library', 'Replace']);
  expect(buttons(4)).toEqual(['Choose another folder', 'Retry']);
  await waitFor(() => expect(buttons(5)).toEqual(['Install download tools', 'Retry']));
  expect(items[7]!.textContent).toContain('engine.something_new');
  expect(items[8]!.textContent).toContain('Subtitles could not be fetched');
  expect(buttons(9)).toEqual(['Retry now']);
  expect(items[9]!.textContent).toContain('Trying again in 2 minutes');
  await expectAccessible();
});

it('leads from a proxy that a download cannot use to the page with that setting', async () => {
  queueOf([downloadFixture(1, { state: 'failed', error: { code: 'downloads.proxy_unsupported', retryable: false } })]);

  await userEvent.click(await screen.findByRole('link', { name: 'Open settings' }));

  expect(await screen.findByRole('textbox', { name: 'Proxy' })).toBeDefined();
});

it('keeps a short file only when asked to', async () => {
  const short = { code: 'downloads.output_invalid', params: { found_s: 60, expected_s: 1440 }, retryable: false };
  const { sent } = queueOf([downloadFixture(1, { state: 'failed', error: short })]);

  await press('Keep anyway');

  expect(sent()).toEqual([[{ job: 1 }, 'keep']]);
});

it('gives the focus back to what asked, or to the row that took its place', async () => {
  const paused = (id: number) => downloadFixture(id, { state: 'paused', received_bytes: 5 });
  queueOf([paused(1), paused(2)]);
  const cancel = 'Cancel The Lantern Keeper, episode 1';

  await press(cancel);
  await press('Keep it');
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: cancel })));

  await press(cancel);
  await press('Cancel download');
  await waitFor(async () => expect(await rows()).toHaveLength(1));
  await waitFor(async () => expect((await rows())[0]!.contains(document.activeElement)).toBe(true));
});

it('says before a replacement that the old file may be gone for good', async () => {
  const taken = { code: 'downloads.file_exists', retryable: false };
  const { sent } = queueOf([downloadFixture(1, { state: 'failed', error: taken })]);

  await press('Replace');
  const dialog = await screen.findByRole('dialog', { name: 'Replace the file?' });
  expect(dialog.textContent).toContain('Where there is no trash, it is overwritten for good.');
  expect(sent()).toEqual([]);
  await userEvent.click(within(dialog).getByRole('button', { name: 'Replace' }));

  expect(sent()).toEqual([[{ job: 1 }, 'replace']]);
});

it('tries again in the folder that is chosen', async () => {
  const denied = { code: 'downloads.permission_denied', retryable: false };
  const host = downloadsMock([downloadFixture(1, { state: 'failed', error: denied })]);
  const command = vi.fn(host.downloads_command);
  const choose = vi.fn(() => '/mnt/videos');
  open(undefined, { ...host, downloads_command: command, settings_choose_path: choose });

  await press('Choose another folder');

  await waitFor(() => expect(command).toHaveBeenCalled());
  expect(choose).toHaveBeenCalledWith({ key: 'downloads.folder' });
  expect(command.mock.calls[0]![0].command).toBe('retry');
});

it('marks a finished file that was kept although it is too short', async () => {
  queueOf([downloadFixture(5, { anilist_id: 2, episode: '2', state: 'completed' })]);

  await waitFor(async () => expect((await rows())[0]!.textContent).toContain('Possibly incomplete'));
});

it('pauses all and resumes all', async () => {
  const { sent } = queueOf([downloadFixture(1, { state: 'downloading' })]);

  await press('Pause all');
  await press('Resume all');

  expect(sent()).toEqual([
    ['all', 'pause'],
    ['all', 'resume'],
  ]);
});

it('clears the finished jobs, where there are any', async () => {
  const { sent } = queueOf([downloadFixture(1, { state: 'completed' }), downloadFixture(2)]);

  await press('Clear finished');

  await waitFor(async () => expect(await rows()).toHaveLength(1));
  expect(sent()).toEqual([['all', 'clear_finished']]);
  // Nothing is left for it to do: it goes, and the switch beside it has the focus.
  await waitFor(() => expect(screen.queryByRole('button', { name: 'Clear finished' })).toBeNull());
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Pause all' }));
});

it('says how much room is missing, and offers to go on', async () => {
  open('queue-disk-full');

  const banner = await screen.findByText(
    'There is not enough free space: 1.4 GB free, 3.2 GB needed. Downloads are paused.',
  );
  expect(within(banner.parentElement!).getByRole('link', { name: 'Open settings' })).toBeDefined();
  await userEvent.click(within(banner.parentElement!).getByRole('button', { name: 'Resume' }));

  await waitFor(() => expect(banner.isConnected).toBe(false));
});

it('says why the queue stopped after several failures', async () => {
  open('queue-failures');

  expect(await screen.findByText(/^Downloads are paused after several failures\. /)).toBeDefined();
});

it('says that downloads are paused, then what the storage could not do', async () => {
  const broken = { code: 'storage.io', retryable: false };
  open(undefined, downloadsMock([downloadFixture(1)], { paused_by: broken }));

  expect(await screen.findByText("Downloads are paused. Could not read or write Moonreel's data.")).toBeDefined();
});

it('leads from a missing tool to the download tools of the Tools page', async () => {
  open('no-tools');

  const [explanation] = await screen.findAllByRole('button', { name: 'Install download tools' });
  await userEvent.click(explanation!);

  const row = await screen.findByRole('heading', { level: 3, name: 'Download tools' });
  await waitFor(() => expect(document.activeElement).toBe(row));
});

it('says that there are no downloads', async () => {
  open('empty');

  expect(await screen.findByText('No downloads. Use the Download button on a show page.')).toBeDefined();
  await expectAccessible();
});

it('offers to read the queue again when it could not be read', async () => {
  open('lists-fail');

  expect(await screen.findByRole('button', { name: 'Retry' })).toBeDefined();
});

it('draws only the row of the job that moved on', async () => {
  const jobs = [
    downloadFixture(1, { state: 'downloading', title: 'One', progress: 0.1 }),
    downloadFixture(2, { state: 'downloading', title: 'Two', progress: 0.1 }),
  ];
  queueOf(jobs);
  await rows();
  await waitFor(() => expect(screen.getAllByText('10%')).toHaveLength(2));
  const drawn = (title: string) => vi.mocked(titleLang).mock.calls.filter(([one]) => one === title).length;
  const before = [drawn('One'), drawn('Two')];

  const { id, episode: _1, quality: _2, subtitles: _3, ...patch } = jobs[0]!;
  await act(() => emit('moonreel://downloads/changed', { id, patch: { ...patch, progress: 0.2 } }));
  await screen.findByText('20%');

  expect(drawn('One')).toBeGreaterThan(before[0]!);
  expect(drawn('Two')).toBe(before[1]);
});

it('goes to the library by its tab, and keeps the focus there', async () => {
  open();
  await rows();

  await userEvent.click(screen.getByRole('tab', { name: 'Library' }));

  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('tab', { name: 'Library' })));
});

it.each([
  ['Clear finished', () => downloadsMock([downloadFixture(1, { state: 'completed' })])],
  ['Resume', () => downloadsMock([], { paused_by: { code: 'downloads.disk_full', params: {}, retryable: false } })],
])('gives the heading the focus when [%s] leaves an empty queue', async (name, host) => {
  open(undefined, host());

  await enter(name);

  await waitFor(() => expect(screen.queryByRole('button', { name })).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1 })));
});
