// SPDX-License-Identifier: GPL-3.0-or-later
import { cn } from './cn';

/** A shape in the place of what is loading. Its size comes from `className`. */
export function Skeleton({ className }: { className?: string }) {
  return (
    <div
      aria-hidden="true"
      className={cn(
        'relative overflow-hidden rounded-sm bg-surface-3',
        'after:absolute after:inset-0 after:animate-shimmer after:bg-linear-to-r after:from-transparent after:via-surface-4 after:to-transparent',
        className,
      )}
    />
  );
}
