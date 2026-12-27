// SPDX-License-Identifier: GPL-3.0-or-later
// The queue for `npm run dev:mock`: one job in each state, which the commands change until the
// page is reloaded. Nothing downloads.
import { emit } from '@tauri-apps/api/event';
import type { DownloadCommand } from '../bindings/DownloadCommand';
import type { DownloadedFile } from '../bindings/DownloadedFile';
import type { DownloadEstimate } from '../bindings/DownloadEstimate';
import type { DownloadItem } from '../bindings/DownloadItem';
import type { DownloadJob } from '../bindings/DownloadJob';
import type { DownloadList } from '../bindings/DownloadList';
import type { DownloadState } from '../bindings/DownloadState';
import type { DownloadTarget } from '../bindings/DownloadTarget';
import type { Enqueued } from '../bindings/Enqueued';
import type { Rescan } from '../bindings/Rescan';
import { homeShowFixture } from './catalog';

const MIB = 1024 * 1024;

export const downloadFixture = (id: number, change: Partial<DownloadJob> = {}): DownloadJob => ({
  id,
  anilist_id: 1,
  title: homeShowFixture(1).title,
  episode: String(id),
  mode: 'sub',
  quality: 'best',
  subtitles: 'embed',
  state: 'queued',
  tool: null,
  progress: null,
  received_bytes: 0,
  total_bytes: null,
  fragments_done: null,
  fragments_total: null,
  speed_bps: null,
  eta_seconds: null,
  quality_actual: null,
  subtitle_warning: null,
  attempts: 0,
  error: null,
  retry_at: null,
  ...change,
});

export const downloadsFixture: DownloadJob[] = [
  downloadFixture(1, {
    state: 'downloading',
    tool: 'yt_dlp',
    progress: 0.4,
    received_bytes: 140 * MIB,
    total_bytes: 350 * MIB,
    fragments_done: 60,
    fragments_total: 150,
    speed_bps: 6 * MIB,
    eta_seconds: 35,
    quality_actual: '1080p',
  }),
  downloadFixture(2, { state: 'resolving' }),
  downloadFixture(3),
  downloadFixture(4, {
    state: 'paused',
    tool: 'yt_dlp',
    progress: 0.7,
    received_bytes: 200 * MIB,
    total_bytes: 285 * MIB,
    quality_actual: '720p',
  }),
  downloadFixture(5, {
    state: 'failed',
    tool: 'yt_dlp',
    attempts: 4,
    error: { code: 'downloads.tool_failed', params: { tool: 'yt-dlp', exit_code: '1' }, retryable: true },
  }),
  downloadFixture(6, {
    state: 'completed',
    tool: 'ffmpeg',
    progress: 1,
    received_bytes: 320 * MIB,
    total_bytes: 320 * MIB,
    quality_actual: '1080p',
  }),
];

export const downloadedFileFixture = (id: number, change: Partial<DownloadedFile> = {}): DownloadedFile => ({
  id,
  anilist_id: 1,
  title: homeShowFixture(1).title,
  episode: String(id),
  mode: 'sub',
  size_bytes: 580 * MIB,
  quality: '1080p',
  subtitles: 'embedded',
  missing: false,
  incomplete: null,
  added_at: 1_782_000_000 + id,
  ...change,
});

/** Of two shows: one file is gone, and one was kept although it is too short. */
export const downloadedFilesFixture: DownloadedFile[] = [
  downloadedFileFixture(1),
  downloadedFileFixture(2, { subtitles: 'sidecar' }),
  downloadedFileFixture(3, { missing: true }),
  downloadedFileFixture(4, {
    anilist_id: 2,
    title: homeShowFixture(2).title,
    episode: '1',
    mode: 'dub',
    quality: '720p',
    size_bytes: 290 * MIB,
    subtitles: 'none',
  }),
  downloadedFileFixture(5, {
    anilist_id: 2,
    title: homeShowFixture(2).title,
    episode: '2',
    size_bytes: 210 * MIB,
    incomplete: { found_s: 12 * 60, expected_s: 24 * 60 },
  }),
];

const idle = { speed_bps: null, eta_seconds: null };
const ACTIVE: DownloadState[] = ['resolving', 'downloading', 'finishing'];

/** What becomes of a job, or null when it leaves the list. */
function after(job: DownloadJob, command: DownloadCommand): DownloadJob | null {
  const { state } = job;
  const is = (...states: DownloadState[]) => states.includes(state);
  switch (command) {
    case 'pause':
      return is('queued', ...ACTIVE) ? { ...job, state: 'paused', ...idle } : job;
    case 'resume':
      return is('paused') ? { ...job, state: 'queued' } : job;
    case 'retry':
    case 'keep':
    case 'replace':
    case 'use_sub':
      return is('failed') ? { ...job, state: 'queued', attempts: 0, error: null } : job;
    case 'cancel':
      return is('completed') ? job : null;
    case 'clear_finished':
      return is('completed') ? null : job;
    case 'add_to_library':
      return is('failed') ? { ...job, state: 'completed', error: null } : job;
    case 'move_to_top':
      return job;
  }
}

export function downloadsMock() {
  let jobs = downloadsFixture;
  let files = downloadedFilesFixture;
  let paused = false;
  let last = Math.max(...jobs.map(({ id }) => id));

  const list = (): DownloadList => {
    const count = (...states: DownloadState[]) => jobs.filter(({ state }) => states.includes(state)).length;
    return {
      jobs,
      queue: {
        paused,
        paused_by: null,
        waiting: count('queued'),
        active: count(...ACTIVE),
        paused_jobs: count('paused'),
        failed: count('failed'),
        completed: count('completed'),
        order: jobs.map(({ id }) => id),
      },
    };
  };
  const change = (next: DownloadJob[]) => {
    const news = next.filter((job) => jobs.some((old) => old.id === job.id && old !== job));
    jobs = next;
    for (const { id, episode: _1, mode: _2, quality: _3, subtitles: _4, ...patch } of news) {
      void emit('moonreel://downloads/changed', { id, patch });
    }
    const changed = list();
    void emit('moonreel://downloads/queue', changed.queue);
    return changed;
  };
  const forget = (gone: (file: DownloadedFile) => boolean) => {
    const removed = files.filter(gone);
    files = files.filter((file) => !gone(file));
    for (const anilist_id of new Set(removed.map((file) => file.anilist_id))) {
      void emit('moonreel://library/changed', { anilist_id });
    }
    return removed.length;
  };
  const sorted = (ids: number[]) => {
    const place = ({ id }: DownloadJob) => (ids.includes(id) ? ids.indexOf(id) : ids.length);
    return [...jobs].sort((a, b) => place(a) - place(b));
  };

  return {
    downloads_enqueue: ({ items }): Enqueued => {
      const answer: Enqueued = { added: [], refused: [] };
      for (const { anilist_id, episode, mode, ...wanted } of items as DownloadItem[]) {
        const known = [...jobs, ...answer.added].some(
          (job) => job.anilist_id === anilist_id && job.episode === episode && job.mode === mode,
        );
        if (known) {
          answer.refused.push({ anilist_id, episode, mode, error: { code: 'downloads.duplicate', retryable: false } });
        } else {
          last += 1;
          const { title } = homeShowFixture(anilist_id);
          answer.added.push(downloadFixture(last, { ...wanted, anilist_id, episode, mode, title }));
        }
      }
      change([...jobs, ...answer.added]);
      return answer;
    },
    downloads_list: list,
    downloads_command: (args) => {
      const target = args.target as DownloadTarget;
      const command = args.command as DownloadCommand;
      if (target === 'all' && (command === 'pause' || command === 'resume')) {
        paused = command === 'pause';
        // What runs goes back into the queue.
        return change(
          jobs.map((job) => (paused && ACTIVE.includes(job.state) ? { ...job, state: 'queued', ...idle } : job)),
        );
      }
      if (target !== 'all' && command === 'move_to_top') {
        return change(sorted([target.job]));
      }
      const isMeant = ({ id }: DownloadJob) => target === 'all' || target.job === id;
      return change(jobs.flatMap((job) => (isMeant(job) ? (after(job, command) ?? []) : job)));
    },
    downloads_reorder: ({ ids }) => change(sorted(ids as number[])),
    downloads_estimate: ({ items }): DownloadEstimate => {
      const needed_bytes = (items as DownloadItem[]).length * 600_000_000;
      const free_bytes = 148_000_000_000;
      return { needed_bytes, free_bytes, fits: needed_bytes < free_bytes, tools_missing: null };
    },
    downloads_files: ({ anilistId }) => files.filter((file) => (anilistId ?? file.anilist_id) === file.anilist_id),
    downloads_delete_file: ({ id }) => {
      forget((file) => file.id === id);
      return null;
    },
    downloads_reveal_file: () => null,
    downloads_rescan: (): Rescan => ({
      checked: files.length,
      missing: files.filter((file) => file.missing).length,
    }),
    downloads_clean_missing: () => forget((file) => file.missing),
    downloads_template_example: ({ template }) =>
      String(template)
        .replaceAll('{title}', "Frieren_ Beyond Journey's End")
        .replace(/\{episode(:0\d)?\}/g, '7'),
  } satisfies Record<string, (args: Record<string, unknown>) => unknown>;
}
