// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useLayoutEffect, useRef, type RefObject } from 'react';
import { useLocation, useNavigationType } from 'react-router';

const scrollTo = (element: HTMLElement | null, top: number) => {
  if (element) element.scrollTop = top;
};

/**
 * A new screen starts at its top, and Back finds the scroll position it left (docs/02, Shared
 * states). The router's own restoration moves the window, not an area inside it.
 */
export function useScrollRestoration(area: RefObject<HTMLElement | null>): void {
  const { key, state } = useLocation();
  const navigation = useNavigationType();
  const positions = useRef(new Map<string, number>());
  // A show that got its name has a new address and is the same page.
  const samePage = navigation === 'REPLACE' && (state as { sameShow?: string } | null)?.sameShow !== undefined;

  useEffect(() => {
    const element = area.current;
    if (!element) return;
    const events = new AbortController();
    element.addEventListener('scroll', () => positions.current.set(key, element.scrollTop), {
      signal: events.signal,
      passive: true,
    });
    return () => events.abort();
  }, [area, key]);

  useLayoutEffect(() => {
    if (navigation !== 'POP') {
      // At once, so that a screen which scrolls to a part of itself has the last word.
      if (samePage) positions.current.set(key, area.current?.scrollTop ?? 0);
      else scrollTo(area.current, 0);
      return;
    }
    const top = positions.current.get(key) ?? 0;
    // After the screen has measured its lists, which gives the area its height.
    const frame = requestAnimationFrame(() => {
      scrollTo(area.current, top);
    });
    return () => cancelAnimationFrame(frame);
  }, [area, key, navigation, samePage]);
}
