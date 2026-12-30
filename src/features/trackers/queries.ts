// SPDX-License-Identifier: GPL-3.0-or-later
import { queryOptions, type QueryClient } from '@tanstack/react-query';
import { commands } from '../../api/commands';
import type { TrackerKind } from '../../api/bindings/TrackerKind';
import { ASKED_ANEW, UNTIL_TOLD } from '../../app/lifetimes';
import { putOffFirstSync, signInOver } from './signInStore';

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

/** What every key about the shows without an entry on a tracker begins with. */
export const MISSING = [...TRACKERS, 'missing'] as const;

export const trackerMissingQuery = (tracker: TrackerKind) =>
  queryOptions({
    queryKey: [...MISSING, tracker],
    queryFn: () => commands.trackers_missing(tracker),
    staleTime: UNTIL_TOLD,
  });

/** How a user can sign in to each tracker. */
export const trackerClientsQuery = queryOptions({
  queryKey: ['trackers_clients'],
  queryFn: () => commands.trackers_clients(),
  staleTime: UNTIL_TOLD,
});

const COMPARE = 'trackers_compare';

/** What the first sync will find. It reads the whole list of the tracker. */
export const trackerCompareQuery = (tracker: TrackerKind) =>
  queryOptions({
    queryKey: [COMPARE, tracker],
    queryFn: () => commands.trackers_compare(tracker),
    staleTime: ASKED_ANEW,
  });

/** An account came or went, and what was put off for the one before does not hold. */
export function accountChanged(client: QueryClient, tracker: TrackerKind): void {
  signInOver(tracker);
  putOffFirstSync(tracker, false);
  client.removeQueries({ queryKey: [COMPARE, tracker] });
  void client.invalidateQueries({ queryKey: TRACKERS });
}
