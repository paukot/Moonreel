// SPDX-License-Identifier: GPL-3.0-or-later
import type { ReactNode } from 'react';
import { cn } from './cn';
import { Mark } from './Mark';

/** A mark, one sentence and one action. */
export function EmptyState({
  message,
  action,
  size = 'lg',
}: {
  message: string;
  action: ReactNode;
  /** `sm` inside a part of a screen, `lg` for a whole one. */
  size?: 'sm' | 'lg';
}) {
  return (
    <div className="flex flex-col items-center gap-4 p-6 text-center wrap-anywhere">
      <Mark className={cn('text-text-muted', size === 'lg' ? 'size-24' : 'size-16')} />
      <p className="max-w-prose text-text-secondary">{message}</p>
      {action}
    </div>
  );
}
