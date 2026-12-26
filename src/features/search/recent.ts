// SPDX-License-Identifier: GPL-3.0-or-later
// What was searched before, the newest first. The host keeps it.
import { queryOptions, useQueryClient } from '@tanstack/react-query';
import { commands } from '../../api/commands';

export const recentSearchesQuery = queryOptions({
  queryKey: ['history_recent_searches'],
  queryFn: commands.history_recent_searches,
});

/** Keeps a search the user has just made in the field, or picked from the recent ones. */
export function useKeepSearch() {
  const client = useQueryClient();
  return (query: string) => {
    if (!query) return;
    void commands
      .history_record_search(query)
      .then(() => client.invalidateQueries({ queryKey: recentSearchesQuery.queryKey }))
      // The search is made either way.
      .catch(() => {});
  };
}

/** The address of the search for a title. */
export const searchFor = (query: string) => ({ pathname: '/search', search: `?${new URLSearchParams({ q: query })}` });
