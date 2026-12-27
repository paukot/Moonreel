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

/** A file beats a job. A failed job and a missing file leave no mark: the queue and the library tell of them. */
export function marksOf(jobs: readonly DownloadJob[], files: readonly DownloadedFile[], mode: Mode): Marks {
  const marks: Record<EpisodeNumber, Mark> = {};
  for (const job of jobs) {
    if (job.mode !== mode || job.state === 'completed' || job.state === 'failed' || job.state === 'cancelled') continue;
    marks[job.episode] = ACTIVE.includes(job.state) ? 'downloading' : 'queued';
  }
  for (const file of files) {
    if (file.mode === mode && !file.missing) marks[file.episode] = file.incomplete ? 'incomplete' : 'downloaded';
  }
  return marks;
}

/** The episodes that have a file, in their order. */
export function episodesHere(marks: Marks): EpisodeNumber[] {
  return Object.keys(marks)
    .filter((episode) => marks[episode] === 'downloaded' || marks[episode] === 'incomplete')
    .sort((one, other) => Number(one) - Number(other));
}

export function useEpisodeMarks(id: AnilistId | undefined, mode: Mode): Marks {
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
  return { ...jobs.data, ...files.data };
}
