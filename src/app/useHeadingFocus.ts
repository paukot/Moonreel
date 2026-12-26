// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useRef } from 'react';
import { useLocation, useNavigationType } from 'react-router';

/** After a change of screen, focus is on its heading (docs/14, Spatial navigation). */
export function useHeadingFocus(): void {
  const { pathname, state } = useLocation();
  const navigation = useNavigationType();
  const previous = useRef(pathname);
  // A show that got its name has a new address and is the same page.
  const samePage = navigation === 'REPLACE' && (state as { sameShow?: string } | null)?.sameShow !== undefined;
  useEffect(() => {
    if (previous.current === pathname) return;
    // The start address only sends on: nobody changed screen, so nothing takes the focus.
    const sentOn = previous.current === '/' && navigation === 'REPLACE';
    previous.current = pathname;
    if (sentOn || samePage) return;
    const focus = () => {
      const heading = document.querySelector<HTMLElement>('h1');
      heading?.focus();
      return heading !== null;
    };
    if (focus()) return;
    // A screen whose words are still loading has no heading yet.
    const observer = new MutationObserver(() => {
      if (focus()) observer.disconnect();
    });
    observer.observe(document.body, { childList: true, subtree: true });
    return () => observer.disconnect();
  }, [pathname, navigation, samePage]);
}
