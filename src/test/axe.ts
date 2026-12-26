// SPDX-License-Identifier: GPL-3.0-or-later
import axe from 'axe-core';
import { expect } from 'vitest';

/** Fails on an accessibility problem in `node`, the whole page unless said otherwise. */
export async function expectAccessible(node: Element = document.body): Promise<void> {
  const { violations } = await axe.run(node, {
    rules: {
      // jsdom has no colours or layout. `npm run design:contrast` covers contrast.
      'color-contrast': { enabled: false },
      // About the landmarks of a whole page; a component on its own has none.
      region: { enabled: false },
    },
  });
  expect(violations.map((violation) => `${violation.id}: ${violation.nodes.map((n) => n.html).join(' ')}`)).toEqual([]);
}
