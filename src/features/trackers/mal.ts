// SPDX-License-Identifier: GPL-3.0-or-later
// What a MyAnimeList account adds beside the list (docs/08, The MyAnimeList account). None of it
// is asked for without one.
import { queryOptions, useQuery } from '@tanstack/react-query';
import type { AnilistId } from '../../api/bindings/AnilistId';
import { commands } from '../../api/commands';
import { KEPT_PAGES } from '../../app/lifetimes';
import { MAL_PROFILE, MAL_SHOW, trackerAccountsQuery } from './queries';

export const useMalAccount = () => useQuery(trackerAccountsQuery).data?.find(({ tracker }) => tracker === 'mal');

/** The host keeps the answer for an hour. */
export const malProfileQuery = queryOptions({
  queryKey: MAL_PROFILE,
  queryFn: () => commands.trackers_mal_profile(),
  staleTime: KEPT_PAGES,
});

/** What the users of MyAnimeList think of a show. The host keeps it for a week. */
export function useMalNumbers(show: AnilistId) {
  const account = useMalAccount();
  return useQuery({
    queryKey: [...MAL_SHOW, show],
    queryFn: () => commands.trackers_mal_show(show),
    staleTime: KEPT_PAGES,
    enabled: account !== undefined,
  }).data;
}
