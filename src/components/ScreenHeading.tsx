// SPDX-License-Identifier: GPL-3.0-or-later
import type { ReactNode } from 'react';
import { cn } from './ui/cn';

/** The one `h1` of a screen. Focus lands on it when the screen is opened. */
export function ScreenHeading({
  children,
  display,
  quiet,
}: {
  children: ReactNode;
  display?: boolean;
  /** For a screen that shows no heading: it is read, and not seen. */
  quiet?: boolean;
}) {
  return (
    <h1
      tabIndex={-1}
      // `display` is the title of a show on its page (DESIGN.md, Typography).
      className={
        quiet ? 'sr-only' : cn('w-fit max-w-full rounded-sm wrap-anywhere', display ? 'text-display' : 'text-title-lg')
      }
    >
      {children}
    </h1>
  );
}
