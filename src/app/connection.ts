// SPDX-License-Identifier: GPL-3.0-or-later
// Whether requests to AniList and to the source get there (docs/02, Shared states). The host
// says so after real requests, and no flag of the operating system is asked.
import { useEffect } from 'react';
import { create } from 'zustand';
import type { ConnectionState } from '../api/bindings/ConnectionState';
import { commands } from '../api/commands';
import { onHostEvent } from '../api/events';

interface Connection {
  /** How the last request to each got on. One that was not asked is not here. */
  reached: Partial<Record<ConnectionState['service'], boolean>>;
  dismissed: boolean;
}

export const useConnectionStore = create<Connection>(() => ({ reached: {}, dismissed: false }));

/** No service that has been asked was reached the last time. One that is away is not enough. */
export function offline({ reached }: Pick<Connection, 'reached'>): boolean {
  const last = Object.values(reached);
  return last.length > 0 && !last.includes(true);
}

export function useHostConnection(): void {
  useEffect(() => {
    const listening = onHostEvent('moonreel://app/connection', ({ service, online }) =>
      useConnectionStore.setState((was) => {
        const reached = { ...was.reached, [service]: online };
        // A banner that was put away comes back the next time the connection goes.
        return offline({ reached }) === offline(was) ? { reached } : { reached, dismissed: false };
      }),
    );
    listening.catch((error: unknown) =>
      commands.app_log('warn', `connection not heard: ${String(error)}`).catch(() => undefined),
    );
    return () => {
      listening.then((stop) => stop()).catch(() => undefined);
    };
  }, []);
}
