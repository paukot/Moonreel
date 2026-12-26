// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useRef } from 'react';
import { useLocation, useNavigationType } from 'react-router';

/** After a change of screen, focus is on its heading (docs/14, Spatial navigation). */
export function useHeadingFocus(): void {
  const { pathname } = useLocation();
  const navigation = useNavigationType();
  const previous = useRef(pathname);
  useEffect(() => {
    if (previous.current === pathname) return;
    // The start address only sends on: nobody changed screen, so nothing takes the focus.
    const sentOn = previous.current === '/' && navigation === 'REPLACE';
    previous.current = pathname;
    if (sentOn) return;
    document.querySelector<HTMLElement>('h1')?.focus();
  }, [pathname, navigation]);
}
