// SPDX-License-Identifier: GPL-3.0-or-later
import { Meter } from '@base-ui/react/meter';
import { cn } from './cn';

/** One amount beside others of its kind: a bar for it, and always the number in words. */
export function StatBar({
  label,
  value,
  max,
  text,
  mark,
}: {
  label: string;
  value: number;
  /** What a full bar stands for: the largest of the group, or all of it. */
  max: number;
  /** The value as it is read, with its unit: "1,204 episodes". */
  text: string;
  /** Sets this one apart and says why, such as "Your score". */
  mark?: string;
}) {
  return (
    <Meter.Root
      value={value}
      // Nothing to compare with is an empty bar, not a division by nothing.
      max={max > 0 ? max : 1}
      getAriaValueText={() => (mark ? `${text}, ${mark}` : text)}
      className="flex w-full flex-col gap-1"
    >
      <span className="flex flex-wrap items-baseline justify-between gap-x-4 text-body">
        <span className="flex min-w-0 flex-wrap items-baseline gap-x-3">
          <Meter.Label className="min-w-0 wrap-anywhere text-text">{label}</Meter.Label>
          {mark && <span className="text-caption text-accent">{mark}</span>}
        </span>
        <span className="ms-auto min-w-0 text-numeric wrap-anywhere text-text-secondary">{text}</span>
      </span>
      <Meter.Track className="block h-2 overflow-hidden rounded-full bg-surface-3">
        <Meter.Indicator className={cn('block h-full rounded-full', mark ? 'bg-accent' : 'bg-text-secondary')} />
      </Meter.Track>
    </Meter.Root>
  );
}
