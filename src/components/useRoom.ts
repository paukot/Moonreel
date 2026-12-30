// SPDX-License-Identifier: GPL-3.0-or-later
import { use, useLayoutEffect, useRef, useState } from 'react';
import { ListSize } from './listSize';

/** The width of an element in rem, for a page that is another one where there is more room. */
export function useRoom<E extends HTMLElement>() {
  const ref = useRef<E>(null);
  const given = use(ListSize);
  const [width, setWidth] = useState(given?.width ?? 0);
  useLayoutEffect(() => {
    const element = ref.current;
    if (!element || given) return undefined;
    const measure = () => setWidth(element.clientWidth);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [given]);
  const rem = parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
  return [ref, width / rem] as const;
}
