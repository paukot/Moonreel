// SPDX-License-Identifier: GPL-3.0-or-later
// The queue for `npm run dev:mock`: one job in each state, which the commands change until the
// page is reloaded. Nothing downloads.
import { emit } from '@tauri-apps/api/event';
import type { CommandError } from '../bindings/CommandError';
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
import { settingsFixture } from './settings';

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

const DUPLICATE: CommandError = { code: 'downloads.duplicate', retryable: false };
const idle = { speed_bps: null, eta_seconds: null };
const ACTIVE: DownloadState[] = ['resolving', 'downloading', 'finishing'];

/** What becomes of a job, or null when it leaves the list. An answer to another failure changes nothing. */
function after(job: DownloadJob, command: DownloadCommand): DownloadJob | null {
  const { state, error } = job;
  const again: DownloadJob = { ...job, state: 'queued', attempts: 0, error: null };
  const is = (...states: DownloadState[]) => states.includes(state);
  switch (command) {
    case 'pause':
      return is('queued', ...ACTIVE) ? { ...job, state: 'paused', ...idle } : job;
    case 'resume':
      return is('paused') ? { ...job, state: 'queued' } : job;
    case 'retry':
      // One that waits for its next try does not wait any longer.
      return is('failed') || (is('queued') && job.retry_at !== null) ? { ...again, retry_at: null } : job;
    case 'keep':
      return error?.code === 'downloads.output_invalid' && error.params?.found_s !== undefined ? again : job;
    case 'replace':
      return error?.code === 'downloads.file_exists' ? again : job;
    case 'use_sub':
      return is('failed') && job.mode === 'dub' ? { ...again, mode: 'sub', progress: null, received_bytes: 0 } : job;
    case 'cancel':
      return is('completed') ? job : null;
    case 'clear_finished':
      return is('completed') ? null : job;
    case 'add_to_library':
      return error?.code === 'downloads.file_exists' ? { ...job, state: 'completed', error: null } : job;
    case 'move_to_top':
      return job;
  }
}

const EXAMPLE: Record<string, string> = {
  title: "Frieren_ Beyond Journey's End",
  title_romaji: 'Sousou no Frieren',
  title_english: "Frieren_ Beyond Journey's End",
  episode: '7',
  'episode:02': '07',
  'episode:03': '007',
  mode: 'sub',
  quality: '1080p',
  year: '2023',
  anilist_id: '154587',
};

/** Null for a template that the host refuses. */
function example(template: string): string | null {
  const segments = template.replace(/\.mp4$/, '').split('/');
  const isGood =
    template.endsWith('.mp4') &&
    segments.length <= 5 &&
    segments.every((segment) => !['', '.', '..'].includes(segment.trim()) && !segment.includes('\\')) &&
    /\{episode(:0[23])?\}/.test(template);
  // What is no token stays, and with it a bracket.
  const filled = template.replace(/\{([^{}]*)\}/g, (token, name: string) => EXAMPLE[name] ?? token);
  return isGood && !/[{}]/.test(filled) ? filled : null;
}

/** How a mock queue begins, where it is not the usual one. */
export interface QueueScene {
  files?: DownloadedFile[];
  paused?: boolean;
  /** The failure that stopped the queue. */
  paused_by?: CommandError;
  /** A program that no download can do without. */
  missing?: CommandError;
  /** What downloads goes on downloading. Not for a test: it runs on the clock. */
  live?: boolean;
}

export function downloadsMock(jobs = downloadsFixture, scene: QueueScene = {}) {
  let files = scene.files ?? downloadedFilesFixture;
  let paused = scene.paused ?? scene.paused_by !== undefined;
  let stopped = scene.paused_by ?? null;
  let last = Math.max(0, ...jobs.map(({ id }) => id));

  const list = (): DownloadList => {
    const count = (...states: DownloadState[]) => jobs.filter(({ state }) => states.includes(state)).length;
    return {
      jobs,
      queue: {
        paused,
        paused_by: stopped,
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
    for (const { id, episode: _1, quality: _2, subtitles: _3, ...patch } of news) {
      void emit('moonreel://downloads/changed', { id, patch });
    }
    const changed = list();
    void emit('moonreel://downloads/queue', changed.queue);
    return changed;
  };
  const isKnown = (wanted: Pick<DownloadItem, 'anilist_id' | 'episode' | 'mode'>, open: DownloadJob[]) => {
    const isIt = (one: DownloadJob | DownloadedFile) =>
      one.anilist_id === wanted.anilist_id && one.episode === wanted.episode && one.mode === wanted.mode;
    const isWhole = (file: DownloadedFile) => !file.missing && !file.incomplete;
    return (
      open.some((job) => job.state !== 'completed' && isIt(job)) || files.some((file) => isWhole(file) && isIt(file))
    );
  };
  const forget = (gone: (file: DownloadedFile) => boolean) => {
    const removed = files.filter(gone);
    files = files.filter((file) => !gone(file));
    for (const anilist_id of new Set(removed.map((file) => file.anilist_id))) {
      void emit('moonreel://library/changed', { anilist_id });
    }
    return removed.length;
  };
  let clock: ReturnType<typeof setInterval> | undefined;
  /** Only once the queue is read: a scene that nobody chose stays still. */
  const run = () => {
    if (!scene.live || clock !== undefined) return;
    clock = setInterval(() => {
      change(
        jobs.map((job) => {
          if (job.state !== 'downloading' || job.progress === null) return job;
          const progress = job.progress >= 0.99 ? 0 : job.progress + 0.01;
          return { ...job, progress, received_bytes: Math.round((job.total_bytes ?? 0) * progress) };
        }),
      );
    }, 500);
  };
  const sorted = (ids: number[]) => {
    const place = ({ id }: DownloadJob) => (ids.includes(id) ? ids.indexOf(id) : ids.length);
    return [...jobs].sort((a, b) => place(a) - place(b));
  };

  return {
    downloads_enqueue: ({ items }): Enqueued => {
      const answer: Enqueued = { added: [], refused: [] };
      for (const { anilist_id, episode, mode, ...wanted } of items as DownloadItem[]) {
        if (isKnown({ anilist_id, episode, mode }, [...jobs, ...answer.added])) {
          answer.refused.push({ anilist_id, episode, mode, error: DUPLICATE });
        } else {
          last += 1;
          const { title } = homeShowFixture(anilist_id);
          answer.added.push(downloadFixture(last, { ...wanted, anilist_id, episode, mode, title }));
        }
      }
      change([...jobs, ...answer.added]);
      return answer;
    },
    downloads_list: () => {
      run();
      return list();
    },
    downloads_command: (args) => {
      const target = args.target as DownloadTarget;
      const command = args.command as DownloadCommand;
      if (target === 'all' && (command === 'pause' || command === 'resume')) {
        paused = command === 'pause';
        stopped = null;
        // What runs goes back into the queue.
        return change(
          jobs.map((job) => (paused && ACTIVE.includes(job.state) ? { ...job, state: 'queued', ...idle } : job)),
        );
      }
      if (target !== 'all' && command === 'move_to_top') {
        return change(sorted([target.job]));
      }
      if (target === 'all' && !['cancel', 'retry', 'clear_finished'].includes(command)) {
        return list();
      }
      const isMeant = ({ id }: DownloadJob) => target === 'all' || target.job === id;
      const isDouble = (job: DownloadJob) => isMeant(job) && isKnown({ ...job, mode: 'sub' }, jobs);
      if (command === 'use_sub' && jobs.some((job) => job.mode === 'dub' && job.state === 'failed' && isDouble(job))) {
        return Promise.reject(DUPLICATE);
      }
      return change(jobs.flatMap((job) => (isMeant(job) ? (after(job, command) ?? []) : job)));
    },
    downloads_reorder: ({ ids }) => change(sorted(ids as number[])),
    downloads_estimate: ({ items }): DownloadEstimate => {
      const needed_bytes = (items as DownloadItem[]).length * 600_000_000;
      const free_bytes = 148_000_000_000;
      // As the host: the space that is to be kept free counts too.
      const fits = free_bytes >= needed_bytes + settingsFixture['downloads.min_free_space'] * 1_000_000_000;
      return { needed_bytes, free_bytes, fits, tools_missing: scene.missing ?? null };
    },
    downloads_files: ({ anilistId }) => files.filter((file) => (anilistId ?? file.anilist_id) === file.anilist_id),
    downloads_delete_file: ({ id }) => {
      forget((file) => file.id === id);
      return null;
    },
    downloads_forget_file: ({ id }) => {
      forget((file) => file.id === id);
      return true;
    },
    downloads_reveal_file: () => null,
    downloads_rescan: (): Rescan => ({
      checked: files.length,
      missing: files.filter((file) => file.missing).length,
    }),
    downloads_clean_missing: () => forget((file) => file.missing),
    downloads_template_example: ({ template }) =>
      example(String(template)) ??
      Promise.reject({ code: 'app.setting_invalid', params: { key: 'downloads.template' }, retryable: false }),
  } satisfies Record<string, (args: Record<string, unknown>) => unknown>;
}
