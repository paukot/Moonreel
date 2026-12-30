// SPDX-License-Identifier: GPL-3.0-or-later
// A show as the page names it: its key, its address and its queries.
import { queryOptions } from '@tanstack/react-query';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { LocalId } from '../../api/bindings/LocalId';
import type { WantedShow } from '../../api/bindings/WantedShow';
import { commands } from '../../api/commands';
import { EPISODE_TITLES } from '../../app/lifetimes';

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
    staleTime: EPISODE_TITLES,
  });
