// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useRef } from 'react';
import { useLocation, useNavigate } from 'react-router';
import type { Settings } from '../api/bindings/Settings';

/**
 * Opens the screen of `ui.start_screen`, once: when the settings first arrive, and only if the
 * app is still where it starts.
 */
export function useStartScreen(screen: Settings['ui.start_screen'] | undefined): void {
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const done = useRef(false);
  useEffect(() => {
    if (done.current || screen === undefined) return;
    done.current = true;
    // The screen of the downloads is not there yet.
    if (screen === 'watchlist' && pathname === '/') void navigate('/watchlist', { replace: true });
  }, [screen, pathname, navigate]);
}
