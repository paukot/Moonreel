// SPDX-License-Identifier: GPL-3.0-or-later
import { queryOptions } from '@tanstack/react-query';
import { commands } from '../../api/commands';
import { UNTIL_TOLD } from '../../app/lifetimes';

/** What every key about the trackers begins with. */
export const TRACKERS = ['trackers'] as const;

export const trackerAccountsQuery = queryOptions({
  queryKey: [...TRACKERS, 'status'],
  queryFn: () => commands.trackers_status(),
  staleTime: UNTIL_TOLD,
});

/** What each connected tracker is doing, and what it has still to be told. */
export const trackerQueueQuery = queryOptions({
  queryKey: [...TRACKERS, 'queue'],
  queryFn: () => commands.trackers_queue(),
  staleTime: UNTIL_TOLD,
});

export const trackerConflictsQuery = queryOptions({
  queryKey: [...TRACKERS, 'conflicts'],
  queryFn: () => commands.trackers_conflicts_list(),
  staleTime: UNTIL_TOLD,
});
