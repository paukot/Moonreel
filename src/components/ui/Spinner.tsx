// SPDX-License-Identifier: GPL-3.0-or-later
import { LoaderCircle } from 'lucide-react';
import { cn } from './cn';

/** Decorative: whoever shows it says what is busy, with `aria-busy` or text. */
export function Spinner({ className }: { className?: string }) {
  return <LoaderCircle className={cn('animate-spin', className)} />;
}
