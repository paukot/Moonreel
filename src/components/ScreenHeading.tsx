// SPDX-License-Identifier: GPL-3.0-or-later
import type { ReactNode } from 'react';

/** The one `h1` of a screen. Focus lands on it when the screen is opened. */
export function ScreenHeading({ children }: { children: ReactNode }) {
  return (
    <h1 tabIndex={-1} className="w-fit max-w-full rounded-sm text-title-lg wrap-anywhere">
      {children}
    </h1>
  );
}
