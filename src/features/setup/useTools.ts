// SPDX-License-Identifier: GPL-3.0-or-later
// What a page of tools shows: the tools, whether something can play them, and the list that says
// what can be downloaded.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import { commands } from '../../api/commands';
import { backendsQuery, useBackends } from '../../app/queries';
import { useHeldError } from '../../components/useHeldError';
import { readToolsAgain, setupStatusQuery } from './queries';

export function useTools() {
  const client = useQueryClient();
  const status = useQuery(setupStatusQuery);
  const backends = useBackends();
  const list = useMutation({
    mutationFn: commands.setup_load_list,
    // Why it failed is in the status too, which is drawn.
    onSettled: () => readToolsAgain(client),
  });
  const { mutate: load } = list;
  const isLoading = status.data?.list.state === 'loading';
  // Waits for the list that is on its way, or asks for it where nobody has.
  useEffect(() => {
    if (isLoading) load();
  }, [isLoading, load]);

  return {
    status: status.data,
    /** Undefined until the host has said. */
    hasPlayer: backends.data?.some((backend) => backend.available),
    error: useHeldError(status) ?? backends.error,
    /** A new look for every program. */
    checkAgain: async () => {
      await status.refetch();
      await client.invalidateQueries({ queryKey: backendsQuery.queryKey });
      void client.invalidateQueries({ queryKey: ['downloads_estimate'] });
    },
    isChecking: status.isFetching,
    loadList: () => load(),
    isLoadingList: list.isPending,
  };
}
