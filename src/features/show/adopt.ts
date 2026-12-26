// SPDX-License-Identifier: GPL-3.0-or-later
// A show without an AniList ID that gets one: what the page holds of it moves to the new
// name, so that the page goes on as it was.
import type { QueryClient } from '@tanstack/react-query';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { WantedShow } from '../../api/bindings/WantedShow';
import type { EngineStatus } from '../../api/bindings/EngineStatus';
import type { LocalId } from '../../api/bindings/LocalId';
import { usePlayerStore } from '../player/store';
import { catalogQuery, episodesKey, showKey } from './show';
import { useShowStore } from './store';

/**
 * A show that was given another AniList ID: the player and the page's choices follow it, and
 * what is held of the new one is from before its rows moved there.
 */
export function moveShow(client: QueryClient, from: WantedShow, to: WantedShow): void {
  // Reset and not removed: the player may have led to the new page before the answer came,
  // and a query that is removed under a page leaves it waiting for ever.
  void client.resetQueries({ queryKey: ['engine_episodes', showKey(to)] });
  void client.resetQueries({ queryKey: ['catalog_show', showKey(to)] });
  useShowStore.getState().rename(showKey(from), showKey(to));
  usePlayerStore.setState(({ asked }) => ({
    asked:
      asked && showKey(asked.wish.show) === showKey(from) ? { ...asked, wish: { ...asked.wish, show: to } } : asked,
  }));
}

export function adoptShow(client: QueryClient, localId: LocalId, anilistId: AnilistId): void {
  const from = { local: localId };
  const to = { anilist: anilistId };
  const scope = client.getQueryData<EngineStatus>(['engine_status'])?.mode_scope;
  for (const version of ['sub', 'dub'] as const) {
    const list = client.getQueryData(episodesKey(from, version, scope));
    if (list) client.setQueryData(episodesKey(to, version, scope), list);
  }
  const catalog = client.getQueryData(catalogQuery(from).queryKey);
  if (catalog) client.setQueryData(catalogQuery(to).queryKey, catalog);
  useShowStore.getState().rename(showKey(from), showKey(to));
  usePlayerStore.setState(({ named, asked }) => ({
    // The show page follows this to the new address.
    named: { ...named, [localId]: anilistId },
    // The player bar plays what was asked again, and by now the local ID is gone.
    asked:
      asked && 'local' in asked.wish.show && asked.wish.show.local === localId
        ? { ...asked, wish: { ...asked.wish, show: to } }
        : asked,
  }));
}
