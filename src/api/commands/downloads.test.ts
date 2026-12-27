// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, expect, it } from 'vitest';
import { commands } from '.';
import type { DownloadChanged } from '../bindings/DownloadChanged';
import type { DownloadItem } from '../bindings/DownloadItem';
import type { QueueSummary } from '../bindings/QueueSummary';
import { onHostEvent } from '../events';
import { installMocks } from '../mocks';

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
