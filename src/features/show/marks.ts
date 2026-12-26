// SPDX-License-Identifier: GPL-3.0-or-later
// The episodes that "Mark 4–8 as watched too?" asks about (docs/07, Rules the schema cannot
// express).
import type { CatalogEpisode } from '../../api/bindings/CatalogEpisode';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';

/**
 * The whole-numbered episodes of the list that are not marked, above the progress of the
 * list entry and below the furthest watched one.
 */
export function unwatchedBelow(
  episodes: readonly EpisodeNumber[],
  saved: readonly CatalogEpisode[],
  progress: number,
): EpisodeNumber[] {
  const watched = new Set(saved.filter((row) => row.watched).map((row) => row.episode));
  const furthest = Math.max(0, ...[...watched].map(Number).filter(Number.isInteger));
  return episodes.filter((episode) => {
    const number = Number(episode);
    return Number.isInteger(number) && number > progress && number < furthest && !watched.has(episode);
  });
}
