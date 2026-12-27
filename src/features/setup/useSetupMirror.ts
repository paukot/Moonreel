// SPDX-License-Identifier: GPL-3.0-or-later
// How an installation goes on, kept in the answer of `setup_status`. In the root, because it goes
// on and ends also when the page that asked for it is left.
import { useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import { commands } from '../../api/commands';
import { onHostEvent } from '../../api/events';
import { setupStatusQuery, toolsChanged } from './queries';

export function useSetupMirror(): void {
  const client = useQueryClient();
  useEffect(() => {
    const listening = onHostEvent('moonreel://setup/progress', (progress) => {
      if (progress.phase === 'done' || progress.phase === 'failed' || progress.phase === 'cancelled') {
        toolsChanged(client);
        return;
      }
      client.setQueryData(
        setupStatusQuery.queryKey,
        (was) =>
          was && {
            ...was,
            tools: was.tools.map((tool) =>
              tool.id === progress.tool ? { ...tool, installing: progress, failed: null } : tool,
            ),
          },
      );
    });
    listening.catch((error: unknown) =>
      commands.app_log('warn', `installations not heard: ${String(error)}`).catch(() => undefined),
    );
    return () => {
      listening.then((stop) => stop()).catch(() => undefined);
    };
  }, [client]);
}
