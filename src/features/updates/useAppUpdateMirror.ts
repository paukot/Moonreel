// SPDX-License-Identifier: GPL-3.0-or-later
// Mirrors app-update and project-message host events into the bootstrap query cache.
import { useQueryClient } from '@tanstack/react-query';
import i18next from 'i18next';
import { useEffect, useState } from 'react';
import type { Bootstrap } from '../../api/bindings/Bootstrap';
import { commands } from '../../api/commands';
import { onHostEvent } from '../../api/events';
import { useBannerStore } from '../../app/bannerStore';
import { showToast } from '../../components/ui/toasts';
import { isPutAway, stageOf, stillAway, topicOf } from './state';

/** True once it listens, or never will: the host holds back what it tells once until then. */
export function useAppUpdateMirror(): boolean {
  const client = useQueryClient();
  const [settled, setSettled] = useState(false);

  useEffect(() => {
    let left = false;
    let notifiedVersion: string | null = null;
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
        const prevVersion = client.getQueryData<Bootstrap>(['app_bootstrap'])?.app_update?.offer?.version;
        const topic = topicOf(update);
        const putAway = stillAway(useBannerStore.getState().update, topic);
        keep({ app_update: update });
        useBannerStore.setState({ update: putAway });
        if (
          stageOf(update) === 'offer' &&
          update.offer &&
          !update.offer.skipped &&
          prevVersion !== update.offer.version &&
          !isPutAway(putAway, topic)
        ) {
          const { version } = update.offer;
          if (notifiedVersion !== version) {
            notifiedVersion = version;
            showToast({
              level: 'info',
              title: i18next.t('notices:app_update.notify_title'),
              message: i18next.t('notices:app_update.available', { version }),
            });
          }
        }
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
