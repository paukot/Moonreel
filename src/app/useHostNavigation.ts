// SPDX-License-Identifier: GPL-3.0-or-later
// A click in the tray or on a notification asks for a screen (docs/02, Window and OS
// behaviour). The host has shown the window by then.
import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useRef } from 'react';
import { useLocation, useNavigate } from 'react-router';
import type { Destination } from '../api/bindings/Destination';
import { commands } from '../api/commands';
import { onHostEvent } from '../api/events';
import { isSetupDue } from './SetupGate';

/** The queue itself, not the address that leads to it. */
const PATHS: Record<Destination, string> = { downloads: '/downloads/queue' };

export function useHostNavigation(): void {
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const client = useQueryClient();
  const now = useRef({ navigate, pathname });
  useEffect(() => {
    now.current = { navigate, pathname };
  });

  useEffect(() => {
    const listening = onHostEvent('moonreel://app/navigate', (destination) => {
      // In the setup there is no other screen: the step that is open stays.
      if (isSetupDue(client.getQueryData(['app_bootstrap']))) return;
      const path = PATHS[destination];
      // The screen that is open already takes its own place, or Back would seem dead.
      void now.current.navigate(path, { replace: now.current.pathname === path });
    });
    listening.catch((error: unknown) =>
      commands.app_log('warn', `screens asked for not heard: ${String(error)}`).catch(() => undefined),
    );
    return () => {
      listening.then((stop) => stop()).catch(() => undefined);
    };
  }, [client]);
}
