// SPDX-License-Identifier: GPL-3.0-or-later
// The exact-match rule, applied to what was already fetched so that the switch asks nothing.
const normalise = (text: string) => text.toLowerCase().split(/\s+/).filter(Boolean).join(' ');

export function exactMatches<T extends { title: string }>(query: string, shows: T[]): T[] {
  const wanted = normalise(query);
  return shows.filter((show) => normalise(show.title) === wanted);
}
