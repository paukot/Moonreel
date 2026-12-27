// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useRef } from 'react';
import { useLocation, useNavigationType } from 'react-router';

/**
 * After a change of screen, focus is on its heading (docs/14, Spatial navigation). A screen that
 * only swaps a page on it, as the settings do, names that page's heading in the link's state. A
 * link that leads to one part of a screen names that part, as `focus`.
 */
export function useHeadingFocus(): void {
  const { pathname, state } = useLocation();
  const navigation = useNavigationType();
  const previous = useRef(pathname);
  // A show that got its name has a new address and is the same page.
  const samePage = navigation === 'REPLACE' && (state as { sameShow?: string } | null)?.sameShow !== undefined;
  const within = navigation === 'REPLACE' ? (state as { heading?: string } | null)?.heading : undefined;
  const asked = (state as { focus?: string } | null)?.focus;
  const target = asked ?? within;
  useEffect(() => {
    if (previous.current === pathname) return;
    previous.current = pathname;
    if (samePage) return;
    const focus = () => {
      const heading = document.querySelector<HTMLElement>(target ? `#${target}` : 'h1');
      heading?.focus();
      return heading !== null;
    };
    if (focus()) return;
    // A screen that still waits for what names it has no heading yet.
    const observer = new MutationObserver(() => {
      if (focus()) observer.disconnect();
    });
    observer.observe(document.body, { childList: true, subtree: true });
    return () => observer.disconnect();
  }, [pathname, samePage, target]);
}
