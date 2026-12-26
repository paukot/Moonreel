// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import { cn } from './cn';

it('keeps a size beside a colour, and lets a later one of the same kind win', () => {
  expect(cn('text-label text-on-accent')).toBe('text-label text-on-accent');
  expect(cn('text-label', 'text-body-lg')).toBe('text-body-lg');
  expect(cn('shadow-raised', 'shadow-dialog')).toBe('shadow-dialog');
});
