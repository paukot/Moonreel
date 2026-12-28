// SPDX-License-Identifier: GPL-3.0-or-later
// Mirrors app-update and project-message host events into the bootstrap query cache.
import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import type { Bootstrap } from '../../api/bindings/Bootstrap';
import { commands } from '../../api/commands';
import { onHostEvent } from '../../api/events';
import { useBannerStore } from '../../app/bannerStore';
import { stillAway, topicOf } from './state';

/** True once it listens, or never will: the host holds back what it tells once until then. */
export function useAppUpdateMirror(): boolean {
  const client = useQueryClient();
  const [settled, setSettled] = useState(false);

  useEffect(() => {
    let left = false;
    const keep = (change: Partial<Bootstrap>) => {
      const queryKey = ['app_bootstrap'];
      if (client.getQueryData(queryKey)) {
        client.setQueryData<Bootstrap>(queryKey, (was) => was && { ...was, ...change });
      } else {
        void client.invalidateQueries({ queryKey });
      }
    };
    const listening = [
      onHostEvent('moonreel://updates/messages', (messages) => keep({ messages })),
      onHostEvent('moonreel://updates/app', (update) => {
        keep({ app_update: update });
        useBannerStore.setState((store) => ({ update: stillAway(store.update, topicOf(update)) }));
      }),
    ];
    const failed = (error: unknown) =>
      commands.app_log('warn', `update events not heard: ${String(error)}`).catch(() => undefined);
    for (const listener of listening) listener.catch(failed);
    void Promise.allSettled(listening).then(() => {
      if (!left) setSettled(true);
    });
    return () => {
      left = true;
      for (const listener of listening) listener.then((stop) => stop()).catch(() => undefined);
    };
  }, [client]);
  return settled;
}
