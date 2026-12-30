// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import type { LoginStart } from '../bindings/LoginStart';
import type { SyncConflictRow } from '../bindings/SyncConflictRow';
import type { SyncReport } from '../bindings/SyncReport';
import type { SyncStep } from '../bindings/SyncStep';
import type { TrackerAccount } from '../bindings/TrackerAccount';
import type { TrackerKind } from '../bindings/TrackerKind';
import type { TrackerQueue } from '../bindings/TrackerQueue';

const unixNow = () => Math.floor(Date.now() / 1000);

export const accountFixture = (tracker: TrackerKind): TrackerAccount => ({
  tracker,
  username: tracker === 'anilist' ? 'LanternWatcher' : 'HarbourViewer',
  user_id: tracker === 'anilist' ? '1001' : '2002',
  client_id: null,
  status: 'connected',
  last_synced_at: null,
  created_at: unixNow(),
});

export const queueFixture = (tracker: TrackerKind): TrackerQueue => ({
  tracker,
  running: false,
  error: null,
  waiting: 0,
  failed: [],
});

export interface TrackersScene {
  accounts?: TrackerAccount[];
  queues?: TrackerQueue[];
  conflicts?: SyncConflictRow[];
}

const tell = (tracker: TrackerKind, step: SyncStep) => void emit('moonreel://trackers/sync', { tracker, step });

export function trackersMock(scene: TrackersScene = {}) {
  let { accounts = [], queues = [], conflicts = [] } = scene;

  return {
    trackers_status: (): TrackerAccount[] => accounts,
    trackers_queue: (): TrackerQueue[] =>
      accounts.map(({ tracker }) => queues.find((one) => one.tracker === tracker) ?? queueFixture(tracker)),
    trackers_begin_login: ({ tracker, clientId }: Record<string, unknown>): LoginStart => {
      const kind = tracker as TrackerKind;
      const cid = typeof clientId === 'string' && clientId.trim() ? clientId.trim() : 'mock-client';
      return {
        tracker: kind,
        authorize_url:
          kind === 'anilist'
            ? `https://anilist.co/api/v2/oauth/authorize?client_id=${cid}&response_type=token`
            : `https://myanimelist.net/v1/oauth2/authorize?response_type=code&client_id=${cid}&code_challenge=mock-verifier&code_challenge_method=plain`,
        redirect_uri: kind === 'anilist' ? 'moonreel://auth/anilist' : 'moonreel://auth/mal',
        state: 'mock-state',
      };
    },
    trackers_finish_login: ({ tracker, clientId }: Record<string, unknown>): TrackerAccount => {
      const kind = tracker as TrackerKind;
      const own = typeof clientId === 'string' && clientId.trim() ? clientId.trim() : null;
      const created = { ...accountFixture(kind), client_id: own };
      accounts = [...accounts.filter((a) => a.tracker !== kind), created];
      return created;
    },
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
