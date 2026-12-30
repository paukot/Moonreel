// SPDX-License-Identifier: GPL-3.0-or-later
import design from '../../DESIGN.md?raw';
import { expect, it } from 'vitest';
import { fitCards } from './cardRoom';
import { PREVIEW_FROM_REM } from './ui/previewStore';

const rules = { cards: 6, least: 160, most: 240, gap: 16, peek: 0.35 };
/** How much of the room the cards of a row take: the whole ones, their gaps and the part of the next. */
const taken = (count: number, width: number) => count * (width + 16) + width * 0.35;

it.each([
  // Room, the cards in a row, and why.
  [1216, 6], // As many as the class asks for.
  [900, 4], // Fewer, or they would be too narrow.
  [2160, 9], // More, or they would be too wide.
])('shows whole cards and a part of the next one in %i pixels', (room, count) => {
  const fit = fitCards(room, rules, true);

  expect(fit.count).toBe(count);
  expect(taken(fit.count, fit.width)).toBeCloseTo(room);
  expect(fit.width).toBeGreaterThanOrEqual(rules.least);
  expect(fit.width).toBeLessThanOrEqual(rules.most);
});

it('fills a grid from edge to edge', () => {
  const { count, width } = fitCards(1216, rules, false);
  expect(count).toBe(6);
  expect(count * width + (count - 1) * 16).toBeCloseTo(1216);
});

it('has one card in a room too small for any, and none of a negative width', () => {
  expect(fitCards(100, rules, true).count).toBe(1);
  expect(fitCards(0, rules, true)).toEqual({ count: 1, width: 0 });
});

it('has room for previews from the layout that DESIGN.md calls sm', () => {
  expect(design).toMatch(new RegExp(`^ +sm: ${PREVIEW_FROM_REM * 16}px$`, 'm'));
});
