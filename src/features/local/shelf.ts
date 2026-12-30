// SPDX-License-Identifier: GPL-3.0-or-later
// Which shows of My Library are drawn, and in what order. It is kept while the app is open
// (docs/02, My Library).
import { create } from 'zustand';
import type { LocalShow } from '../../api/bindings/LocalShow';
import { folded, highest } from '../library/arrange';

export type WatchState = 'unstarted' | 'started' | 'finished';

export const SHELF_SORTS = ['recent', 'title', 'score', 'year', 'episodes', 'size'] as const;
export type ShelfSort = (typeof SHELF_SORTS)[number];

export interface ShelfFilters {
  text: string;
  /** AniList's words for them. */
  formats: string[];
  watch: WatchState | null;
  /** The ID of a folder of the library. */
  root: number | null;
  resolutions: string[];
  dualAudio: boolean;
  incomplete: boolean;
}

export const NO_SHELF_FILTERS: ShelfFilters = {
  text: '',
  formats: [],
  watch: null,
  root: null,
  resolutions: [],
  dualAudio: false,
  incomplete: false,
};

interface Shelf {
  tab: 'shows' | 'disk' | 'unmatched';
  view: 'grid' | 'table';
  sort: ShelfSort;
  filters: ShelfFilters;
}

export const useShelfStore = create<Shelf>()(() => ({
  tab: 'shows',
  view: 'grid',
  sort: 'recent',
  filters: NO_SHELF_FILTERS,
}));

/** A show of My Library, under the title it is shown by. */
export type NamedLocal = LocalShow & { title: string };

/** How many episodes there could be files of: all that came out, as far as AniList says. */
export function episodesOut({ card: { show } }: LocalShow): number | null {
  const { episodes_total = null, next_airing_episode = null } = show.info ?? {};
  return next_airing_episode === null ? episodes_total : next_airing_episode - 1;
}

export function episodesHere({ card: { availability } }: LocalShow): number {
  return (availability?.episode_count ?? 0) + (availability?.movie_count ?? 0);
}

export const isIncomplete = (show: LocalShow) => episodesHere(show) < (episodesOut(show) ?? 0);

export const sizeOf = ({ makeup }: LocalShow) => makeup.folders.reduce((sum, { bytes }) => sum + bytes, 0);

export function watchState({ card, watched }: LocalShow): WatchState {
  const total = card.show.info?.episodes_total;
  if (card.status === 'completed' || (total && watched >= total)) return 'finished';
  return watched > 0 || (card.next?.position ?? 0) > 0 ? 'started' : 'unstarted';
}

function fits(show: NamedLocal, filters: ShelfFilters, needle: string): boolean {
  const { info, title } = show.card.show;
  const { folders, resolutions, dual_audio } = show.makeup;
  const titles = [show.title, title, info?.title_english, info?.title_romaji, info?.title_native];
  return (
    (!needle || titles.some((one) => one && folded(one).includes(needle))) &&
    (!filters.formats.length || filters.formats.includes(info?.format ?? '')) &&
    (!filters.watch || watchState(show) === filters.watch) &&
    (filters.root === null || folders.some(({ root_id }) => root_id === filters.root)) &&
    (!filters.resolutions.length || filters.resolutions.some((one) => resolutions.includes(one))) &&
    (!filters.dualAudio || dual_audio) &&
    (!filters.incomplete || isIncomplete(show))
  );
}

const orders: Record<ShelfSort, (show: NamedLocal) => number | null | undefined> = {
  recent: ({ card }) => card.availability?.last_added_at,
  title: () => 0,
  score: ({ card }) => card.show.info?.score,
  year: ({ card }) => card.show.info?.season_year,
  episodes: episodesHere,
  size: sizeOf,
};

export function arrangeShelf(shows: readonly NamedLocal[], filters: ShelfFilters, sort: ShelfSort, language: string) {
  const needle = folded(filters.text.trim());
  const byTitle = new Intl.Collator(language, { numeric: true }).compare;
  const value = orders[sort];
  return shows
    .filter((show) => fits(show, filters, needle))
    .sort((one, other) => highest(value(one), value(other)) || byTitle(one.title, other.title));
}

/** "2160p" before "1080p". */
export const resolutionsOf = (shows: readonly LocalShow[]) =>
  [...new Set(shows.flatMap(({ makeup }) => makeup.resolutions))].sort((one, other) => parseInt(other) - parseInt(one));

/** In the order in which `known` has them. */
export const formatsOf = <T extends string>(shows: readonly LocalShow[], known: readonly T[]): T[] => {
  const here = new Set(shows.map(({ card }) => card.show.info?.format));
  return known.filter((format) => here.has(format));
};
