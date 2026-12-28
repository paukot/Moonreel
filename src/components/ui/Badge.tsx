// SPDX-License-Identifier: GPL-3.0-or-later
import type { ReactNode } from 'react';
import { cn } from './cn';

/** A status, always as an icon and words. */
export function Badge({
  icon,
  children,
  tone = 'default',
  className,
}: {
  icon: ReactNode;
  children: ReactNode;
  tone?: 'default' | 'accent';
  className?: string;
}) {
  return (
    <span
      className={cn(
        'inline-flex max-w-full items-center gap-1 rounded-full px-2 py-1 text-caption',
        tone === 'accent' ? 'bg-accent font-medium text-on-accent' : 'bg-surface-4 text-text',
        className,
      )}
    >
      {icon}
      <span className="truncate">{children}</span>
    </span>
  );
}
