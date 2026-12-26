// SPDX-License-Identifier: GPL-3.0-or-later
import { Progress } from '@base-ui/react/progress';
import { cn } from './cn';

export function ProgressBar({ value, label, className }: { value: number; label: string; className?: string }) {
  return (
    // From 0 to 1, shown and read out as a percentage.
    <Progress.Root value={Math.round(value * 100)} aria-label={label} className={cn('block w-full', className)}>
      <Progress.Track className="block h-1 overflow-hidden rounded-full bg-text-muted/50">
        <Progress.Indicator className="block h-full bg-accent" />
      </Progress.Track>
    </Progress.Root>
  );
}
