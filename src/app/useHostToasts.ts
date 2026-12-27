// SPDX-License-Identifier: GPL-3.0-or-later
import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { commands } from '../api/commands';
import { onHostEvent } from '../api/events';
import { showToast } from '../components/ui/toasts';
import { namedPlayers } from '../features/player/names';
import { noticeText } from './errorText';
import { settingsQuery } from './queries';

/** Shows what the host reports by `moonreel://notify/toast`. True once it listens, or never will. */
export function useHostToasts(): boolean {
  const client = useQueryClient();
  const [settled, setSettled] = useState(false);
  useEffect(() => {
    let left = false;
    const listening = onHostEvent('moonreel://notify/toast', ({ code, params, level }) => {
      // The custom command goes by the name the user gave it.
      const custom = client.getQueryData(settingsQuery.queryKey)?.['players.custom_name'];
      const { title, body } = noticeText({ code, params: params && namedPlayers(params, custom) });
      showToast({ level, title, message: body });
    });
    listening
      .catch((error: unknown) => {
        commands.app_log('warn', `host toasts not heard: ${String(error)}`).catch(() => undefined);
      })
      .finally(() => {
        if (!left) setSettled(true);
      });
    return () => {
      left = true;
      listening.then((stop) => stop()).catch(() => undefined);
    };
  }, [client]);
  return settled;
}
