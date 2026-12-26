// SPDX-License-Identifier: GPL-3.0-or-later
import type { CatalogEpisode } from '../bindings/CatalogEpisode';
import type { CatalogHome } from '../bindings/CatalogHome';
import type { CatalogShow } from '../bindings/CatalogShow';
import type { MatchedResults } from '../bindings/MatchedResults';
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
  return {
    anilist_id: 'anilist' in show ? show.anilist : null,
    local_id: 'local' in show ? show.local : null,
    title: found?.title ?? '',
    source_ref: found?.source_ref ?? null,
    episodes: 'anilist' in show && show.anilist === 1 ? progressFixture : [],
    // A show without an ID is never asked about.
    info: 'anilist' in show && found ? showInfoFixture(show.anilist, found.title) : null,
    fetched_at: 'anilist' in show && found ? 1_790_000_000 : null,
    stale: 'anilist' in show && !found,
  };
}
