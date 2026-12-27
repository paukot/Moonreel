// SPDX-License-Identifier: GPL-3.0-or-later
// Keeps the page's copy of the queue current from the host's events. One job is patched at a
// time, and the others stay the same objects, so that only its row is drawn again.
import { useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import { commands } from '../../api/commands';
import type { DownloadList } from '../../api/bindings/DownloadList';
import { onHostEvent } from '../../api/events';
import { downloadsQuery } from './queries';
import { isReordering, ordered } from './reorder';
import { useDownloadsStore } from './store';

export function useDownloadsMirror(): void {
  const client = useQueryClient();

  useEffect(() => {
    const { queryKey } = downloadsQuery;
    const read = () => client.getQueryData<DownloadList>(queryKey);
    const refetch = () => void client.invalidateQueries({ queryKey });
    /** An answer that is on its way may be older than what was just heard. */
    const refetchIfFetching = () => {
      if (client.isFetching({ queryKey })) refetch();
    };

    const listening = [
      onHostEvent('moonreel://downloads/changed', ({ id, patch }) => {
        const list = read();
        const job = list?.jobs.find((one) => one.id === id);
        if (!list || !job) return refetch();
        client.setQueryData(queryKey, {
          ...list,
          jobs: list.jobs.map((one) => (one.id === id ? { ...one, ...patch } : one)),
        });
        if (patch.state === job.state) return;
        const { title, state, error } = patch;
        const { say } = useDownloadsStore.getState();
        if (state === 'completed') say({ kind: 'completed', title, episode: job.episode });
        if (state === 'failed') say({ kind: 'failed', title, episode: job.episode, error });
        refetchIfFetching();
      }),
      onHostEvent('moonreel://downloads/queue', (queue) => {
        const list = read();
        if (!list) return refetch();
        const stopped = queue.paused_by;
        if (stopped && stopped.code !== list.queue.paused_by?.code) {
          useDownloadsStore.getState().say({ kind: 'stopped', error: stopped });
        }
        const known = new Map(list.jobs.map((job) => [job.id, job]));
        const jobs = queue.order.flatMap((id) => known.get(id) ?? []);
        const heard = { jobs, queue };
        // A move that is under way has the say about the order.
        client.setQueryData(queryKey, isReordering(client) ? ordered(heard, list.queue.order) : heard);
        // An ID that is not known is a new job.
        if (jobs.length < queue.order.length) refetch();
        else refetchIfFetching();
      }),
      onHostEvent('moonreel://library/changed', () => {
        void client.invalidateQueries({ queryKey: ['downloads_files'] });
      }),
    ];
    const failed = (error: unknown) =>
      commands.app_log('warn', `download events not heard: ${String(error)}`).catch(() => undefined);
    for (const listener of listening) listener.catch(failed);
    // What changed before the page listened.
    Promise.all(listening)
      .then(refetch)
      .catch(() => undefined);

    return () => {
      for (const listener of listening) listener.then((stop) => stop()).catch(() => undefined);
    };
  }, [client]);
}
