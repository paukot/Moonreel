// SPDX-License-Identifier: GPL-3.0-or-later
// The queries more than one part of the app reads. Keys mirror command names.
import { queryOptions, useQuery, type QueryClient } from '@tanstack/react-query';
import { commands } from '../api/commands';

export const useBootstrap = () => useQuery({ queryKey: ['app_bootstrap'], queryFn: commands.app_bootstrap });

export const settingsQuery = queryOptions({ queryKey: ['settings_get_all'], queryFn: commands.settings_get_all });

export const useSettings = () => useQuery(settingsQuery);

/** Resolves once no setting is being written. */
export function settingsWritten(client: QueryClient): Promise<void> {
  const writing = () => client.isMutating({ mutationKey: ['settings_set'] }) > 0;
  return new Promise((resolve) => {
    if (!writing()) return resolve();
    const stop = client.getMutationCache().subscribe(() => {
      if (writing()) return;
      stop();
      resolve();
    });
  });
}

/** What could play here, and which of them a play would use now. */
export const backendsQuery = queryOptions({
  queryKey: ['player_list_backends'],
  queryFn: commands.player_list_backends,
});

export const useBackends = () => useQuery(backendsQuery);

/** Kept current by `moonreel://engine/status`. */
export const engineStatusQuery = queryOptions({ queryKey: ['engine_status'], queryFn: commands.engine_status });

export const useEngineStatus = () => useQuery(engineStatusQuery);
