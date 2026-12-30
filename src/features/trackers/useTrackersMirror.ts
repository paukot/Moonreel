// SPDX-License-Identifier: GPL-3.0-or-later
// Follows the syncs of the host. What they change in the lists comes as `library/changed`.
import { useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import { commands } from '../../api/commands';
import { onHostEvent } from '../../api/events';
import { TRACKERS } from './queries';
import { syncStepped } from './syncStore';

export function useTrackersMirror(): void {
  const client = useQueryClient();
  useEffect(() => {
    const readAgain = () => void client.invalidateQueries({ queryKey: TRACKERS });
    const listening = Promise.all([
      onHostEvent('moonreel://trackers/sync', ({ tracker, step }) => {
        syncStepped(tracker, step);
        if (step.kind !== 'progress') readAgain();
      }),
      onHostEvent('moonreel://trackers/conflict', readAgain),
    ]);
    listening.catch((error: unknown) =>
      commands.app_log('warn', `trackers not heard: ${String(error)}`).catch(() => undefined),
    );
    return () => {
      listening.then((stops) => Promise.all(stops.map((stop) => stop()))).catch(() => undefined);
    };
  }, [client]);
}
