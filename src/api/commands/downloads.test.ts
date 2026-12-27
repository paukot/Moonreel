// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, expect, it } from 'vitest';
import { commands } from '.';
import type { DownloadChanged } from '../bindings/DownloadChanged';
import type { DownloadCommand } from '../bindings/DownloadCommand';
import type { DownloadItem } from '../bindings/DownloadItem';
import type { DownloadJob } from '../bindings/DownloadJob';
import type { QueueSummary } from '../bindings/QueueSummary';
import { onHostEvent } from '../events';
import { installMocks } from '../mocks';
import { downloadFixture, downloadsMock } from '../mocks/downloads';

const item: DownloadItem = { anilist_id: 1, episode: '9', mode: 'sub', quality: 'best', subtitles: 'embed' };

afterEach(clearMocks);

it('sends the arguments under the names the host expects', async () => {
  const sent: unknown[] = [];
  mockIPC((command, args) => {
    sent.push([command, args]);
    return null;
  });

  await commands.downloads_enqueue([item]);
  await commands.downloads_command({ job: 3 }, 'move_to_top');
  await commands.downloads_command('all', 'pause');
  await commands.downloads_reorder([2, 1]);

  expect(sent).toEqual([
    ['downloads_enqueue', { items: [item] }],
    ['downloads_command', { target: { job: 3 }, command: 'move_to_top' }],
    ['downloads_command', { target: 'all', command: 'pause' }],
    ['downloads_reorder', { ids: [2, 1] }],
  ]);
});

it('has a made-up queue that takes commands', async () => {
  installMocks();
  let told: QueueSummary | undefined;
  await onHostEvent('moonreel://downloads/queue', (queue) => {
    told = queue;
  });

  const { added, refused } = await commands.downloads_enqueue([item, { ...item, episode: '1' }]);
  expect(added.map(({ id }) => id)).toEqual([7]);
  expect(refused[0].error.code).toBe('downloads.duplicate');

  await commands.downloads_command({ job: 7 }, 'move_to_top');
  await commands.downloads_command({ job: 5 }, 'cancel');
  const { queue } = await commands.downloads_command('all', 'pause');
  expect(queue).toMatchObject({ paused: true, active: 0, order: [7, 1, 2, 3, 4, 6] });
  expect(told).toEqual(queue);
});

it('tells of the made-up jobs that change, as the host does', async () => {
  installMocks();
  const told: DownloadChanged[] = [];
  await onHostEvent('moonreel://downloads/changed', (changed) => {
    told.push(changed);
  });

  const { jobs } = await commands.downloads_command('all', 'pause');

  const wasActive = [1, 2];
  expect(told.map(({ id }) => id)).toEqual(wasActive);
  for (const { id, patch } of told) {
    expect(patch).toMatchObject({ state: 'queued', speed_bps: null, eta_seconds: null });
    expect(patch).not.toHaveProperty('episode');
    expect(jobs.find((job) => job.id === id)).toMatchObject(patch);
  }
});

it('takes the answers to a failure as the host does', async () => {
  installMocks();
  const failed = (id: number, code: string, change: Partial<DownloadJob> = {}) =>
    downloadFixture(id, { state: 'failed', error: { code, retryable: false }, ...change });
  const short = { code: 'downloads.output_invalid', params: { found_s: 1, expected_s: 2 }, retryable: false };
  const mock = downloadsMock([
    failed(1, 'downloads.file_exists'),
    failed(2, 'downloads.output_invalid', { error: short }),
    failed(3, 'engine.no_sources', { anilist_id: 9, mode: 'dub' }),
    // Its sub is downloaded.
    failed(4, 'engine.no_sources', { episode: '1', mode: 'dub' }),
    failed(5, 'downloads.tool_failed'),
  ]);
  const answer = async (job: number, command: DownloadCommand) => {
    const { jobs } = await mock.downloads_command({ target: { job }, command });
    const { state, mode } = jobs.find(({ id }) => id === job)!;
    return [state, mode];
  };

  for (const command of ['keep', 'replace', 'use_sub', 'add_to_library'] as const) {
    expect(await answer(5, command)).toEqual(['failed', 'sub']);
  }
  await expect(answer(4, 'use_sub')).rejects.toMatchObject({ code: 'downloads.duplicate' });
  expect(await answer(3, 'use_sub')).toEqual(['queued', 'sub']);
  expect(await answer(2, 'keep')).toEqual(['queued', 'sub']);
  expect(await answer(1, 'replace')).toEqual(['queued', 'sub']);
});

it('refuses what is downloaded, and not what is gone or too short', async () => {
  installMocks();
  const items: DownloadItem[] = [
    { ...item, anilist_id: 2, episode: '1', mode: 'dub' },
    { ...item, anilist_id: 2, episode: '2' },
    // Completed, and its file is not there any more.
    { ...item, episode: '6' },
  ];
  const { added, refused } = await commands.downloads_enqueue(items);
  expect(refused.map(({ episode }) => episode)).toEqual(['1']);
  expect(added.map(({ episode }) => episode)).toEqual(['2', '6']);
});

it('shows what a template makes of a name, or refuses it', async () => {
  installMocks();
  const example = commands.downloads_template_example;
  expect(await example('{title_romaji} ({year})/{episode:02} {mode} [{quality}].mp4')).toBe(
    'Sousou no Frieren (2023)/07 sub [1080p].mp4',
  );
  for (const template of [
    '{title}.mp4',
    '{episode}',
    '{episode} {nothing}.mp4',
    '/{episode}.mp4',
    '{episode:09}.mp4',
  ]) {
    await expect(example(template)).rejects.toMatchObject({ code: 'app.setting_invalid' });
  }
});
