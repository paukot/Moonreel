// SPDX-License-Identifier: GPL-3.0-or-later
// The queries more than one part of the app reads. Keys mirror command names.
import { queryOptions, useQuery, type QueryClient } from '@tanstack/react-query';
import type { Bootstrap } from '../api/bindings/Bootstrap';
import { commands } from '../api/commands';
import { trackerAccountsQuery } from '../features/trackers/queries';
import { UNTIL_TOLD } from './lifetimes';

const BOOTSTRAP = ['app_bootstrap'];

export const useBootstrap = () =>
  useQuery({
    queryKey: BOOTSTRAP,
    queryFn: async ({ client }) => {
      const start = await commands.app_bootstrap();
      // The bar and the hearts need them, and nothing more is to be asked for at the start.
      client.setQueryData(trackerAccountsQuery.queryKey, start.accounts);
      return start;
    },
  });

/** Something the start said is another way now, as the host has told. */
export function keepInBootstrap(client: QueryClient, change: Partial<Bootstrap>): void {
  if (client.getQueryData(BOOTSTRAP)) {
    client.setQueryData<Bootstrap>(BOOTSTRAP, (was) => was && { ...was, ...change });
  } else {
    void client.invalidateQueries({ queryKey: BOOTSTRAP });
  }
}

export const settingsQuery = queryOptions({
  queryKey: ['settings_get_all'],
  queryFn: commands.settings_get_all,
  staleTime: UNTIL_TOLD,
});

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
