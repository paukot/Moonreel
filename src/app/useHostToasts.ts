// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect } from 'react';
import { commands } from '../api/commands';
import { onHostEvent } from '../api/events';
import { showToast } from '../components/ui/toasts';
import { errorText } from './errorText';

/** Shows what the host reports by `moonreel://notify/toast`. */
export function useHostToasts(): void {
  useEffect(() => {
    // Every code the host has so far is an error code. The first other one also brings its
    // texts, under `toast.<code>` in notices.json (docs/14).
    const listening = onHostEvent('moonreel://notify/toast', ({ code, params, level }) => {
      const { title, body } = errorText({ code, params });
      showToast({ level, title, message: body });
    });
    listening.catch((error: unknown) =>
      commands.app_log('warn', `host toasts not heard: ${String(error)}`).catch(() => undefined),
    );
    return () => {
      listening.then((stop) => stop()).catch(() => undefined);
    };
  }, []);
}
