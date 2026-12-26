// SPDX-License-Identifier: GPL-3.0-or-later
import { useQuery, useQueryClient, type QueryKey } from '@tanstack/react-query';
import type { CommandError } from '../../api/bindings/CommandError';
import { toIpcError } from '../../api/ipc';

/** AniList asked to slow down, and the message says when it is asked again. */
function waitAsked(error: unknown): number | false {
  if (!error) return false;
  const { code, params } = toIpcError(error);
  return code === 'catalog.rate_limited' ? Math.max(Number(params?.seconds), 1) * 1000 : false;
}

/**
 * Asks AniList beside the cached answer, which is on screen meanwhile, and then reads the cache
 * again. A failure is the answer here and is not thrown: a query that never had data forgets
 * its error as soon as it asks again, and the message would leave the page, with the focus
 * that was on it.
 */
export function useCatalogRefresh({
  id,
  due,
  ask,
  cached,
}: {
  id: string;
  /** Whether what is cached is old. */
  due: boolean;
  ask: () => Promise<unknown>;
  /** The query of the cached answer. */
  cached: QueryKey;
}) {
  const client = useQueryClient();
  const refresh = useQuery({
    queryKey: ['catalog_refresh', id],
    queryFn: async (): Promise<CommandError | null> => {
      try {
        await ask();
      } catch (error) {
        return toIpcError(error);
      }
      await client.invalidateQueries({ queryKey: cached });
      return null;
    },
    enabled: due,
    refetchInterval: ({ state }) => waitAsked(state.data),
  });
  // The answer of an earlier visit is still held until this one has its own, and says nothing
  // about now.
  const failed = refresh.isFetchedAfterMount ? (refresh.data ?? null) : null;
  return { ...refresh, failed };
}
