// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { checkContrast, contrast } from './design-contrast.mjs';

const design = (dark, light = '| `text` on `canvas` | 21.0 | AAA |') => `---
colors:
  canvas: "#000000"
  surface-1: "#111111"
  text: "#FFFFFF"
  faint: "#222222"
  tint: "#FFFFFF1F"
  light:
    canvas: "#FFFFFF"
    text: "#000000"
---

### Measured contrast

| Pair (dark) | Ratio | Passes |
|---|---|---|
${dark}

| Pair (light) | Ratio | Passes |
|---|---|---|
${light}
`;

it('measures black on white as 21', () => {
  expect(contrast([0, 0, 0], [255, 255, 255])).toBeCloseTo(21, 5);
});

describe('checkContrast', () => {
  it('accepts stated ratios, a blended background and a decorative pair', () => {
    const rows = [
      '| `text` on `canvas` / `surface-1` | 21.0 / 18.9 | AAA |',
      '| `text` on `tint` over `canvas` | 16.5 | AA |',
      '| `faint` on any surface | under 3 | Decorative only |',
    ];
    expect(checkContrast(design(rows.join('\n')))).toEqual([]);
  });

  it('catches a wrong ratio', () => {
    expect(checkContrast(design('| `text` on `canvas` | 20.0 | AAA |'))).toEqual([
      'dark: text on canvas is 21.0, the table says 20.0',
    ]);
  });

  it('catches a pair below the level of its row, however it is rounded', () => {
    expect(checkContrast(design('| `faint` on `canvas` | 1.3 | AA |'))).toEqual([
      'dark: faint on canvas is 1.32, below 4.5',
    ]);
  });

  it.each([
    ['| `text` on the canvas | 21.0 | AAA |', 'cannot read the pair'],
    ['| `glow` on `canvas` | 21.0 | AAA |', 'no colour token glow'],
    ['| `text` on `canvas` | 21.0 | Fine |', 'unknown level'],
    ['| `text` on `tint` | 1.0 | AAA |', 'needs "over"'],
    ['| `text` on `canvas` over `tint` | 21.0 | AAA |', 'see-through itself'],
  ])('refuses a row it cannot check: %s', (row, problem) => {
    expect(checkContrast(design(row))[0]).toContain(problem);
  });

  it('refuses a document with no table for a theme', () => {
    expect(checkContrast(design('| `text` on `canvas` | 21.0 | AAA |', ''))).toEqual(['no table for the light theme']);
  });
});
