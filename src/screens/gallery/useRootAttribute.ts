// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect } from 'react';

/**
 * Holds `data-<name>` on the root element while the caller is mounted, against the app's own
 * writes, and puts back what was there. On the root, so that portalled layers follow too.
 */
export function useRootAttribute(name: 'theme' | 'input', value: string | undefined): void {
  useEffect(() => {
    if (value === undefined) return;
    const root = document.documentElement;
    const before = root.dataset[name];
    const hold = () => {
      if (root.dataset[name] !== value) root.dataset[name] = value;
    };
    hold();
    const observer = new MutationObserver(hold);
    observer.observe(root, { attributeFilter: [`data-${name}`] });
    return () => {
      observer.disconnect();
      if (before === undefined) delete root.dataset[name];
      else root.dataset[name] = before;
    };
  }, [name, value]);
}
