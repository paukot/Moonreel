// SPDX-License-Identifier: GPL-3.0-or-later
import type { ReactNode } from 'react';
import { cn } from './ui/cn';

/** The one `h1` of a screen. Focus lands on it when the screen is opened. */
export function ScreenHeading({ children, display }: { children: ReactNode; display?: boolean }) {
  return (
    <h1
      tabIndex={-1}
      // `display` is the title of a show on its page (DESIGN.md, Typography).
      className={cn('w-fit max-w-full rounded-sm wrap-anywhere', display ? 'text-display' : 'text-title-lg')}
    >
      {children}
    </h1>
  );
}
