// SPDX-License-Identifier: GPL-3.0-or-later
// What the episode list says of the downloads of a show, in the version it shows.
import { useQuery } from '@tanstack/react-query';
import { useCallback } from 'react';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { DownloadJob } from '../../api/bindings/DownloadJob';
import type { DownloadedFile } from '../../api/bindings/DownloadedFile';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import type { Mode } from '../../api/bindings/Mode';
import { downloadedFilesQuery, downloadsQuery } from './queries';

export type Mark = 'queued' | 'downloading' | 'downloaded';
export type Marks = Readonly<Record<EpisodeNumber, Mark>>;

export interface EpisodeMarks {
  marks: Marks;
  /** Those whose file is possibly incomplete. That is said of them whatever their mark. */
  incomplete: EpisodeNumber[];
}

const ACTIVE = ['resolving', 'downloading', 'finishing'];

/** A file beats a job, unless it is possibly incomplete: then the job is fetching it again. */
function merged(jobs: Marks, files: EpisodeMarks): EpisodeMarks {
  const marks = { ...jobs, ...files.marks };
  for (const episode of files.incomplete) marks[episode] = jobs[episode] ?? marks[episode]!;
  return { marks, incomplete: files.incomplete };
}

/** A failed job and a missing file leave no mark: the queue and the library tell of them. */
export function marksOf(jobs: readonly DownloadJob[], files: readonly DownloadedFile[], mode: Mode): EpisodeMarks {
  const queue: Record<EpisodeNumber, Mark> = {};
  const here: Record<EpisodeNumber, Mark> = {};
  const incomplete: EpisodeNumber[] = [];
  for (const job of jobs) {
    if (job.mode !== mode || job.state === 'completed' || job.state === 'failed' || job.state === 'cancelled') continue;
    queue[job.episode] = ACTIVE.includes(job.state) ? 'downloading' : 'queued';
  }
  for (const file of files) {
    if (file.mode !== mode || file.missing) continue;
    here[file.episode] = 'downloaded';
    if (file.incomplete) incomplete.push(file.episode);
  }
  return merged(queue, { marks: here, incomplete });
}

/** The marks of a show's episodes, and those that have a file, which a mark of a job does not hide. */
export function useEpisodeMarks(id: AnilistId | undefined, mode: Mode): EpisodeMarks & { here: EpisodeNumber[] } {
  // Kept to the states alone, so that progress does not draw the page again.
  const jobs = useQuery({
    ...downloadsQuery,
    enabled: id !== undefined,
    select: useCallback(
      (list: { jobs: readonly DownloadJob[] }) =>
        marksOf(
          list.jobs.filter((job) => job.anilist_id === id),
          [],
          mode,
        ).marks,
      [id, mode],
    ),
  });
  const files = useQuery({
    ...downloadedFilesQuery(id),
    enabled: id !== undefined,
    select: useCallback((list: DownloadedFile[]) => marksOf([], list, mode), [mode]),
  });
  const onDisk = files.data ?? { marks: {}, incomplete: [] };
  const here = Object.keys(onDisk.marks).sort((one, other) => Number(one) - Number(other));
  return { ...merged(jobs.data ?? {}, onDisk), here };
}
