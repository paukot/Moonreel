// SPDX-License-Identifier: GPL-3.0-or-later
import type { ReactNode } from 'react';
import { cn } from './cn';

/** A status, always as an icon and words. */
export function Badge({ icon, children, className }: { icon: ReactNode; children: ReactNode; className?: string }) {
  return (
    <span
      className={cn(
        'inline-flex max-w-full items-center gap-1 rounded-full bg-surface-4 px-2 py-1 text-caption text-text',
        className,
      )}
    >
      {icon}
      <span className="truncate">{children}</span>
    </span>
  );
}
