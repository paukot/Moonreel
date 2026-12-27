// SPDX-License-Identifier: GPL-3.0-or-later
import type { ReactNode } from 'react';
import { cn } from './cn';

/** The moon of the empty states (DESIGN.md, Shapes): one path, drawn in the text colour. */
export function Crescent({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 64 64" aria-hidden="true" className={className} fill="currentColor">
      <path d="M38 6.7A26 26 0 1 0 57.3 40 21 21 0 0 1 38 6.7Z" />
    </svg>
  );
}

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
      <Crescent className={cn('text-text-muted', size === 'lg' ? 'size-24' : 'size-16')} />
      <p className="max-w-prose text-text-secondary">{message}</p>
      {action}
    </div>
  );
}
