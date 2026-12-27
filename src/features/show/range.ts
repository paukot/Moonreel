// SPDX-License-Identifier: GPL-3.0-or-later
// A range written as two episode numbers, taken in the order of the list: numbers are words,
// and "2.5" lies between 2 and 3 because the source says so.
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';

export function rangeOf(episodes: readonly EpisodeNumber[], from: string, to: string) {
  const start = episodes.indexOf(from.trim());
  const end = episodes.indexOf(to.trim());
  return {
    fromUnknown: start < 0,
    toUnknown: end < 0,
    backwards: start >= 0 && end >= 0 && end < start,
    episodes: start >= 0 && end >= start ? episodes.slice(start, end + 1) : [],
  };
}
