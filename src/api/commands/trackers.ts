// SPDX-License-Identifier: GPL-3.0-or-later
import type { ConflictChoice } from '../bindings/ConflictChoice';
import type { HomeShow } from '../bindings/HomeShow';
import type { ListComparison } from '../bindings/ListComparison';
import type { LoginStart } from '../bindings/LoginStart';
import type { SyncConflictRow } from '../bindings/SyncConflictRow';
import type { SyncReport } from '../bindings/SyncReport';
import type { TrackerAccount } from '../bindings/TrackerAccount';
import type { TrackerClient } from '../bindings/TrackerClient';
import type { TrackerKind } from '../bindings/TrackerKind';
import type { TrackerQueue } from '../bindings/TrackerQueue';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const trackersCommands = {
  trackers_status: () => invoke<TrackerAccount[]>('trackers_status'),
  trackers_queue: () => invoke<TrackerQueue[]>('trackers_queue'),
  trackers_clients: () => invoke<TrackerClient[]>('trackers_clients'),
  trackers_begin_login: (tracker: TrackerKind) => invoke<LoginStart>('trackers_begin_login', { tracker }),
  trackers_finish_login: (tracker: TrackerKind, pasted: string) =>
    invoke<TrackerAccount>('trackers_finish_login', { tracker, pasted }),
  trackers_compare: (tracker: TrackerKind) => invoke<ListComparison>('trackers_compare', { tracker }),
  /** The shows of the lists that have no entry on this tracker. */
  trackers_missing: (tracker: TrackerKind) => invoke<HomeShow[]>('trackers_missing', { tracker }),
  trackers_disconnect: (tracker: TrackerKind) => invoke<null>('trackers_disconnect', { tracker }),
  trackers_sync_now: (tracker: TrackerKind) => invoke<SyncReport>('trackers_sync_now', { tracker }),
  trackers_retry: (tracker: TrackerKind) => invoke<null>('trackers_retry', { tracker }),
  trackers_conflicts_list: () => invoke<SyncConflictRow[]>('trackers_conflicts_list'),
  trackers_conflict_resolve: (conflictId: number, choice: ConflictChoice) =>
    invoke<null>('trackers_conflict_resolve', { conflictId, choice }),
} satisfies Partial<Record<CommandName, unknown>>;
