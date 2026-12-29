// SPDX-License-Identifier: GPL-3.0-or-later
// What a page of tools shows: the tools, and whether something can play them.
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { backendsQuery, useBackends } from '../../app/queries';
import { useHeldError } from '../../components/useHeldError';
import { setupStatusQuery } from './queries';

export function useTools() {
  const client = useQueryClient();
  const status = useQuery(setupStatusQuery);
  const backends = useBackends();

  // Both failures stay, with their Retry, while they are asked for again.
  const held = useHeldError(backends);
  const listed = backends.data;
  // The one that an ordinary play would use, as the host says.
  const used = listed?.find((backend) => backend.used);
  // Syncplay plays through mpv or VLC, so it is no player without one of them.
  const plays =
    used &&
    (used.backend !== 'syncplay' ||
      listed?.some((backend) => backend.available && (backend.backend === 'mpv' || backend.backend === 'vlc')));

  return {
    status: status.data,
    /** Undefined until the host has said. */
    hasPlayer: listed && Boolean(plays),
    /** A play would use the command the user has set. */
    usesCustom: used?.backend === 'custom',
    error: useHeldError(status) ?? held,
    /** A new look for every program. */
    checkAgain: async () => {
      await status.refetch();
      await client.invalidateQueries({ queryKey: backendsQuery.queryKey });
      void client.invalidateQueries({ queryKey: ['downloads_estimate'] });
    },
    isChecking: status.isFetching || backends.isFetching,
  };
}
