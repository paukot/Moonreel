// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useLayoutEffect, useRef, type FocusEvent } from 'react';

/**
 * Whether the focus is within, or was when what had it was taken away. "Within" is as React's
 * tree has it and not the document's: the menu of something within is drawn elsewhere.
 * The handlers go on the element that holds it all.
 */
export function useHeldFocus() {
  const held = useRef(false);
  const arrivals = useRef(0);
  const handlers = {
    onFocus: () => {
      held.current = true;
      arrivals.current += 1;
    },
    onBlur: ({ target }: FocusEvent) => {
      const seen = arrivals.current;
      // A removal may blur too. A moment later what was removed is gone, and what was left by
      // choice is still there, with no focus having arrived within since.
      queueMicrotask(() => {
        if (target.isConnected && arrivals.current === seen) held.current = false;
      });
    },
  };
  return [held, handlers] as const;
}

/**
 * Gives the focus to `next` when what had it was taken away, such as the box with Retry once what
 * it asked for is there. The handlers go on what may be taken away; the caller stays.
 */
export function useFocusAfter(next: () => HTMLElement | null | undefined) {
  const [heldRef, holding] = useHeldFocus();
  useEffect(() => {
    // Nothing waits for a focus that has since gone elsewhere. In the capture phase, so that this
    // comes before `onFocus`, which takes the claim up again for what is within.
    const arrived = () => {
      heldRef.current = false;
    };
    document.addEventListener('focusin', arrived, true);
    return () => document.removeEventListener('focusin', arrived, true);
  }, [heldRef]);
  useLayoutEffect(() => {
    if (!heldRef.current || document.activeElement !== document.body) return;
    const target = next();
    if (!target) return;
    // Once: what is left of the focus later is not from here.
    heldRef.current = false;
    target.focus({ preventScroll: true });
  });
  return holding;
}
