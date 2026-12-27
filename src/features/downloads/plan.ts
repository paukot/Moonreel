// SPDX-License-Identifier: GPL-3.0-or-later
// What the download dialog would add of the episodes that were chosen, and why not the rest.
import type { DownloadedFile } from '../../api/bindings/DownloadedFile';
import type { DownloadJob } from '../../api/bindings/DownloadJob';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import type { Mode } from '../../api/bindings/Mode';

export interface Plan {
  add: EpisodeNumber[];
  /** A file of this version is there. One that was kept although it is too short counts. */
  downloaded: EpisodeNumber[];
  /** Those of `downloaded` whose file is possibly incomplete. */
  incomplete: EpisodeNumber[];
  queued: EpisodeNumber[];
  /** A job for it failed. The host refuses a second one, so it is retried in Downloads. */
  failed: EpisodeNumber[];
}

export function plan(
  chosen: readonly EpisodeNumber[],
  mode: Mode,
  files: readonly DownloadedFile[],
  jobs: readonly DownloadJob[],
): Plan {
  const there = new Map(
    files.filter((file) => file.mode === mode && !file.missing).map((file) => [file.episode, file]),
  );
  const state = new Map(jobs.filter((job) => job.mode === mode).map((job) => [job.episode, job.state]));
  const result: Plan = { add: [], downloaded: [], incomplete: [], queued: [], failed: [] };
  for (const episode of chosen) {
    const file = there.get(episode);
    const job = state.get(episode);
    if (file) {
      result.downloaded.push(episode);
      if (file.incomplete) result.incomplete.push(episode);
    } else if (job === 'failed') result.failed.push(episode);
    // A completed job whose file is gone stands in nobody's way.
    else if (job && job !== 'completed' && job !== 'cancelled') result.queued.push(episode);
    else result.add.push(episode);
  }
  return result;
}

/** More than this many are asked about once more (docs/06). */
export const BATCH = 50;
