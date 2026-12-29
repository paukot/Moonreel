// SPDX-License-Identifier: GPL-3.0-or-later
// A show as the page names it: its key, its address and its queries.
import { queryOptions } from '@tanstack/react-query';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { LocalId } from '../../api/bindings/LocalId';
import type { Mode } from '../../api/bindings/Mode';
import type { ModeScope } from '../../api/bindings/ModeScope';
import type { WantedShow } from '../../api/bindings/WantedShow';
import { commands } from '../../api/commands';

/** The AniList ID where there is one, else Moonreel's own. Null for a result that has neither. */
export function wantedShow(anilist: AnilistId | null, local: LocalId | null): WantedShow | null {
  if (anilist !== null) return { anilist };
  return local === null ? null : { local };
}

export const showKey = (show: WantedShow) => ('anilist' in show ? `anilist-${show.anilist}` : `local-${show.local}`);

export const showPath = (show: WantedShow) =>
  'anilist' in show ? `/show/${show.anilist}` : `/show/local/${show.local}`;

export const catalogQuery = (show: WantedShow) =>
  queryOptions({ queryKey: ['catalog_show', showKey(show)], queryFn: () => commands.catalog_show(show) });

export const episodeMetadataQuery = (anilistId: AnilistId) =>
  queryOptions({
    queryKey: ['catalog_episode_metadata', anilistId],
    queryFn: () => commands.catalog_episode_metadata(anilistId),
    staleTime: 1000 * 60 * 30,
  });

/** Where the pack lists the same episodes for both versions, one list serves both. */
export const episodesKey = (show: WantedShow, mode: Mode, scope: ModeScope | undefined) => [
  'engine_episodes',
  showKey(show),
  scope === 'all' ? mode : 'any',
];
