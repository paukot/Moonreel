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

export type Mark = 'queued' | 'downloading' | 'downloaded' | 'incomplete';
export type Marks = Readonly<Record<EpisodeNumber, Mark>>;

const ACTIVE = ['resolving', 'downloading', 'finishing'];

/** A file beats a job, unless it is possibly incomplete: then the job is fetching it again. */
function merged(jobs: Marks, files: Marks): Marks {
  const marks = { ...jobs, ...files };
  for (const [episode, mark] of Object.entries(jobs)) if (files[episode] === 'incomplete') marks[episode] = mark;
  return marks;
}

/** A failed job and a missing file leave no mark: the queue and the library tell of them. */
export function marksOf(jobs: readonly DownloadJob[], files: readonly DownloadedFile[], mode: Mode): Marks {
  const queue: Record<EpisodeNumber, Mark> = {};
  const here: Record<EpisodeNumber, Mark> = {};
  for (const job of jobs) {
    if (job.mode !== mode || job.state === 'completed' || job.state === 'failed' || job.state === 'cancelled') continue;
    queue[job.episode] = ACTIVE.includes(job.state) ? 'downloading' : 'queued';
  }
  for (const file of files) {
    if (file.mode === mode && !file.missing) here[file.episode] = file.incomplete ? 'incomplete' : 'downloaded';
  }
  return merged(queue, here);
}

/** The episodes that have a file, in their order. */
export function episodesHere(marks: Marks): EpisodeNumber[] {
  return Object.keys(marks)
    .filter((episode) => marks[episode] === 'downloaded' || marks[episode] === 'incomplete')
    .sort((one, other) => Number(one) - Number(other));
}

/** The marks of a show's episodes, and those that have a file, which a mark of a job does not hide. */
export function useEpisodeMarks(id: AnilistId | undefined, mode: Mode): { marks: Marks; here: EpisodeNumber[] } {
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
        ),
      [id, mode],
    ),
  });
  const files = useQuery({
    ...downloadedFilesQuery(id),
    enabled: id !== undefined,
    select: useCallback((list: DownloadedFile[]) => marksOf([], list, mode), [mode]),
  });
  return { marks: merged(jobs.data ?? {}, files.data ?? {}), here: episodesHere(files.data ?? {}) };
}
