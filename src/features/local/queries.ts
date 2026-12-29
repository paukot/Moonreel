// SPDX-License-Identifier: GPL-3.0-or-later
import { queryOptions, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useMemo } from 'react';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { DiscoverQuery } from '../../api/bindings/DiscoverQuery';
import type { LocalShowSummary } from '../../api/bindings/LocalShowSummary';
import { commands } from '../../api/commands';

export const localKeys = {
  roots: ['local_roots_list'] as const,
  availability: ['local_availability'] as const,
  unmatched: ['local_unmatched_list'] as const,
  showFiles: (id: AnilistId) => ['local_show_files', id] as const,
  showGroups: (id: AnilistId) => ['local_show_groups', id] as const,
  discover: (filter: DiscoverQuery) => ['catalog_discover', filter] as const,
};

export const localRootsQuery = queryOptions({
  queryKey: localKeys.roots,
  queryFn: () => commands.local_roots_list(),
  staleTime: 30_000,
});

export const localAvailabilityQuery = queryOptions({
  queryKey: localKeys.availability,
  queryFn: () => commands.local_availability(),
  staleTime: 30_000,
});

export const localUnmatchedQuery = queryOptions({
  queryKey: localKeys.unmatched,
  queryFn: () => commands.local_unmatched_list(),
  staleTime: 30_000,
});

export const localShowFilesQuery = (id: AnilistId) =>
  queryOptions({
    queryKey: localKeys.showFiles(id),
    queryFn: () => commands.local_show_files(id),
    staleTime: 30_000,
  });

export const localShowGroupsQuery = (id: AnilistId) =>
  queryOptions({
    queryKey: localKeys.showGroups(id),
    queryFn: () => commands.local_show_groups(id),
    staleTime: 30_000,
  });

export function usePurgeMissingFiles() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => commands.local_purge_missing(),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: localKeys.availability });
      void client.invalidateQueries({ queryKey: localKeys.unmatched });
    },
  });
}

export const discoverQuery = (filter: DiscoverQuery) =>
  queryOptions({
    queryKey: localKeys.discover(filter),
    queryFn: () => commands.catalog_discover(filter),
    staleTime: 60_000,
  });

/** Fast lookup map of `anilist_id -> LocalShowSummary` for rendering On Disk badges anywhere. */
export function useLocalAvailabilityMap(): ReadonlyMap<number, LocalShowSummary> {
  const { data } = useQuery(localAvailabilityQuery);
  return useMemo(() => {
    const map = new Map<number, LocalShowSummary>();
    if (data) {
      for (const entry of data) map.set(entry.anilist_id, entry);
    }
    return map;
  }, [data]);
}

export function useScanLocalLibrary() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => commands.local_scan(),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: localKeys.availability });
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
      void client.invalidateQueries({ queryKey: localKeys.unmatched });
    },
  });
}
