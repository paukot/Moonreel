// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useRef } from 'react';
import { useLocation, useNavigate } from 'react-router';
import type { Settings } from '../api/bindings/Settings';

/** `discover` is what Browse was called when the setting was made. */
const PATHS = {
  home: '/',
  library: '/library',
  discover: '/browse',
  watchlist: '/watchlist',
} as const satisfies Record<Settings['ui.start_screen'], string>;

/**
 * Opens the screen of `ui.start_screen`, once: when the settings and the record of the first run
 * are there, and only if the app is still where it starts. Where the setup is due that is where it
 * goes, and it ends on Home.
 */
export function useStartScreen(screen: Settings['ui.start_screen'] | undefined, setupDue: boolean | undefined): void {
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const done = useRef(false);
  useEffect(() => {
    if (done.current || screen === undefined || setupDue === undefined) return;
    done.current = true;
    if (!setupDue && screen !== 'home' && pathname === '/') void navigate(PATHS[screen], { replace: true });
  }, [screen, setupDue, pathname, navigate]);
}
