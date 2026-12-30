// SPDX-License-Identifier: GPL-3.0-or-later
import { queryOptions, type QueryKey, useMutation, useQueryClient } from '@tanstack/react-query';
import { createContext, use } from 'react';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { DiscoverPage } from '../../api/bindings/DiscoverPage';
import type { DiscoverQuery } from '../../api/bindings/DiscoverQuery';
import type { LocalShowSummary } from '../../api/bindings/LocalShowSummary';
import type { WantedShow } from '../../api/bindings/WantedShow';
import { commands } from '../../api/commands';
import { ASKED_ANEW, UNTIL_TOLD } from '../../app/lifetimes';

export const localKeys = {
  roots: ['local_roots_list'] as const,
  availability: ['local_availability'] as const,
  shows: ['local_shows'] as const,
  unmatched: ['local_unmatched_list'] as const,
  showFiles: (id: AnilistId) => ['local_show_files', id] as const,
  showGroups: (id: AnilistId) => ['local_show_groups', id] as const,
  discover: (filter: DiscoverQuery) => ['catalog_discover', filter] as const,
};

/** Whether a query reads the folders of the library, by the name of its command. */
export const isLocal = ({ queryKey: [command] }: { queryKey: QueryKey }) => String(command).startsWith('local_');

export const localRootsQuery = queryOptions({
  queryKey: localKeys.roots,
  queryFn: () => commands.local_roots_list(),
  staleTime: UNTIL_TOLD,
});

export const localAvailabilityQuery = queryOptions({
  queryKey: localKeys.availability,
  queryFn: () => commands.local_availability(),
  staleTime: UNTIL_TOLD,
});

/** The shows of My Library. */
export const localShowsQuery = queryOptions({
  queryKey: localKeys.shows,
  queryFn: () => commands.local_shows(),
  staleTime: UNTIL_TOLD,
});

export const localUnmatchedQuery = queryOptions({
  queryKey: localKeys.unmatched,
  queryFn: () => commands.local_unmatched_list(),
  staleTime: UNTIL_TOLD,
});

export const localShowFilesQuery = (id: AnilistId) =>
  queryOptions({
    queryKey: localKeys.showFiles(id),
    queryFn: () => commands.local_show_files(id),
    staleTime: UNTIL_TOLD,
  });

/** The files of a show page: those matched to an ID, or those of a folder without a match. */
export const showFilesQuery = (show: WantedShow) =>
  queryOptions({
    queryKey: 'local' in show ? (['local_group_files', show.local] as const) : localKeys.showFiles(show.anilist),
    queryFn: () => ('local' in show ? commands.local_group_files(show.local) : commands.local_show_files(show.anilist)),
    staleTime: UNTIL_TOLD,
  });

export function usePurgeMissingFiles() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => commands.local_purge_missing(),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: localKeys.availability });
      void client.invalidateQueries({ queryKey: localKeys.shows });
      void client.invalidateQueries({ queryKey: localKeys.unmatched });
      void client.invalidateQueries({ queryKey: localKeys.roots });
    },
  });
}

/** What AniList says of the shows on a page, which is all that the screens show yet. */
const infosOf = ({ shows, ...page }: DiscoverPage) => ({
  ...page,
  shows: shows.flatMap(({ show }) => show.info ?? []),
});

export const discoverQuery = (filter: DiscoverQuery) =>
  queryOptions({
    queryKey: localKeys.discover(filter),
    queryFn: () => commands.catalog_discover(filter),
    select: infosOf,
    staleTime: ASKED_ANEW,
  });

/** One map for the whole app, filled by `LocalAvailability`. */
export const AvailabilityMap = createContext<ReadonlyMap<number, LocalShowSummary>>(new Map());

/** Fast lookup map of `anilist_id -> LocalShowSummary` for rendering On Disk badges anywhere. */
export const useLocalAvailabilityMap = () => use(AvailabilityMap);

export function useScanLocalLibrary() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => commands.local_scan(),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: localKeys.availability });
      void client.invalidateQueries({ queryKey: localKeys.shows });
      void client.invalidateQueries({ queryKey: localKeys.unmatched });
      void client.invalidateQueries({ queryKey: localKeys.roots });
    },
  });
}

export function useAddLibraryRoot() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => commands.local_root_add(),
    onSuccess: (added) => {
      if (added) {
        void client.invalidateQueries({ queryKey: localKeys.roots });
      }
    },
  });
}

export function useRemoveLibraryRoot() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (rootId: number) => commands.local_root_remove(rootId),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: localKeys.roots });
      void client.invalidateQueries({ queryKey: localKeys.availability });
      void client.invalidateQueries({ queryKey: localKeys.shows });
      void client.invalidateQueries({ queryKey: localKeys.unmatched });
    },
  });
}

export function useSetLibraryRootEnabled() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ rootId, enabled }: { rootId: number; enabled: boolean }) =>
      commands.local_root_set_enabled(rootId, enabled),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: localKeys.roots });
      void client.invalidateQueries({ queryKey: localKeys.availability });
      void client.invalidateQueries({ queryKey: localKeys.shows });
      void client.invalidateQueries({ queryKey: localKeys.unmatched });
    },
  });
}

export function useMatchLocalGroup() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ groupId, anilistId }: { groupId: number; anilistId: AnilistId | null }) =>
      commands.local_group_match(groupId, anilistId),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: localKeys.availability });
      void client.invalidateQueries({ queryKey: localKeys.shows });
      void client.invalidateQueries({ queryKey: localKeys.unmatched });
      void client.invalidateQueries({ queryKey: ['catalog_show'] });
      void client.invalidateQueries({ queryKey: ['local_show_files'] });
      void client.invalidateQueries({ queryKey: ['local_show_groups'] });
    },
  });
}
