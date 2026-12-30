// SPDX-License-Identifier: GPL-3.0-or-later
// The exact-match rule, applied to what was already fetched so that the switch asks nothing.
const normalise = (text: string) => text.toLowerCase().split(/\s+/).filter(Boolean).join(' ');

export function exactMatches<T>(query: string, shows: readonly T[], titleOf: (show: T) => string): T[] {
  const wanted = normalise(query);
  return shows.filter((show) => normalise(titleOf(show)) === wanted);
}
