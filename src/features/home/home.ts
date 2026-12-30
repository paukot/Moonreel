// SPDX-License-Identifier: GPL-3.0-or-later
// The two lists of AniList that Browse and the schedule show whole.
import { queryOptions, useQuery } from '@tanstack/react-query';
import { commands } from '../../api/commands';
import { untilListsAreOld } from '../../app/lifetimes';
import { useHeldError } from '../../components/useHeldError';
import { useCatalogRefresh } from '../catalog/useCatalogRefresh';

export const homeListingsQuery = queryOptions({
  queryKey: ['catalog_home'],
  queryFn: () => commands.catalog_home(),
  staleTime: untilListsAreOld,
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
    ask: () => commands.catalog_home(true),
    cached: homeListingsQuery.queryKey,
  });
  const held = useHeldError(listings);
  const failed = refresh.failed ?? (data ? null : held);
  return {
    data,
    failed,
    asking: listings.isPending || (due && !refresh.isFetchedAfterMount),
    retrying: refresh.isFetching || listings.isFetching,
    retry: () => void (data ? refresh.refetch() : listings.refetch()),
  };
}
