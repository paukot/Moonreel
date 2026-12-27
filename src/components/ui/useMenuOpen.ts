// SPDX-License-Identifier: GPL-3.0-or-later
import { useState } from 'react';

/** What a menu acts on. */
export type Subject = string | number;

/**
 * Whether a menu is open. Where what it acts on changes while it is, it closes: the next press
 * would do to one thing what was meant for another. What opened it stays, and has the focus again.
 */
export function useMenuOpen(subject: Subject | undefined) {
  const [open, setOpen] = useState(false);
  const [before, setBefore] = useState(subject);
  if (before !== subject) {
    setBefore(subject);
    setOpen(false);
  }
  return { open, onOpenChange: (next: boolean) => setOpen(next) };
}
