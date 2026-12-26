// SPDX-License-Identifier: GPL-3.0-or-later
// Which episode the main button of a show page plays (docs/02, Show page).
import type { CatalogEpisode } from '../../api/bindings/CatalogEpisode';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';

export interface NextUp {
  /** `play` for a show not begun, `again` for one watched to the end. */
  kind: 'play' | 'continue' | 'again';
  episode: EpisodeNumber;
}

/** `episodes` in the order of the source, `saved` with the one played last first. */
export function nextUp(episodes: readonly EpisodeNumber[], saved: readonly CatalogEpisode[]): NextUp | undefined {
  if (episodes.length === 0) return undefined;
  const latest = saved.find((row) => episodes.includes(row.episode));
  if (latest && !latest.watched && latest.resume_at !== null) return { kind: 'continue', episode: latest.episode };

  const watched = new Set(saved.filter((row) => row.watched).map((row) => row.episode));
  const furthest = episodes.findLastIndex((episode) => watched.has(episode));
  if (furthest < 0) return { kind: 'play', episode: episodes[0] };
  const next =
    episodes.slice(furthest + 1).find((episode) => !watched.has(episode)) ??
    episodes.find((episode) => !watched.has(episode));
  return next === undefined ? { kind: 'again', episode: episodes[0] } : { kind: 'continue', episode: next };
}
