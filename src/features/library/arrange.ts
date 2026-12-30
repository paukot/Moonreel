// SPDX-License-Identifier: GPL-3.0-or-later
// Which shows of a list are drawn, and in what order. The page does it, since a title is
// ordered and searched as it is shown (docs/02, My List).
import type { LibraryItem } from '../../api/bindings/LibraryItem';

export const SORTS = ['watched', 'title', 'score', 'progress', 'added'] as const;
export type Sort = (typeof SORTS)[number];

/** An entry of a list, under the title it is shown by. */
export type Named = LibraryItem & { title: string };

/** Without case and accents. The marks of Japanese kana are part of the letter and stay. */
export const folded = (text: string) =>
  text
    .normalize('NFKD')
    .replace(/[\u0300-\u036f]/g, '')
    // Not by the system's locale: in a Turkish one "I" lowers to another letter than "i".
    .toLowerCase();

const titles = ({ title, show: { title: stored, info } }: Named) => [
  title,
  stored,
  info?.title_english,
  info?.title_romaji,
  info?.title_native,
];

/** How far through the show, where its length is known. */
const through = ({ entry, show: { info } }: Named) =>
  info?.episodes_total ? entry.progress / info.episodes_total : undefined;

/** The higher one first, and what has no value last. */
export const highest = (one: number | null | undefined, other: number | null | undefined) =>
  one === other ? 0 : (other ?? -Infinity) - (one ?? -Infinity);

const orders: Record<Exclude<Sort, 'title'>, (one: Named, other: Named) => number> = {
  watched: (one, other) => highest(one.last_watched_at, other.last_watched_at) || highest(one.added_at, other.added_at),
  score: (one, other) => highest(one.entry.score, other.entry.score),
  // Those of unknown length have no share of it to compare, and follow by their count.
  progress: (one, other) => highest(through(one), through(other)) || highest(one.entry.progress, other.entry.progress),
  added: (one, other) => highest(one.added_at, other.added_at),
};

export function arrange(items: readonly Named[], sort: Sort, filter: string, language: string): Named[] {
  const needle = folded(filter.trim());
  const found = needle
    ? items.filter((item) => titles(item).some((title) => title && folded(title).includes(needle)))
    : [...items];
  const byTitle = new Intl.Collator(language, { numeric: true }).compare;
  return found.sort(
    (one, other) => (sort === 'title' ? 0 : orders[sort](one, other)) || byTitle(one.title, other.title),
  );
}
