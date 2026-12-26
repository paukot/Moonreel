// SPDX-License-Identifier: GPL-3.0-or-later
// What the host keeps about the user, for `npm run dev:mock`: the lists, the watched marks
// and the recent searches, until the page is reloaded. It keeps to what the pages show, not
// to every rule of the database (docs/07).
import { emit } from '@tauri-apps/api/event';
import type { AnilistId } from '../bindings/AnilistId';
import type { CatalogEpisode } from '../bindings/CatalogEpisode';
import type { CatalogShow } from '../bindings/CatalogShow';
import type { ContinueCard } from '../bindings/ContinueCard';
import type { EpisodeNumber } from '../bindings/EpisodeNumber';
import type { HomeLocal } from '../bindings/HomeLocal';
import type { LibraryPatch } from '../bindings/LibraryPatch';
import type { LibraryState } from '../bindings/LibraryState';
import type { Rematch } from '../bindings/Rematch';
import type { RemoveOptions } from '../bindings/RemoveOptions';
import type { Settings } from '../bindings/Settings';
import type { WantedShow } from '../bindings/WantedShow';
import {
  catalogFixture,
  continueFixture,
  homeShowFixture,
  listingsFixture,
  progressFixture,
  rematchFixture,
} from './catalog';
import { episodesFixture } from './engine';

export const recentSearchesFixture = ['lantern', 'paper harbour'];

/** The number trackers show: it goes up over the watched episodes, without a gap. */
function counted(marks: readonly CatalogEpisode[]) {
  const watched = new Set(marks.filter((mark) => mark.watched).map((mark) => mark.episode));
  let progress = 0;
  while (watched.has(String(progress + 1))) progress += 1;
  return progress;
}

/** The card as the marks leave it: on the next episode once its own is watched, gone after the last one. */
function movedOn(card: ContinueCard, marks: readonly CatalogEpisode[]): ContinueCard[] {
  const watched = new Set(marks.filter((mark) => mark.watched).map((mark) => mark.episode));
  if (card.episode === null || !watched.has(card.episode)) return [card];
  const after = episodesFixture.slice(episodesFixture.indexOf(card.episode) + 1);
  const next = after.find((episode) => !watched.has(episode));
  return next === undefined ? [] : [{ ...card, episode: next, position: 0, duration: null, new: false }];
}

const changed = (anilist_id: AnilistId) => void emit('moonreel://library/changed', { anilist_id });

export function libraryMock(settings: () => Settings) {
  const entries = new Map<AnilistId, LibraryState>([[5, { status: 'planning', progress: 0 }]]);
  const marks = new Map<AnilistId, CatalogEpisode[]>([[1, progressFixture]]);
  const hidden = new Set<AnilistId>();
  let searches = recentSearchesFixture;

  const home = (): HomeLocal => ({
    continue_watching: continueFixture()
      .filter(({ show: { anilist_id } }) => {
        const status = entries.get(anilist_id)?.status;
        return !hidden.has(anilist_id) && status !== 'completed' && status !== 'dropped';
      })
      .flatMap((card) => movedOn(card, marks.get(card.show.anilist_id) ?? [])),
    planned: [...entries]
      .filter(([id, entry]) => entry.status === 'planning' && !marks.get(id)?.some((mark) => mark.watched))
      .map(([id]) => homeShowFixture(id)),
  });

  /** What the user did with a show goes to the entry it was given. */
  const move = (from: AnilistId, to: AnilistId) => {
    const watched = marks.get(from);
    if (watched) marks.set(to, watched);
    const entry = entries.get(from);
    if (entry) entries.set(to, entry);
    marks.set(from, []);
    entries.delete(from);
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
    catalog_home: ({ part }: Record<string, unknown>) => (part === 'local' ? home() : listingsFixture()),
    catalog_show: ({ show }: Record<string, unknown>): CatalogShow => {
      const known = catalogFixture(show as WantedShow);
      const id = known.anilist_id;
      if (id === null) return known;
      return { ...known, library: entries.get(id) ?? null, episodes: marks.get(id) ?? known.episodes };
    },
    library_set_entry: ({ anilistId, patch }: Record<string, unknown>) => {
      const id = anilistId as AnilistId;
      const progress = entries.get(id)?.progress ?? counted(marks.get(id) ?? []);
      entries.set(id, { status: (patch as LibraryPatch).status, progress });
      changed(id);
      return null;
    },
    library_remove: ({ anilistId, options }: Record<string, unknown>) => {
      const id = anilistId as AnilistId;
      entries.delete(id);
      if ((options as RemoveOptions).forget_progress) marks.set(id, []);
      changed(id);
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
      const progress = counted([...added, ...others]);
      const entry = entries.get(id);
      if (entry) entries.set(id, { ...entry, progress });
      else if (watched && settings()['library.auto_add']) entries.set(id, { status: 'watching', progress });
      changed(id);
      return null;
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
    history_clear: () => {
      searches = [];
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
