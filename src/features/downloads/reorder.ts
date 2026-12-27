// SPDX-License-Identifier: GPL-3.0-or-later
// The order of the queue. The page shows a move at once and the host is told after it, one
// move after another, so that two quick presses arrive in the order they were made.
import { useMutation, useQueryClient, type QueryClient } from '@tanstack/react-query';
import { useCallback } from 'react';
import type { DownloadList } from '../../api/bindings/DownloadList';
import { commands } from '../../api/commands';
import { toastFailure } from './commands';
import { downloadsQuery } from './queries';
import { useDownloadsStore } from './store';

const REORDER = ['downloads_reorder'];

/** While a move is under way, what the host says about the order is older than the page's. */
export const isReordering = (client: QueryClient) => client.isMutating({ mutationKey: REORDER }) > 0;

/** `order` with `id` at `to`, or `order` itself where that changes nothing. */
export function moved(order: readonly number[], id: number, to: number): readonly number[] {
  const from = order.indexOf(id);
  const at = Math.max(0, Math.min(to, order.length - 1));
  if (from < 0 || at === from) return order;
  const next = order.filter((one) => one !== id);
  next.splice(at, 0, id);
  return next;
}

/** `list` with its jobs in `order`; a job that the order does not name goes to the end. */
export function ordered(list: DownloadList, order: readonly number[]): DownloadList {
  const known = new Map(list.jobs.map((job) => [job.id, job]));
  const ids = [...order.filter((id) => known.has(id)), ...list.queue.order.filter((id) => !order.includes(id))];
  return { jobs: ids.flatMap((id) => known.get(id) ?? []), queue: { ...list.queue, order: ids } };
}

/** Moves the job `id` to the place `to` asks for, given where it is now. */
export function useReorder() {
  const client = useQueryClient();
  const { mutate } = useMutation({
    mutationKey: REORDER,
    scope: { id: 'downloads-order' },
    mutationFn: (ids: number[]) => commands.downloads_reorder(ids),
    onSuccess: (list) => {
      // An answer that a later move has overtaken says nothing new.
      if (client.isMutating({ mutationKey: REORDER }) === 1) client.setQueryData(downloadsQuery.queryKey, list);
    },
    onError: (error) => {
      toastFailure(error);
      void client.invalidateQueries({ queryKey: downloadsQuery.queryKey });
    },
  });

  return useCallback(
    (id: number, to: (from: number) => number) => {
      const list = client.getQueryData(downloadsQuery.queryKey);
      if (!list) return;
      const { order } = list.queue;
      const next = moved(order, id, to(order.indexOf(id)));
      if (next === order) return;
      client.setQueryData(downloadsQuery.queryKey, ordered(list, next));
      useDownloadsStore.getState().say({ kind: 'moved', position: next.indexOf(id) + 1, total: next.length });
      mutate([...next]);
    },
    [client, mutate],
  );
}
