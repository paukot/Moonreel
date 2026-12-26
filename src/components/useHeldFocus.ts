// SPDX-License-Identifier: GPL-3.0-or-later
import { useRef, type FocusEvent } from 'react';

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
