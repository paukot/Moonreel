// SPDX-License-Identifier: GPL-3.0-or-later
// Keeps the count on the bell, which came with the start, and the list behind it.
import { useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import { commands } from '../../api/commands';
import { onHostEvent } from '../../api/events';
import { keepInBootstrap } from '../../app/queries';
import { NOTIFICATIONS } from './queries';

export function useNotificationsMirror(): void {
  const client = useQueryClient();
  useEffect(() => {
    const listening = onHostEvent('moonreel://notifications/changed', ({ unread }) => {
      keepInBootstrap(client, { unread_notifications: unread });
      void client.invalidateQueries({ queryKey: NOTIFICATIONS });
    });
    listening.catch((error: unknown) =>
      commands.app_log('warn', `notifications not heard: ${String(error)}`).catch(() => undefined),
    );
    return () => {
      listening.then((stop) => stop()).catch(() => undefined);
    };
  }, [client]);
}
