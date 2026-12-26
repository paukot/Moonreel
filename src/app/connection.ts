// SPDX-License-Identifier: GPL-3.0-or-later
// Whether the last request to AniList or to the source got there (docs/02, Shared states).
// The host says so after real requests, and no flag of the operating system is asked.
import { useEffect } from 'react';
import { create } from 'zustand';
import { commands } from '../api/commands';
import { onHostEvent } from '../api/events';

export const useConnectionStore = create<{ online: boolean; dismissed: boolean }>(() => ({
  online: true,
  dismissed: false,
}));

export function useHostConnection(): void {
  useEffect(() => {
    const listening = onHostEvent('moonreel://app/connection', ({ online }) =>
      // A banner that was put away comes back the next time the connection goes.
      useConnectionStore.setState(online ? { online, dismissed: false } : { online }),
    );
    listening.catch((error: unknown) =>
      commands.app_log('warn', `connection not heard: ${String(error)}`).catch(() => undefined),
    );
    return () => {
      listening.then((stop) => stop()).catch(() => undefined);
    };
  }, []);
}
