// SPDX-License-Identifier: GPL-3.0-or-later
// What Home reads. The two halves are queries of their own, so that AniList being away takes
// nothing from what is on this computer.
import { queryOptions, useQuery } from '@tanstack/react-query';
import { create } from 'zustand';
import { commands } from '../../api/commands';
import { useCatalogRefresh } from '../catalog/useCatalogRefresh';

export const homeLocalQuery = queryOptions({
  queryKey: ['catalog_home', 'local'],
  queryFn: () => commands.catalog_home('local'),
});

export const homeListingsQuery = queryOptions({
  queryKey: ['catalog_home', 'listings'],
  queryFn: () => commands.catalog_home('listings'),
});

/**
 * The trending and season lists as they are cached, with AniList asked beside them when they are
 * old. `asking` while something may still come for a list that is empty.
 */
export function useListings() {
  const listings = useQuery(homeListingsQuery);
  const data = listings.data;
  const due = !!data && (data.season.stale || data.trending.stale);
  const refresh = useCatalogRefresh({
    id: 'home',
    due,
    ask: () => commands.catalog_home('listings', true),
    // Both halves: what a list says of a show is also on the cards of what is on this computer.
    cached: ['catalog_home'],
  });
  const failed = refresh.failed ?? (data ? null : listings.error);
  return {
    data,
    failed,
    asking: listings.isPending || (due && !refresh.isFetchedAfterMount),
    retrying: refresh.isFetching || listings.isFetching,
    retry: () => void (data ? refresh.refetch() : listings.refetch()),
  };
}

/** The day the season rail is filtered by, a `Date.getDay` number as text, or `all`. */
export const useHomeStore = create<{ day: string }>(() => ({ day: 'all' }));
