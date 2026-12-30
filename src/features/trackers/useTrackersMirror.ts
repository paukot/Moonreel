// SPDX-License-Identifier: GPL-3.0-or-later
// Follows the syncs and the sign-ins of the host. What a sync changes in the lists comes as
// `library/changed`.
import { useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { commands } from '../../api/commands';
import { onHostEvent } from '../../api/events';
import { showToast } from '../../components/ui/toasts';
import { TRACKER_NAMES, trackerErrorText } from './names';
import { accountChanged, favouritesChanged, suggestionsChanged, TRACKERS } from './queries';
import { signInOver } from './signInStore';
import { syncStepped } from './syncStore';

export function useTrackersMirror(): void {
  const client = useQueryClient();
  const { t } = useTranslation(['notices', 'nav']);
  useEffect(() => {
    const readAgain = () => void client.invalidateQueries({ queryKey: TRACKERS });
    const listening = Promise.all([
      onHostEvent('moonreel://trackers/sync', ({ tracker, step }) => {
        syncStepped(tracker, step);
        if (step.kind === 'favourites') favouritesChanged(client);
        else if (step.kind === 'suggestions') suggestionsChanged(client);
        else if (step.kind !== 'progress') readAgain();
      }),
      onHostEvent('moonreel://trackers/conflict', readAgain),
      onHostEvent('moonreel://auth/callback', ({ tracker, error }) => {
        const service = t(TRACKER_NAMES[tracker]);
        if (error) {
          // Any program can open such a link. One that is not the answer ends nothing.
          if (error.code !== 'tracker.auth_state_mismatch') signInOver(tracker);
          const { title, body } = trackerErrorText(error, service);
          showToast({ level: 'danger', title, message: body });
          return;
        }
        accountChanged(client, tracker);
        showToast({ level: 'success', message: t('signed_in', { service }) });
      }),
    ]);
    listening.catch((error: unknown) =>
      commands.app_log('warn', `trackers not heard: ${String(error)}`).catch(() => undefined),
    );
    return () => {
      listening.then((stops) => Promise.all(stops.map((stop) => stop()))).catch(() => undefined);
    };
  }, [client, t]);
}
