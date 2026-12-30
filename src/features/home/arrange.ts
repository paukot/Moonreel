// SPDX-License-Identifier: GPL-3.0-or-later
// The rows of Home (docs/02, Home): in which order they stand, and what the host calls them.
import type { CatalogTaste } from '../../api/bindings/CatalogTaste';
import type { HomeRow } from '../../api/bindings/HomeRow';
import type { HomeRowPlace } from '../../api/bindings/HomeRowPlace';
import type { RowId } from '../../api/bindings/RowId';
import type { TrackerKind } from '../../api/bindings/TrackerKind';

/** Every row by its name, in the order they have until the user changes it. */
// Named in full, so that the check of the translation files finds them.
export const ROW_NAMES = {
  continue: 'home:rows.continue',
  up_next: 'home:rows.up_next',
  new_on_disk: 'home:rows.new_on_disk',
  top10: 'home:rows.top10',
  airing_today: 'home:rows.airing_today',
  because: 'home:rows.because_any',
  recommended: 'home:rows.recommended',
  suggested: 'home:rows.suggested',
  ready_to_start: 'home:rows.ready_to_start',
  favourites_on_disk: 'home:rows.favourites_on_disk',
  season: 'home:rows.season',
  genres: 'home:rows.genres',
  franchise_next: 'home:rows.franchise_next',
  popular: 'home:rows.popular',
  upcoming: 'home:rows.upcoming',
  rewatch: 'home:rows.rewatch',
  collections: 'home:rows.collections',
} as const satisfies Record<HomeRow, string>;

const ALL = Object.keys(ROW_NAMES) as HomeRow[];

/** The rows as the user has arranged them. One that the arrangement does not know yet comes after it. */
export function arranged(places: readonly HomeRowPlace[]): HomeRowPlace[] {
  const known = new Set(places.map(({ row }) => row));
  return [...places, ...ALL.filter((row) => !known.has(row)).map((row) => ({ row, shown: true }))];
}

/** How many rows are asked for with what the billboard needs. */
const LEADING = 3;

/** Rows that come from an account, and from which. */
export const NEEDS: Partial<Record<HomeRow, TrackerKind>> = {
  recommended: 'anilist',
  favourites_on_disk: 'anilist',
  suggested: 'mal',
};

/** Rows of which there are as many as the user's taste, collections and account make. The host says which there are (`catalog_taste`). */
const ofTaste = (row: HomeRow) => row === 'because' || row === 'genres' || row === 'collections' || row in NEEDS;

/** What the host calls a row. Nothing for one that its taste has to name and has not. */
export function idsOf(row: HomeRow, taste: CatalogTaste | undefined): RowId[] {
  if (row === 'because') return (taste?.because ?? []).map((show) => `because:${show.anilist_id}` as const);
  if (row === 'genres') return (taste?.genres ?? []).map((genre) => `genre:${genre}` as const);
  if (row === 'collections') return (taste?.collections ?? []).map((name) => `collection:${name}` as const);
  const needed = NEEDS[row];
  if (needed && !taste?.trackers.includes(needed)) return [];
  return [row];
}

/**
 * The rows in the two groups they are asked for in: what the page begins with, which waits for nothing else, and the
 * others. The billboard takes its shows from Continue watching and the season, so those come first in any case.
 */
export function groups(rows: readonly HomeRow[], taste: CatalogTaste | undefined): { first: RowId[]; rest: RowId[] } {
  const until = rows.findIndex(ofTaste);
  const leading = rows.slice(0, until < 0 ? LEADING : Math.min(until, LEADING));
  const first = [...new Set<RowId>(['continue', 'season', ...leading.flatMap((row) => idsOf(row, taste))])];
  return { first, rest: rows.flatMap((row) => idsOf(row, taste)).filter((id) => !first.includes(id)) };
}

export const asksTaste = (rows: readonly HomeRow[]) => rows.some(ofTaste);
