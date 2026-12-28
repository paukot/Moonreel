// SPDX-License-Identifier: GPL-3.0-or-later
import { describe, expect, it } from 'vitest';
import { findNextFocusable, type Rect, type SpatialCandidate } from './spatial';

const box = (left: number, top: number, width = 100, height = 100): Rect => ({
  left,
  top,
  right: left + width,
  bottom: top + height,
  width,
  height,
});

describe('findNextFocusable', () => {
  const grid: SpatialCandidate<string>[] = [
    { item: 'a1', rect: box(0, 0) },
    { item: 'a2', rect: box(120, 0) },
    { item: 'a3', rect: box(240, 0) },
    { item: 'b1', rect: box(0, 120) },
    { item: 'b2', rect: box(120, 120) },
    { item: 'b3', rect: box(240, 120) },
  ];

  it('moves in all four directions on a poster grid', () => {
    const center = grid[4]!;
    const others = grid.filter((c) => c !== center);

    expect(findNextFocusable(center.rect, others, 'up')?.item).toBe('a2');
    expect(findNextFocusable(center.rect, others, 'left')?.item).toBe('b1');
    expect(findNextFocusable(center.rect, others, 'right')?.item).toBe('b3');
    expect(findNextFocusable(center.rect, others, 'down')).toBeNull();
  });

  it('prefers overlapping cross-axis alignment over a closer diagonal element', () => {
    const current = box(0, 0, 100, 100);
    const aligned = { item: 'aligned', rect: box(0, 180, 100, 100) };
    const diagonal = { item: 'diagonal', rect: box(150, 120, 100, 100) };

    expect(findNextFocusable(current, [diagonal, aligned], 'down')?.item).toBe('aligned');
  });

  it('breaks equal scores by earlier DOM order', () => {
    const current = box(100, 0, 100, 100);
    const first = { item: 'first', rect: box(0, 120, 100, 100) };
    const second = { item: 'second', rect: box(200, 120, 100, 100) };

    expect(findNextFocusable(current, [first, second], 'down')?.item).toBe('first');
  });

  it('ignores zero-sized hidden candidates and does not wrap around', () => {
    const current = box(0, 0, 100, 100);
    const hidden = { item: 'hidden', rect: box(120, 0, 0, 0) };

    expect(findNextFocusable(current, [hidden], 'right')).toBeNull();
    expect(findNextFocusable(current, grid, 'up')).toBeNull();
  });
});
