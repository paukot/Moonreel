// SPDX-License-Identifier: GPL-3.0-or-later
// The downloaded files, by show, as the library draws them.
import type { DownloadedFile } from '../../api/bindings/DownloadedFile';

export interface ShowFiles {
  anilist_id: number;
  title: string;
  /** By episode, the sub before the dub. */
  files: DownloadedFile[];
  /** A sub and a dub of one episode are one. */
  episodes: number;
  /** Of the files that are there. */
  size_bytes: number;
}

/** The order of episode numbers, which are words: "2" before "10", and "2.5" between 2 and 3. */
export const byEpisode = (a: DownloadedFile, b: DownloadedFile) =>
  a.episode.localeCompare(b.episode, undefined, { numeric: true }) || b.mode.localeCompare(a.mode);

/** The show with the newest file first. */
export function byShow(files: readonly DownloadedFile[]): ShowFiles[] {
  const shows = new Map<number, DownloadedFile[]>();
  for (const file of [...files].sort((a, b) => b.added_at - a.added_at)) {
    shows.set(file.anilist_id, [...(shows.get(file.anilist_id) ?? []), file]);
  }
  return [...shows].map(([anilist_id, own]) => ({
    anilist_id,
    title: own[0]!.title,
    episodes: new Set(own.map((file) => file.episode)).size,
    size_bytes: own.reduce((sum, file) => sum + (file.missing ? 0 : file.size_bytes), 0),
    files: own.sort(byEpisode),
  }));
}
