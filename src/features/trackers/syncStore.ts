// SPDX-License-Identifier: GPL-3.0-or-later
// The syncs that run now, as the host tells of them.
import { create } from 'zustand';
import type { SyncStep } from '../../api/bindings/SyncStep';
import type { TrackerKind } from '../../api/bindings/TrackerKind';

export interface SyncProgress {
  done: number;
  /** Zero until the list has been read. */
  total: number;
}

export const useSyncStore = create<Partial<Record<TrackerKind, SyncProgress>>>(() => ({}));

export function syncStepped(tracker: TrackerKind, step: SyncStep): void {
  if (step.kind === 'started') useSyncStore.setState({ [tracker]: { done: 0, total: 0 } });
  if (step.kind === 'progress') useSyncStore.setState({ [tracker]: { done: step.done, total: step.total } });
  if (step.kind === 'finished') useSyncStore.setState({ [tracker]: undefined });
}

export const useIsSyncing = () => useSyncStore((running) => Object.values(running).some(Boolean));
