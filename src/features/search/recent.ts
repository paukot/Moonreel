// SPDX-License-Identifier: GPL-3.0-or-later
// What was searched before, the newest first. The host keeps it.
import { queryOptions } from '@tanstack/react-query';
import { commands } from '../../api/commands';

export const recentSearchesQuery = queryOptions({
  queryKey: ['history_recent_searches'],
  queryFn: commands.history_recent_searches,
});

/** The address of the search for a title. */
export const searchFor = (query: string) => ({ pathname: '/search', search: `?${new URLSearchParams({ q: query })}` });
