// SPDX-License-Identifier: GPL-3.0-or-later
// What the host keeps about the user, for `npm run dev:mock`: the lists, the watched marks,
// the history and the recent searches, until the page is reloaded. It keeps to what the
// pages show, not to every rule of the database (docs/07).
import { emit } from '@tauri-apps/api/event';
import type { AnilistId } from '../bindings/AnilistId';
import type { Collection } from '../bindings/Collection';
import type { EditedEntry } from '../bindings/EditedEntry';
import type { CatalogEpisode } from '../bindings/CatalogEpisode';
import type { CatalogShow } from '../bindings/CatalogShow';
import type { ClearScope } from '../bindings/ClearScope';
import type { CatalogRow } from '../bindings/CatalogRow';
import type { EpisodeNumber } from '../bindings/EpisodeNumber';
import type { HistoryItem } from '../bindings/HistoryItem';
import type { HistoryPage } from '../bindings/HistoryPage';
import type { HistoryRange } from '../bindings/HistoryRange';
import type { ImportSummary } from '../bindings/ImportSummary';
import type { LibraryExport } from '../bindings/LibraryExport';
import type { LibraryFilter } from '../bindings/LibraryFilter';
import type { LibraryItem } from '../bindings/LibraryItem';
import type { LibraryList } from '../bindings/LibraryList';
import type { LibraryPatch } from '../bindings/LibraryPatch';
import type { LibraryState } from '../bindings/LibraryState';
import type { LibraryStatus } from '../bindings/LibraryStatus';
import type { Rematch } from '../bindings/Rematch';
import type { RemoveOptions } from '../bindings/RemoveOptions';
import type { RowId } from '../bindings/RowId';
import type { Settings } from '../bindings/Settings';
import type { ShowCard } from '../bindings/ShowCard';
import type { WantedShow } from '../bindings/WantedShow';
import {
  catalogFixture,
  continueFixture,
  episodesFixture,
  homeShowFixture,
  progressFixture,
  rematchFixture,
} from './catalog';
import { cardOf, rowFixture } from './rows';

export const recentSearchesFixture = ['lantern', 'paper harbour'];

/** A show's place on a list, with nothing kept of it beyond what is named. */
export const libraryEntry = (status: LibraryStatus, progress = 0, kept: Partial<LibraryState> = {}): LibraryState => ({
  status,
  progress,
  score: null,
  started_on: null,
  finished_on: null,
  rewatches: 0,
  notes: null,
  private: false,
  hidden_from_status_lists: false,
  priority: 0,
  tags: [],
  collections: [],
  ...kept,
});

/** What a list shows of a show beside its entry. */
type About = Pick<LibraryItem, 'added_at' | 'last_watched_at' | 'next' | 'file_id' | 'started' | 'mode' | 'new'>;

const COLLECTION = 'collection:';
const DAY_S = 24 * 60 * 60;

const about = (added: number, watched: number | null, more: Partial<About> = {}): About => {
  const now = Math.floor(Date.now() / 1000);
  return {
    added_at: now - added * DAY_S,
    last_watched_at: watched === null ? null : now - watched * DAY_S,
    next: null,
    file_id: null,
    started: false,
    mode: watched === null ? null : 'sub',
    new: false,
    ...more,
  };
};

/** The lists as they are at the start. The fifth show is the only one that is planned. */
const listed = (): [AnilistId, LibraryState, About][] => [
  [5, libraryEntry('planning'), about(40, null)],
  [
    31,
    libraryEntry('watching', 7, { score: 80, started_on: '2026-11-02', collections: ['Rainy days'] }),
    about(20, 1, { next: '8', file_id: 3108, started: true, new: true }),
  ],
  [32, libraryEntry('watching', 3), about(35, 4, { next: '4' })],
  [33, libraryEntry('watching', 11, { score: 65 }), about(60, 9)],
  [
    34,
    libraryEntry('completed', 24, {
      score: 90,
      started_on: '2026-08-01',
      finished_on: '2026-09-12',
      rewatches: 1,
      notes: 'Worth a second look.',
      collections: ['Rainy days'],
    }),
    about(150, 100),
  ],
  [35, libraryEntry('completed', 1), about(90, 88)],
  [36, libraryEntry('paused', 5), about(70, 45)],
  [37, libraryEntry('dropped', 2, { score: 30 }), about(80, 75)],
];

/** The size of every list with nothing on it. */
export const noCounts = (): LibraryList['counts'] => ({
  watching: 0,
  planning: 0,
  completed: 0,
  rewatching: 0,
  paused: 0,
  dropped: 0,
});

const HISTORY_ROWS = 1200;

/** Three sittings a day, the newest first: enough for many pages. */
function sittings(): HistoryItem[] {
  const now = new Date();
  const midnight = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime() / 1000;
  const shows = [1, 31, 2, 34, 32];
  const players = ['mpv', 'embedded', 'vlc'];
  return Array.from({ length: HISTORY_ROWS }, (_, at): HistoryItem => {
    const day = Math.floor(at / 3);
    const evening = new Date(now.getFullYear(), now.getMonth(), now.getDate() - day, 21 - (at % 3)).getTime() / 1000;
    // Today's are never ahead of the clock, and never of yesterday.
    const started_at = day === 0 ? Math.max(midnight, Math.floor(now.getTime() / 1000) - 60 * (at + 1)) : evening;
    return {
      id: HISTORY_ROWS - at,
      show: homeShowFixture(shows[day % shows.length]),
      episode: String(1 + ((HISTORY_ROWS - at) % 12)),
      started_at,
      seconds_watched: 60 * (3 + (at % 21)),
      backend: players[day % players.length],
      mode: 'sub',
      // Every fourth is of an episode whose file is gone since, and every third was left midway.
      file_id: at % 4 === 3 ? null : 100 + (at % 12),
      position: at % 3 === 1 ? 600 : 0,
      duration: at % 3 === 1 ? 1440 : null,
      watched: at % 3 !== 1,
    };
  });
}

/** The number trackers show: it goes up over the watched episodes, without a gap. */
function counted(marks: readonly CatalogEpisode[]) {
  const watched = new Set(marks.filter((mark) => mark.watched).map((mark) => mark.episode));
  let progress = 0;
  while (watched.has(String(progress + 1))) progress += 1;
  return progress;
}

/** The card as the marks leave it: on the next episode once its own is watched, gone after the last one. */
function movedOn(card: ShowCard, marks: readonly CatalogEpisode[]): ShowCard[] {
  const watched = new Set(marks.filter((mark) => mark.watched).map((mark) => mark.episode));
  const { next } = card;
  if (!next || !watched.has(next.episode)) return [card];
  const after = episodesFixture.slice(episodesFixture.indexOf(next.episode) + 1);
  const episode = after.find((one) => !watched.has(one));
  return episode === undefined
    ? []
    : [{ ...card, next: { ...next, episode, position: 0, duration: null, new: false } }];
}

/** With null, of many shows at once. */
const changed = (anilist_id: AnilistId | null, finished = false) =>
  void emit('moonreel://library/changed', { anilist_id, finished });

export function libraryMock(settings: () => Settings) {
  const start = listed();
  const entries = new Map(start.map(([id, entry]) => [id, entry]));
  const kept = new Map(start.map(([id, , known]) => [id, known]));
  let history = sittings();
  const marks = new Map<AnilistId, CatalogEpisode[]>([[1, progressFixture]]);
  const hidden = new Set<AnilistId>();
  let searches = recentSearchesFixture;
  let collections = ['Rainy days', 'With the family'];

  const withList = (card: ShowCard): ShowCard => ({
    ...card,
    status: entries.get(card.show.anilist_id)?.status ?? null,
  });

  /** A row of Home, with what the user has done with its shows since the start. */
  const row = (id: RowId): CatalogRow => {
    const found = rowFixture(id);
    const begun = (show: AnilistId) => marks.get(show)?.some((mark) => mark.watched);
    const shows =
      id === 'continue'
        ? found.shows
            .filter(({ show: { anilist_id } }) => {
              const status = entries.get(anilist_id)?.status;
              return !hidden.has(anilist_id) && status !== 'completed' && status !== 'dropped';
            })
            .flatMap((card) => movedOn(card, marks.get(card.show.anilist_id) ?? []))
        : id === 'ready_to_start'
          ? [...entries]
              .filter(([show, entry]) => entry.status === 'planning' && !begun(show))
              .map(([show]) => cardOf(homeShowFixture(show)))
              .filter((card) => card.availability?.has_files)
          : id.startsWith(COLLECTION)
            ? [...entries]
                .filter(([, entry]) => entry.collections.includes(id.slice(COLLECTION.length)))
                .map(([show]) => cardOf(homeShowFixture(show)))
            : found.shows;
    return { ...found, shows: shows.map(withList) };
  };

  /** What the user did with a show goes to the entry it was given. */
  const move = (from: AnilistId, to: AnilistId) => {
    const watched = marks.get(from);
    if (watched) marks.set(to, watched);
    const entry = entries.get(from);
    const known = kept.get(from);
    if (entry) entries.set(to, entry);
    if (known) kept.set(to, known);
    marks.set(from, []);
    entries.delete(from);
    kept.delete(from);
    hidden.add(from);
    changed(from);
    changed(to);
  };

  return {
    catalog_rematch: ({ show, to }: Record<string, unknown>) => {
      const from = show as WantedShow;
      const answer = rematchFixture(from, to as Rematch);
      if ('anilist' in from && 'anilist' in answer && from.anilist !== answer.anilist) {
        if (catalogFixture(from).moves_along) move(from.anilist, answer.anilist);
      }
      return answer;
    },
    catalog_rows: ({ ids }: Record<string, unknown>) => (ids as RowId[]).map(row),
    catalog_show: ({ show }: Record<string, unknown>): CatalogShow => {
      const known = catalogFixture(show as WantedShow);
      const id = known.anilist_id;
      if (id === null) return known;
      return { ...known, library: entries.get(id) ?? null, episodes: marks.get(id) ?? known.episodes };
    },
    library_list: ({ filter }: Record<string, unknown>): LibraryList => {
      const wanted = filter as LibraryFilter;
      const counts = noCounts();
      for (const entry of entries.values()) counts[entry.status] += 1;
      const found = [...entries]
        .filter(([, entry]) =>
          'status' in wanted ? entry.status === wanted.status : entry.collections.includes(wanted.collection),
        )
        .map(([id, entry]) => ({ show: homeShowFixture(id), entry, ...(kept.get(id) ?? about(0, null)) }));
      return { counts, entries: found.sort((one, other) => other.added_at - one.added_at) };
    },
    library_entry: ({ anilistId }: Record<string, unknown>): EditedEntry => {
      const id = anilistId as AnilistId;
      return { show: homeShowFixture(id), entry: entries.get(id) ?? null, advanced_scores: {} };
    },
    library_collections: (): Collection[] =>
      collections.map((name) => ({
        name,
        shows: [...entries.values()].filter((entry) => entry.collections.includes(name)).length,
        on_anilist: false,
      })),
    library_add_collection: ({ name }: Record<string, unknown>) => {
      const made = String(name).trim();
      if (!collections.includes(made)) collections = [...collections, made];
      changed(null);
      return null;
    },
    library_delete_collection: ({ name }: Record<string, unknown>) => {
      collections = collections.filter((one) => one !== name);
      for (const [id, entry] of entries) {
        entries.set(id, { ...entry, collections: entry.collections.filter((one) => one !== name) });
      }
      changed(null);
      return null;
    },
    library_set_entry: ({ anilistId, patch }: Record<string, unknown>) => {
      const id = anilistId as AnilistId;
      const { status, ...rest } = patch as LibraryPatch;
      const known = entries.get(id);
      const listedAs = status ?? known?.status;
      // Only a status makes an entry.
      if (listedAs === undefined) return null;
      const before = known ?? libraryEntry(listedAs, counted(marks.get(id) ?? []));
      const after = { ...before, ...rest, status: listedAs };
      if (known && JSON.stringify(known) === JSON.stringify(after)) return null;
      entries.set(id, after);
      collections = [...new Set([...collections, ...after.collections])];
      if (!known) kept.set(id, about(0, null));
      changed(id);
      return null;
    },
    library_remove: ({ anilistId, options }: Record<string, unknown>) => {
      const id = anilistId as AnilistId;
      entries.delete(id);
      kept.delete(id);
      if ((options as RemoveOptions).forget_progress) marks.set(id, []);
      changed(id);
      return null;
    },
    library_set_statuses: ({ anilistIds, status }: Record<string, unknown>) => {
      for (const id of anilistIds as AnilistId[]) {
        const known = entries.get(id);
        if (known) entries.set(id, { ...known, status: status as LibraryStatus });
      }
      changed(null);
      return null;
    },
    library_remove_many: ({ anilistIds }: Record<string, unknown>) => {
      for (const id of anilistIds as AnilistId[]) {
        entries.delete(id);
        kept.delete(id);
      }
      changed(null);
      return null;
    },
    progress_set: ({ anilistId, episodes, watched }: Record<string, unknown>) => {
      const id = anilistId as AnilistId;
      const named = episodes as EpisodeNumber[];
      const others = (marks.get(id) ?? []).filter((mark) => !named.includes(mark.episode));
      const added = watched
        ? named.map((episode) => ({ episode, position: 0, duration: null, watched: true, resume_at: null }))
        : [];
      marks.set(id, [...added, ...others]);
      const entry = entries.get(id);
      // The lists of the mock begin with a count and without the marks it was made of.
      const next = String((entry?.progress ?? 0) + 1);
      const progress = watched && named.includes(next) ? Number(next) : counted([...added, ...others]);
      if (entry) entries.set(id, { ...entry, progress });
      else if (watched && settings()['library.auto_add']) {
        entries.set(id, libraryEntry('watching', progress));
        kept.set(id, about(0, 0));
      }
      const total = homeShowFixture(id).info?.episodes_total;
      changed(id, Boolean(watched) && progress === total && entry?.status !== 'completed');
      return null;
    },
    library_export: (): LibraryExport => ({
      file: '/home/user/Documents/moonreel-library-2026-12-26.json',
      shows: entries.size,
      history: history.length,
    }),
    library_import: (): ImportSummary => {
      changed(null);
      return { added: 2, updated: 1, episodes: 14, history: 30, hidden: 0 };
    },
    history_record_search: ({ query }: Record<string, unknown>) => {
      const made = String(query);
      if (settings()['search.remember']) searches = [made, ...searches.filter((one) => one !== made)];
      return null;
    },
    history_recent_searches: () => searches,
    history_forget_search: ({ query }: Record<string, unknown>) => {
      searches = searches.filter((one) => one !== query);
      return null;
    },
    history_list: ({ range }: Record<string, unknown>): HistoryPage => {
      const { before, limit } = range as HistoryRange;
      const older = before
        ? history.filter(
            (row) => row.started_at < before.started_at || (row.started_at === before.started_at && row.id < before.id),
          )
        : history;
      const items = older.slice(0, limit);
      const last = items.at(-1);
      return { items, next: older.length > limit && last ? { started_at: last.started_at, id: last.id } : null };
    },
    history_remove: ({ id }: Record<string, unknown>) => {
      const removed = history.find((row) => row.id === id);
      history = history.filter((row) => row !== removed);
      if (removed) changed(removed.show.anilist_id);
      return null;
    },
    history_clear: ({ scope }: Record<string, unknown>) => {
      const what = scope as ClearScope;
      if (what === 'searches' || what === 'all') searches = [];
      if (what !== 'searches') {
        history = [];
        changed(null);
      }
      if (what === 'progress' || what === 'all') {
        for (const id of marks.keys()) marks.set(id, []);
        for (const { show } of continueFixture()) hidden.add(show.anilist_id);
        for (const [id, known] of kept) kept.set(id, { ...known, last_watched_at: null, started: false, new: false });
      }
      return null;
    },
    history_hide_continue: ({ anilistId }: Record<string, unknown>) => {
      hidden.add(anilistId as AnilistId);
      changed(anilistId as AnilistId);
      return null;
    },
    // A browser tab opens no other on its own.
    app_open_external: ({ url }: Record<string, unknown>) => {
      console.info(`app_open_external: ${String(url)}`);
      return null;
    },
  };
}
