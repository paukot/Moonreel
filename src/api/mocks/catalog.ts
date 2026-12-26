// SPDX-License-Identifier: GPL-3.0-or-later
import type { CatalogEpisode } from '../bindings/CatalogEpisode';
import type { CatalogHome } from '../bindings/CatalogHome';
import type { CatalogShow } from '../bindings/CatalogShow';
import type { MatchedResults } from '../bindings/MatchedResults';
import type { Relation } from '../bindings/Relation';
import type { Rematch } from '../bindings/Rematch';
import type { ShowInfo } from '../bindings/ShowInfo';
import type { SourceShow } from '../bindings/SourceShow';
import type { WantedShow } from '../bindings/WantedShow';
import { searchFixture } from './engine';

/** The first show: one episode watched, the next one stopped in the middle. */
export const progressFixture: CatalogEpisode[] = [
  { episode: '2', position: 42, duration: 90, watched: false, resume_at: 42 },
  { episode: '1', position: 88, duration: 90, watched: true, resume_at: null },
];

/** A show AniList has been asked about. */
export const showInfoFixture = (anilist: number, title: string): ShowInfo => ({
  anilist_id: anilist,
  mal_id: anilist,
  title_romaji: title,
  title_english: title,
  title_native: null,
  synonyms: [],
  format: 'TV',
  status: 'FINISHED',
  episodes_total: 4,
  duration_min: 24,
  season: 'FALL',
  season_year: 2026,
  start_date: '2026-10-01',
  end_date: null,
  genres: ['Drama'],
  score: 81,
  synopsis: 'A keeper stays with the light.',
  cover_color: '#2f4858',
  next_airing_episode: null,
  next_airing_at: null,
  relations: [],
  poster: true,
  banner: false,
});

const related = (anilist: number, relation: string, title: string, format: string): Relation => ({
  anilist_id: anilist,
  relation,
  title_romaji: title,
  title_english: title,
  format,
});

const DAY_S = 24 * 60 * 60;

/** Where a show differs from the plain one: the first has relations, the second still airs. */
const DETAILS: Record<number, () => Partial<ShowInfo>> = {
  1: () => ({
    title_native: '灯台守',
    banner: true,
    relations: [
      related(2, 'SEQUEL', 'The Lantern Keeper: Second Watch', 'TV'),
      related(3, 'SIDE_STORY', 'The Lantern Keeper: The Long Night', 'OVA'),
    ],
  }),
  2: () => ({
    status: 'RELEASING',
    episodes_total: 12,
    season_year: 2026,
    next_airing_episode: 5,
    next_airing_at: Math.floor(Date.now() / 1000) + 2 * DAY_S,
    relations: [related(1, 'PREQUEL', 'The Lantern Keeper', 'TV')],
  }),
  // Still to air.
  3: () => ({
    format: 'OVA',
    status: 'NOT_YET_RELEASED',
    episodes_total: 1,
    season: 'WINTER',
    season_year: 2027,
    start_date: '2027-01-05',
    score: null,
    synopsis: 'The night the light went out, told by those who kept watch.',
    relations: [related(1, 'PARENT', 'The Lantern Keeper', 'TV')],
  }),
};

/** The shows that are not among the results of a search. */
const UNLISTED: Record<number, string> = {
  3: 'The Lantern Keeper: The Long Night',
  4: 'Harbour Lights',
  5: 'Paper Harbour',
};

export const homeFixture: CatalogHome = {
  trending: { shows: [showInfoFixture(1, 'The Lantern Keeper')], fetched_at: 1_790_000_000, stale: false },
  season: { shows: [], fetched_at: null, stale: true },
};

/** What AniList has under a title that fits more than one show. */
export const metadataFixture: ShowInfo[] = [
  showInfoFixture(1, 'The Lantern Keeper'),
  showInfoFixture(2, 'The Lantern Keeper: Second Watch'),
];

/** A result with an ID is that show, and any other is unknown to AniList. */
export function matchFixture(results: SourceShow[]): MatchedResults {
  return {
    results: results.map(({ anilist_id, local_id, title }) => ({
      outcome: anilist_id === null ? 'unmatched' : 'matched',
      anilist_id,
      local_id,
      confidence: null,
      show: anilist_id === null ? null : showInfoFixture(anilist_id, title),
    })),
    complete: true,
    retry_after_s: null,
  };
}

/** Another source result leaves a show with an ID what it is, and is a show of its own for one without. */
export function rematchFixture(show: WantedShow, to: Rematch): WantedShow {
  if ('anilist' in to) return to;
  const { anilist_id, local_id } = to.source;
  if ('anilist' in show) return show;
  if (anilist_id !== null) return { anilist: anilist_id };
  return local_id === null ? show : { local: local_id };
}

export function catalogFixture(show: WantedShow): CatalogShow {
  const found = searchFixture.find((result) =>
    'anilist' in show ? result.anilist_id === show.anilist : result.local_id === show.local,
  );
  const title = found?.title ?? ('anilist' in show ? UNLISTED[show.anilist] : undefined);
  // A show without an ID is never asked about.
  const info =
    'anilist' in show && title ? { ...showInfoFixture(show.anilist, title), ...DETAILS[show.anilist]?.() } : null;
  return {
    anilist_id: 'anilist' in show ? show.anilist : null,
    local_id: 'local' in show ? show.local : null,
    title: title ?? '',
    source_ref: found?.source_ref ?? null,
    episodes: 'anilist' in show && show.anilist === 1 ? progressFixture : [],
    info,
    library: null,
    // The fourth is a guess from a title, met in the `guessed` scenario.
    needs_check: 'anilist' in show && show.anilist === 4,
    fetched_at: info ? 1_790_000_000 : null,
    stale: 'anilist' in show && !info,
  };
}
