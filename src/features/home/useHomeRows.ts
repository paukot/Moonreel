// SPDX-License-Identifier: GPL-3.0-or-later
// What Home reads: its rows as they are known, in two groups, and AniList beside them for what is
// old. All of it is asked for when Home opens and nothing by scrolling, since only the answer says
// whether a row is there at all.
import { keepPreviousData, queryOptions, useQuery } from '@tanstack/react-query';
import { useEffect, useRef } from 'react';
import type { CatalogRow } from '../../api/bindings/CatalogRow';
import type { HomeRow } from '../../api/bindings/HomeRow';
import type { RowId } from '../../api/bindings/RowId';
import { commands } from '../../api/commands';
import { useHeldError } from '../../components/useHeldError';
import { useCatalogRefresh } from '../catalog/useCatalogRefresh';
import { LOOK_AGAIN_MS } from '../time';
import { asksTaste, groups } from './arrange';

const rowsQuery = (ids: RowId[]) =>
  queryOptions({ queryKey: ['catalog_rows', ids], queryFn: () => commands.catalog_rows(ids) });

const tasteQuery = queryOptions({ queryKey: ['catalog_taste'], queryFn: () => commands.catalog_taste() });

/** Rows of one group. `enabled` while it is known which those are. */
function useGroup(ids: RowId[], { enabled = true, background }: { enabled?: boolean; background?: boolean } = {}) {
  // Another choice of rows keeps those that stay.
  const rows = useQuery({
    ...rowsQuery(ids),
    enabled: enabled && ids.length > 0,
    placeholderData: keepPreviousData,
  });
  const { data } = rows;
  const stale = (data ?? []).filter((row) => row.stale).map((row) => row.id);
  // What is kept of an earlier choice is not of this one.
  const due = stale.length > 0 && !rows.isPlaceholderData;
  const refresh = useCatalogRefresh({
    id: `rows ${ids.join()}`,
    due,
    ask: () => commands.catalog_rows(stale, { refresh: true, background }),
    // Every row: what AniList says of a show is also on the cards of what is on this computer.
    cached: ['catalog_rows'],
  });
  return { rows, refresh, asking: due && !refresh.isFetchedAfterMount };
}

/**
 * Reads the rows again when an airing that Continue watching waits for is reached, since nothing
 * from the host says so. Each airing is read for once.
 */
function useAwaited(
  continuing: CatalogRow | undefined,
  { dataUpdatedAt, errorUpdatedAt, refetch }: { dataUpdatedAt: number; errorUpdatedAt: number; refetch: () => unknown },
) {
  const readFor = useRef(new Set<number>());
  useEffect(() => {
    const next = Math.min(
      ...(continuing?.shows ?? []).flatMap(({ next, airing }) =>
        !next && airing && !readFor.current.has(airing.at) ? [airing.at] : [],
      ),
    );
    if (next === Infinity) return;
    let timer: ReturnType<typeof setTimeout>;
    const wait = () => {
      const left = next * 1000 - Date.now();
      if (left > 0) {
        timer = setTimeout(wait, Math.min(left, LOOK_AGAIN_MS));
        return;
      }
      readFor.current.add(next);
      void refetch();
    };
    wait();
    return () => clearTimeout(timer);
    // The times of the reads too: after one that changed nothing, the next airing is waited for.
  }, [continuing, dataUpdatedAt, errorUpdatedAt, refetch]);
}

/** Those of `shown`, in the order of the page. */
export function useHomeRows(shown: readonly HomeRow[]) {
  const wantsTaste = asksTaste(shown);
  // Which rows come first does not depend on the taste.
  const first = useGroup(groups(shown, undefined).first);
  const begun = !first.rows.isPending;
  // After the first rows, which are what a start is waited for.
  const taste = useQuery({ ...tasteQuery, enabled: wantsTaste && begun });
  const tasted = !wantsTaste || !taste.isPending;
  const rest = useGroup(groups(shown, taste.data).rest, { enabled: begun && tasted, background: true });
  useAwaited(
    first.rows.data?.find((row) => row.id === 'continue'),
    first.rows,
  );

  const unreadFirst = useHeldError(first.rows);
  const unreadRest = useHeldError(rest.rows);
  const error = unreadFirst ?? unreadRest;
  const known = new Map([...(first.rows.data ?? []), ...(rest.rows.data ?? [])].map((row) => [row.id, row]));
  const firstIds = new Set(first.rows.data?.map((row) => row.id));
  const failed = first.refresh.failed ?? rest.refresh.failed;

  return {
    /** Which shows and genres the rows of the taste are of. */
    taste: taste.data,
    /** Whether `idsOf` a row of the taste says all there will be. */
    tasted,
    /** The shows of a row, nothing while they are not known yet, and none where there are none. */
    showsOf(id: RowId) {
      const row = known.get(id);
      if (!row) return error ? [] : undefined;
      const asking = firstIds.has(id) ? first.asking : rest.asking;
      return row.shows.length === 0 && row.stale && asking ? undefined : row.shows;
    },
    /** The rows themselves could not be read, not even those of this computer. */
    unread: error && {
      error,
      busy: first.rows.isFetching || rest.rows.isFetching,
      retry: () => {
        for (const { rows } of [first, rest]) if (rows.isError) void rows.refetch();
      },
    },
    /** AniList could not be asked for what is old. What is known of it stays. */
    failed: failed && {
      error: failed,
      busy: first.refresh.isFetching || rest.refresh.isFetching,
      retry: () => {
        for (const { refresh } of [first, rest]) if (refresh.failed) void refresh.refetch();
      },
    },
  };
}

export type HomeRows = ReturnType<typeof useHomeRows>;
