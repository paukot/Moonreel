// SPDX-License-Identifier: GPL-3.0-or-later
import { useLayoutEffect, type RefObject } from 'react';

/**
 * Tells the page how tall a bar is, as a variable on the root element, so that what it would cover
 * keeps clear of it. The height follows the text size and the rows the bar needs.
 */
export function useHeightVariable(bar: RefObject<HTMLElement | null>, name: `--${string}`): void {
  useLayoutEffect(() => {
    const element = bar.current;
    if (!element) return;
    const { style } = document.documentElement;
    const tell = () => style.setProperty(name, `${element.offsetHeight}px`);
    const observer = new ResizeObserver(tell);
    observer.observe(element, { box: 'border-box' });
    tell();
    return () => {
      observer.disconnect();
      style.removeProperty(name);
    };
  }, [bar, name]);
}
