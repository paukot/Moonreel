// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import type { HomeShow } from '../bindings/HomeShow';
import type { ListComparison } from '../bindings/ListComparison';
import type { LoginStart } from '../bindings/LoginStart';
import type { SyncConflictRow } from '../bindings/SyncConflictRow';
import type { SyncReport } from '../bindings/SyncReport';
import type { SyncStep } from '../bindings/SyncStep';
import type { TrackerAccount } from '../bindings/TrackerAccount';
import type { TrackerClient } from '../bindings/TrackerClient';
import type { TrackerKind } from '../bindings/TrackerKind';
import type { TrackerQueue } from '../bindings/TrackerQueue';

const unixNow = () => Math.floor(Date.now() / 1000);

/** An account that has just signed in: its first sync is still to come. */
export const accountFixture = (tracker: TrackerKind): TrackerAccount => ({
  tracker,
  username: tracker === 'anilist' ? 'LanternWatcher' : 'HarbourViewer',
  user_id: tracker === 'anilist' ? '1001' : '2002',
  client_id: null,
  status: 'connected',
  last_synced_at: null,
  score_format: tracker === 'anilist' ? 'ten_decimal' : 'ten',
  signed_in_until: null,
  created_at: unixNow(),
});

export const queueFixture = (tracker: TrackerKind): TrackerQueue => ({
  tracker,
  running: false,
  error: null,
  waiting: 0,
  failed: [],
});

export const comparisonFixture: ListComparison = {
  only_here: 14,
  only_there: 212,
  equal: 86,
  different: 9,
  unmatched: 0,
};

export interface TrackersScene {
  /** Whether Moonreel is registered with the trackers itself. */
  builtIn?: boolean;
  comparison?: ListComparison;
  accounts?: TrackerAccount[];
  queues?: TrackerQueue[];
  conflicts?: SyncConflictRow[];
  /** The shows without an entry on a tracker. */
  missing?: Partial<Record<TrackerKind, HomeShow[]>>;
}

const tell = (tracker: TrackerKind, step: SyncStep) => void emit('moonreel://trackers/sync', { tracker, step });

export function trackersMock(scene: TrackersScene = {}) {
  const { builtIn = true, comparison = comparisonFixture, missing = {} } = scene;
  let { accounts = [], queues = [], conflicts = [] } = scene;

  return {
    trackers_status: (): TrackerAccount[] => accounts,
    trackers_queue: (): TrackerQueue[] =>
      accounts.map(({ tracker }) => queues.find((one) => one.tracker === tracker) ?? queueFixture(tracker)),
    trackers_clients: (): TrackerClient[] => [
      { tracker: 'anilist', built_in: builtIn, redirects: ['moonreel://auth/anilist'] },
      { tracker: 'mal', built_in: builtIn, redirects: ['http://127.0.0.1:24873/callback', 'moonreel://auth/mal'] },
    ],
    trackers_begin_login: ({ tracker }: Record<string, unknown>): LoginStart =>
      tracker === 'anilist'
        ? {
            tracker: 'anilist',
            authorize_url: 'https://anilist.co/api/v2/oauth/authorize?client_id=1&response_type=token&state=mock',
            paste_url: 'https://anilist.co/api/v2/oauth/authorize?client_id=2&response_type=token',
          }
        : {
            tracker: 'mal',
            authorize_url: 'https://myanimelist.net/v1/oauth2/authorize?response_type=code&client_id=1&state=mock',
            paste_url: null,
          },
    trackers_finish_login: ({ tracker }: Record<string, unknown>): TrackerAccount => {
      const created = accountFixture(tracker as TrackerKind);
      accounts = [...accounts.filter((a) => a.tracker !== created.tracker), created];
      return created;
    },
    trackers_compare: (): ListComparison => comparison,
    trackers_missing: ({ tracker }: Record<string, unknown>): HomeShow[] => missing[tracker as TrackerKind] ?? [],
    trackers_disconnect: ({ tracker }: Record<string, unknown>) => {
      const kind = tracker as TrackerKind;
      accounts = accounts.filter((a) => a.tracker !== kind);
      queues = queues.filter((one) => one.tracker !== kind);
      conflicts = conflicts.filter((c) => c.tracker !== kind);
      return null;
    },
    trackers_sync_now: ({ tracker }: Record<string, unknown>): SyncReport => {
      const kind = tracker as TrackerKind;
      accounts = accounts.map((a) => (a.tracker === kind ? { ...a, last_synced_at: unixNow() } : a));
      queues = queues.filter((one) => one.tracker !== kind);
      const report = { tracker: kind, pulled: 2, pushed: 1, merged: 0, conflicts: 0, unmatched: 0 };
      tell(kind, { kind: 'started' });
      tell(kind, { kind: 'finished', report, error: null });
      return report;
    },
    trackers_retry: ({ tracker }: Record<string, unknown>) => {
      const kind = tracker as TrackerKind;
      queues = queues.filter((one) => one.tracker !== kind);
      tell(kind, { kind: 'queue' });
      return null;
    },
    trackers_conflicts_list: (): SyncConflictRow[] => conflicts,
    trackers_conflict_resolve: ({ conflictId }: Record<string, unknown>) => {
      conflicts = conflicts.filter((c) => c.id !== Number(conflictId));
      return null;
    },
  };
}
