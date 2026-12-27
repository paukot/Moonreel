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
  /** Those of `queued` and `failed` whose file is here, possibly incomplete. */
  again: EpisodeNumber[];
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
  // A completed or cancelled job stands in nobody's way.
  const open = new Map(
    jobs
      .filter((job) => job.mode === mode && job.state !== 'completed' && job.state !== 'cancelled')
      .map((job) => [job.episode, job.state]),
  );
  const result: Plan = { add: [], downloaded: [], incomplete: [], again: [], queued: [], failed: [] };
  for (const episode of chosen) {
    const file = there.get(episode);
    const job = open.get(episode);
    // A possibly incomplete file with an open job is being fetched again, and counts as the job does.
    if (file?.incomplete) (job ? result.again : result.incomplete).push(episode);
    if (file && !(file.incomplete && job)) result.downloaded.push(episode);
    else if (job === 'failed') result.failed.push(episode);
    else if (job) result.queued.push(episode);
    else result.add.push(episode);
  }
  return result;
}

/** More than this many are asked about once more (docs/06). */
export const BATCH = 50;
