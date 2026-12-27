// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { DownloadJob } from '../../api/bindings/DownloadJob';
import type { DownloadList } from '../../api/bindings/DownloadList';
import { installMocks, type Answers } from '../../api/mocks';
import { downloadFixture, downloadsMock } from '../../api/mocks/downloads';
import { openApp } from '../../test/app';
import { useDownloadsStore } from './store';

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
  useDownloadsStore.setState({ polite: undefined, assertive: undefined });
});

function open(jobs?: DownloadJob[], more: Answers = {}) {
  const host = downloadsMock(jobs);
  const list = vi.fn(host.downloads_list);
  installMocks({ ...host, downloads_list: list, ...more });
  openApp('/history');
  return { host, list };
}

const indicator = (name: string) => screen.findByRole('link', { name });
const changed = (job: DownloadJob) => {
  const { id, episode: _1, quality: _2, subtitles: _3, ...patch } = job;
  return act(() => emit('moonreel://downloads/changed', { id, patch }));
};

it('counts the work that is to do, and opens the queue', async () => {
  open();

  const link = await indicator('Downloads, 3 in progress');

  expect(link.getAttribute('href')).toBe('/downloads/queue');
  expect(link.textContent).toBe('3');
});

it('is not there without unfinished work', async () => {
  const { list } = open([downloadFixture(1, { state: 'completed' })]);
  await waitFor(() => expect(list).toHaveBeenCalled());

  await screen.findByRole('heading', { level: 1, name: 'History' });
  expect(screen.queryByRole('link', { name: /^Downloads,/ })).toBeNull();
});

it.each([
  [[downloadFixture(1, { state: 'paused' })], 'Downloads, 1 paused'],
  [[downloadFixture(1, { state: 'failed' }), downloadFixture(2, { state: 'paused' })], 'Downloads, 1 needs attention'],
  [[downloadFixture(1, { state: 'paused' }), downloadFixture(2, { state: 'paused' })], 'Downloads, 2 paused'],
])('says how the queue stands', async (jobs, name) => {
  open(jobs);

  expect(await indicator(name)).toBeDefined();
});

it('patches a job from an event without asking for the list again', async () => {
  const jobs = [downloadFixture(1, { state: 'downloading' }), downloadFixture(2)];
  const { list } = open(jobs);
  await indicator('Downloads, 2 in progress');
  const asked = list.mock.calls.length;

  await changed({ ...jobs[0], progress: 0.5 });

  expect(list.mock.calls.length).toBe(asked);
});

it('announces a finished and a failed download, each once', async () => {
  const jobs = [downloadFixture(1, { state: 'finishing' }), downloadFixture(2, { state: 'downloading' })];
  open(jobs);
  await indicator('Downloads, 2 in progress');

  await changed({ ...jobs[0], state: 'completed' });
  expect(screen.getByText('The Lantern Keeper, episode 1 downloaded')).toBeDefined();

  await changed({
    ...jobs[1],
    state: 'failed',
    error: { code: 'downloads.stalled', retryable: true },
  });
  expect(
    screen.getByText('The Lantern Keeper, episode 2 could not be downloaded. The download stopped making progress.'),
  ).toBeDefined();
});

it('names a show without a title when it is announced', async () => {
  const jobs = [downloadFixture(1, { state: 'finishing', title: '' })];
  open(jobs);
  await indicator('Downloads, 1 in progress');

  await changed({ ...jobs[0]!, state: 'completed' });

  expect(screen.getByText('Untitled show, episode 1 downloaded')).toBeDefined();
});

it('asks for the list again when a job is new to it', async () => {
  const { host } = open([downloadFixture(1)]);
  await indicator('Downloads, 1 in progress');

  await act(async () => {
    host.downloads_enqueue({
      items: [{ anilist_id: 1, episode: '9', mode: 'sub', quality: 'best', subtitles: 'embed' }],
    });
  });

  expect(await indicator('Downloads, 2 in progress')).toBeDefined();
});

it('says why the queue stopped by itself', async () => {
  const { host } = open([downloadFixture(1)]);
  await indicator('Downloads, 1 in progress');
  const { queue }: DownloadList = host.downloads_list();

  await act(() =>
    emit('moonreel://downloads/queue', {
      ...queue,
      paused: true,
      paused_by: { code: 'downloads.disk_full', retryable: false },
    }),
  );

  expect(screen.getByText('There is not enough free space. Downloads are paused.')).toBeDefined();
});

it('says that downloads are paused when the reason does not say so', async () => {
  const { host } = open([downloadFixture(1)]);
  await indicator('Downloads, 1 in progress');
  const { queue }: DownloadList = host.downloads_list();

  await act(() =>
    emit('moonreel://downloads/queue', {
      ...queue,
      paused: true,
      paused_by: { code: 'storage.io', retryable: false },
    }),
  );

  expect(screen.getByText("Downloads are paused. Could not read or write Moonreel's data.")).toBeDefined();
});

it('says that the queue stopped, with the number that it shows', async () => {
  const { host } = open([downloadFixture(1)]);
  await indicator('Downloads, 1 in progress');
  const { queue }: DownloadList = host.downloads_list();

  await act(() =>
    emit('moonreel://downloads/queue', { ...queue, paused_by: { code: 'engine.parse', retryable: true } }),
  );

  expect(await indicator('Downloads, 1 stopped')).toBeDefined();
});

it('says a place in a long queue as numbers are written', async () => {
  open([downloadFixture(1)]);
  await indicator('Downloads, 1 in progress');

  act(() => useDownloadsStore.getState().say({ kind: 'moved', position: 1000, total: 1200 }));

  expect(screen.getByText('Moved to position 1,000 of 1,200')).toBeDefined();
});
