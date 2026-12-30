// SPDX-License-Identifier: GPL-3.0-or-later
import type { AnilistId } from '../bindings/AnilistId';
import type { CatalogHome } from '../bindings/CatalogHome';
import type { CatalogRow } from '../bindings/CatalogRow';
import type { CatalogSchedule } from '../bindings/CatalogSchedule';
import type { CatalogShow } from '../bindings/CatalogShow';
import type { CatalogTaste } from '../bindings/CatalogTaste';
import type { CharacterPage } from '../bindings/CharacterPage';
import type { DiscoverPage } from '../bindings/DiscoverPage';
import type { DiscoverQuery } from '../bindings/DiscoverQuery';
import type { EpisodeMetadata } from '../bindings/EpisodeMetadata';
import type { Filters } from '../bindings/Filters';
import type { OwnResults } from '../bindings/OwnResults';
import type { Rematch } from '../bindings/Rematch';
import type { RowId } from '../bindings/RowId';
import type { SearchResults } from '../bindings/SearchResults';
import type { ShowInfo } from '../bindings/ShowInfo';
import type { StaffPage } from '../bindings/StaffPage';
import type { StudioPage } from '../bindings/StudioPage';
import type { VoicedCharacter } from '../bindings/VoicedCharacter';
import type { WantedShow } from '../bindings/WantedShow';
import type { WorksSort } from '../bindings/WorksSort';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const catalogCommands = {
  /**
   * What is known without asking the source. With `refresh`, AniList is asked first for what is old. Rejects with
   * `engine.result_shifted` for a local ID that is gone.
   */
  catalog_show: (show: WantedShow, refresh?: boolean) => invoke<CatalogShow>('catalog_show', { show, refresh }),
  /** The trending and season lists as they are known. With `refresh`, AniList is asked first for the old ones. */
  catalog_home: (refresh?: boolean) => invoke<CatalogHome>('catalog_home', { refresh }),
  /**
   * The named rows of Home as they are known, in the order of `ids`. With `refresh`, AniList is asked first for the old
   * ones, in as few requests as that takes, so rows are best asked for together. `background` is for rows that are not
   * in view: their request lets every other go first.
   */
  catalog_rows: (ids: RowId[], options: { refresh?: boolean; background?: boolean } = {}) =>
    invoke<CatalogRow[]>('catalog_rows', { ids, ...options }),
  /** The shows and genres that `because:` and `genre:` rows can be of, by what was watched. Asks nobody. */
  catalog_taste: () => invoke<CatalogTaste>('catalog_taste'),
  /**
   * What airs from one time until before another, both in Unix seconds, and a week at most. It is kept for an hour under
   * these very times: they should be starts of days, not the present moment.
   */
  catalog_schedule: (from: number, to: number) => invoke<CatalogSchedule>('catalog_schedule', { from, to }),
  /** The genres and tags that `catalog_discover` takes. */
  catalog_filters: () => invoke<Filters>('catalog_filters'),
  /** Rejects with `catalog.not_found` when AniList has no such studio. `page` begins with 1. */
  catalog_studio: (id: number, page?: number, sort?: WorksSort) =>
    invoke<StudioPage>('catalog_studio', { id, page, sort }),
  /** Someone who works on shows. Rejects with `catalog.not_found` when AniList has no such person. */
  catalog_staff: (id: number, page?: number, sort?: WorksSort) =>
    invoke<StaffPage>('catalog_staff', { id, page, sort }),
  /** Rejects with `catalog.not_found` when AniList has no such character. */
  catalog_character: (id: number, page?: number, sort?: WorksSort) =>
    invoke<CharacterPage>('catalog_character', { id, page, sort }),
  /** The characters of a show, each with its voices in every language. The show itself names the Japanese ones. */
  catalog_cast: (anilistId: AnilistId) => invoke<VoicedCharacter[]>('catalog_cast', { anilistId }),
  /** Opens one of the `external_links` of the show in the browser. The host refuses any other address. */
  catalog_open_link: (anilistId: AnilistId, url: string) => invoke<null>('catalog_open_link', { anilistId, url }),
  /** The user's own shows under some words, without asking anybody. */
  catalog_search_own: (text: string) => invoke<OwnResults>('catalog_search_own', { text }),
  /** What AniList has under some words. None when a later search took the place of this one. */
  catalog_search: (text: string) => invoke<SearchResults | null>('catalog_search', { text }),
  /** AniList's entries for a title. */
  catalog_search_metadata: (title: string) => invoke<ShowInfo[]>('catalog_search_metadata', { title }),
  /**
   * One small request to AniList, never to the source, so that the connection event can tell
   * whether it is reached. Rejects when it is not, or when AniList asked to wait.
   */
  catalog_check_connection: () => invoke<null>('catalog_check_connection'),
  /**
   * "Wrong show?": another AniList entry or another source result. Answers with the show to go on with. Rejects with
   * `engine.result_shifted` for another entry when nothing leads to the show any more.
   */
  catalog_rematch: (show: WantedShow, to: Rematch) => invoke<WantedShow>('catalog_rematch', { show, to }),
  /** One page of the catalog. A filter that is left out filters nothing. */
  catalog_discover: (filter: DiscoverQuery) => invoke<DiscoverPage>('catalog_discover', { filter }),
  /** Cached per-episode titles, synopses, and air dates from Kitsu. */
  catalog_episode_metadata: (anilistId: AnilistId) =>
    invoke<EpisodeMetadata[]>('catalog_episode_metadata', { anilistId }),
} satisfies Partial<Record<CommandName, unknown>>;
