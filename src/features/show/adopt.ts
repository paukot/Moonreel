// SPDX-License-Identifier: GPL-3.0-or-later
// A show without an AniList ID that gets one: what the page holds of it moves to the new
// name, so that the page goes on as it was.
import type { QueryClient } from '@tanstack/react-query';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { EngineStatus } from '../../api/bindings/EngineStatus';
import type { LocalId } from '../../api/bindings/LocalId';
import { usePlayerStore } from '../player/store';
import { catalogQuery, episodesKey, showKey } from './show';
import { useShowStore } from './store';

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
  const mode = useShowStore.getState().modes[showKey(from)];
  if (mode) useShowStore.getState().setMode(showKey(to), mode);
  // The show page follows this to the new address.
  usePlayerStore.setState(({ named }) => ({ named: { ...named, [localId]: anilistId } }));
}
