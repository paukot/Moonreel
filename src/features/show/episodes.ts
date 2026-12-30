// SPDX-License-Identifier: GPL-3.0-or-later
// The episodes of a show: those with a file on this computer, and those that AniList knows of.
import type { EpisodeMetadata } from '../../api/bindings/EpisodeMetadata';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import type { LocalMediaFile } from '../../api/bindings/LocalMediaFile';
import type { ShowInfo } from '../../api/bindings/ShowInfo';

/** No show has as many. More than that is a mistake of the source, and would only fill the memory. */
const MOST = 10_000;

/** A film is its own first episode. */
const episodeOf = ({ episode, kind }: LocalMediaFile) => episode ?? (kind === 'movie' ? '1' : null);

export type FilesByEpisode = ReadonlyMap<EpisodeNumber, readonly LocalMediaFile[]>;

/** The files of each episode, in the order of the files. Extras are none. */
export function filesByEpisode(files: readonly LocalMediaFile[]): FilesByEpisode {
  const found = new Map<EpisodeNumber, LocalMediaFile[]>();
  for (const file of files) {
    const episode = episodeOf(file);
    if (file.kind === 'extra' || file.missing || episode === null) continue;
    const others = found.get(episode);
    if (others) others.push(file);
    else found.set(episode, [file]);
  }
  return found;
}

/** How many episodes are out, as far as AniList says. */
export function airedCount({ status, episodes_total, next_airing_episode }: ShowInfo): number {
  if (status === 'NOT_YET_RELEASED') return 0;
  if (next_airing_episode !== null) return Math.max(0, next_airing_episode - 1);
  // One that is still airing has a number of episodes to come, and not of those that are out.
  return status === 'RELEASING' ? 0 : (episodes_total ?? 0);
}

/** Those on this computer and those that are out, in the order of their numbers. */
export function allEpisodes(onDisk: readonly EpisodeNumber[], info: ShowInfo | null): EpisodeNumber[] {
  const out = Array.from({ length: Math.min(MOST, info ? airedCount(info) : 0) }, (_, at) => String(at + 1));
  const known = new Set(out);
  const more = onDisk.filter((episode) => !known.has(episode));
  if (more.length === 0) return out;
  // The host has sorted them, and a number that is none stays where it is.
  if (out.length === 0) return more;
  const place = (episode: EpisodeNumber) => (Number.isNaN(Number(episode)) ? Infinity : Number(episode));
  return [...out, ...more].sort((one, other) => place(one) - place(other) || 0);
}

export interface EpisodeWords {
  title: string | null;
  synopsis: string | null;
}

/** What each episode is called and about. Kitsu has more to say of them than AniList. */
export function wordsByEpisode(
  info: ShowInfo | null | undefined,
  details: readonly EpisodeMetadata[] | undefined,
): ReadonlyMap<EpisodeNumber, EpisodeWords> {
  const words = new Map<EpisodeNumber, EpisodeWords>();
  for (const { episode, title } of info?.episode_titles ?? []) words.set(episode, { title, synopsis: null });
  for (const { episode, title, synopsis } of details ?? []) {
    words.set(episode, { title: title ?? words.get(episode)?.title ?? null, synopsis });
  }
  return words;
}
