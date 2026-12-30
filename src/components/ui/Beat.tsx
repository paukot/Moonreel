// SPDX-License-Identifier: GPL-3.0-or-later
import { useState, type ComponentProps } from 'react';
import { cn } from './cn';

/** What shows a count: it gives one beat when the count changes, and none when it first appears. */
export function Beat({ of, className, ...props }: ComponentProps<'span'> & { of: number }) {
  const [seen, setSeen] = useState({ of, beats: 0 });
  if (seen.of !== of) setSeen({ of, beats: seen.beats + 1 });
  return (
    // A new element for each beat, so that one begins anew before the last is over.
    <span {...props} key={seen.beats} className={cn('inline-block', seen.beats > 0 && 'animate-beat', className)} />
  );
}
