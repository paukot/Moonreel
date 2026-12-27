// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect } from 'react';
import { commands } from '../api/commands';

/**
 * Shows the window once the page has drawn itself in the chosen theme. Not by way of
 * `requestAnimationFrame`, which a hidden window need not run.
 */
export function useShowWindow(ready: boolean): void {
  useEffect(() => {
    if (!ready) return;
    commands
      .app_show_window()
      .catch((error: unknown) => commands.app_log('warn', `window not shown: ${String(error)}`).catch(() => undefined));
  }, [ready]);
}
