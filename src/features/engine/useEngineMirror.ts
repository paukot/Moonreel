// SPDX-License-Identifier: GPL-3.0-or-later
// What the host tells of the engine and of updates, also those of Moonreel itself. Each of it is also in an answer that is
// read once, so that a page that is loaded again shows the same.
import { useQueryClient } from '@tanstack/react-query';
import i18next from 'i18next';
import { useEffect, useRef, useState } from 'react';
import { useLocation, useNavigate } from 'react-router';
import type { Bootstrap } from '../../api/bindings/Bootstrap';
import { commands } from '../../api/commands';
import { onHostEvent } from '../../api/events';
import { showToast } from '../../components/ui/toasts';
import { isSetupDue } from '../../app/SetupGate';
import { topicOf } from '../updates/state';
import { enginePacksQuery } from './queries';
import { useBannerStore } from './store';

export const ENGINE_PAGE = '/settings/engine';

/** True once it listens, or never will: the host holds back what it tells once until then. */
export function useEngineMirror(): boolean {
  const client = useQueryClient();
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const now = useRef({ navigate, pathname });
  useEffect(() => {
    now.current = { navigate, pathname };
  });
  const [settled, setSettled] = useState(false);

  useEffect(() => {
    let left = false;
    const keep = (change: Partial<Bootstrap>) => {
      const queryKey = ['app_bootstrap'];
      if (client.getQueryData(queryKey)) {
        client.setQueryData<Bootstrap>(queryKey, (was) => was && { ...was, ...change });
      } else {
        // The answer on its way may be older than this.
        void client.invalidateQueries({ queryKey });
      }
    };
    const listening = [
      onHostEvent('moonreel://engine/packs', () => {
        void client.invalidateQueries({ queryKey: enginePacksQuery.queryKey });
      }),
      onHostEvent('moonreel://engine/health-banner', (banner) => {
        keep({ banner });
        // One that was put away comes back the next time it is due.
        if (!banner) useBannerStore.setState({ health: null });
        // Whether the engine works follows from it.
        void client.invalidateQueries({ queryKey: enginePacksQuery.queryKey });
      }),
      onHostEvent('moonreel://updates/messages', (messages) => keep({ messages })),
      onHostEvent('moonreel://updates/app', (update) => {
        keep({ app_update: update });
        // What was put away comes back when there is something else to tell.
        if (useBannerStore.getState().update !== topicOf(update)) useBannerStore.setState({ update: null });
      }),
      onHostEvent('moonreel://updates/available', ({ version }) => {
        // There it is on the page. And the setup leads nowhere else: asked of its record, because
        // the address is still changing to that of the setup when what was held back arrives.
        if (now.current.pathname === ENGINE_PAGE || isSetupDue(client.getQueryData(['app_bootstrap']))) return;
        showToast({
          level: 'info',
          title: i18next.t('notices:engine_available.title'),
          message: i18next.t('notices:engine_available.body', { version }),
          action: {
            label: i18next.t('notices:engine_available.open'),
            onClick: () => void now.current.navigate(ENGINE_PAGE),
          },
        });
      }),
    ];
    const failed = (error: unknown) =>
      commands.app_log('warn', `engine events not heard: ${String(error)}`).catch(() => undefined);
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
