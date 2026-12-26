// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useLayoutEffect, useRef, type RefObject } from 'react';
import { useLocation, useNavigationType } from 'react-router';

/**
 * A new screen starts at its top, and Back finds the scroll position it left (docs/02, Shared
 * states). The router's own restoration moves the window, not an area inside it.
 */
export function useScrollRestoration(area: RefObject<HTMLElement | null>): void {
  const { key } = useLocation();
  const navigation = useNavigationType();
  const positions = useRef(new Map<string, number>());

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
      if (area.current) area.current.scrollTop = 0;
      return;
    }
    const top = positions.current.get(key) ?? 0;
    // After the screen has measured its lists, which gives the area its height.
    const frame = requestAnimationFrame(() => {
      if (area.current) area.current.scrollTop = top;
    });
    return () => cancelAnimationFrame(frame);
  }, [area, key, navigation]);
}
