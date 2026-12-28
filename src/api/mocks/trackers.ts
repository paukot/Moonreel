// SPDX-License-Identifier: GPL-3.0-or-later
import type { LoginStart } from '../bindings/LoginStart';
import type { SyncConflictRow } from '../bindings/SyncConflictRow';
import type { SyncReport } from '../bindings/SyncReport';
import type { TrackerAccount } from '../bindings/TrackerAccount';
import type { TrackerKind } from '../bindings/TrackerKind';

export function trackersMock() {
  let accounts: TrackerAccount[] = [];
  let conflicts: SyncConflictRow[] = [];

  return {
    trackers_status: (): TrackerAccount[] => accounts,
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
        code_verifier: kind === 'mal' ? 'mock-verifier' : null,
      };
    },
    trackers_finish_login: ({ tracker, clientId }: Record<string, unknown>): TrackerAccount => {
      const kind = tracker as TrackerKind;
      const created: TrackerAccount = {
        tracker: kind,
        username: kind === 'anilist' ? 'LanternWatcher' : 'HarbourViewer',
        user_id: kind === 'anilist' ? '1001' : '2002',
        client_id: typeof clientId === 'string' && clientId.trim() ? clientId.trim() : null,
        status: 'connected',
        last_synced_at: null,
        created_at: Math.floor(Date.now() / 1000),
      };
      accounts = [...accounts.filter((a) => a.tracker !== kind), created];
      return created;
    },
    trackers_disconnect: ({ tracker }: Record<string, unknown>) => {
      const kind = tracker as TrackerKind;
      accounts = accounts.filter((a) => a.tracker !== kind);
      conflicts = conflicts.filter((c) => c.tracker !== kind);
      return null;
    },
    trackers_sync_now: ({ tracker }: Record<string, unknown>): SyncReport => {
      const kind = tracker as TrackerKind;
      const now = Math.floor(Date.now() / 1000);
      accounts = accounts.map((a) => (a.tracker === kind ? { ...a, last_synced_at: now } : a));
      return { tracker: kind, pulled: 2, pushed: 1, merged: 0, conflicts: 0 };
    },
    trackers_conflicts_list: (): SyncConflictRow[] => conflicts,
    trackers_conflict_resolve: ({ conflictId }: Record<string, unknown>) => {
      conflicts = conflicts.filter((c) => c.id !== Number(conflictId));
      return null;
    },
  };
}
