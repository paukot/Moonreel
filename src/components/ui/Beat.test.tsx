// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen } from '@testing-library/react';
import { expect, it } from 'vitest';
import { Beat } from './Beat';

it('gives a beat when its count changes, and none when it first appears', () => {
  const { rerender } = render(<Beat of={3}>3</Beat>);
  expect(screen.getByText('3').className).not.toContain('animate-beat');
  rerender(<Beat of={3}>3</Beat>);
  expect(screen.getByText('3').className).not.toContain('animate-beat');
  rerender(<Beat of={4}>4</Beat>);
  const once = screen.getByText('4');
  expect(once.className).toContain('animate-beat');
  rerender(<Beat of={3}>3</Beat>);
  expect(screen.getByText('3').className).toContain('animate-beat');
  expect(screen.getByText('3')).not.toBe(once);
});
