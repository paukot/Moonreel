// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { bringIntoView } from './intoView';

const scrolled = vi.fn();
beforeEach(() => {
  // jsdom has none.
  Element.prototype.scrollIntoView = scrolled;
});
afterEach(() => vi.restoreAllMocks());

// There is no layout here, so it is said what each element measures: a card of 294 with 164 around it.
it.each([
  { seen: 700, block: 'nearest' },
  // It would fit if the bars were left out of the sum.
  { seen: 600, block: 'center' },
])('shows a focused card whole where $seen px are seen of the screen', async ({ seen, block }) => {
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(294);
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 900, seen + 80));
  render(
    <main style={{ scrollPaddingTop: '80px' }}>
      <div style={{ scrollMarginTop: '164px', scrollMarginBottom: '164px' }} onFocus={bringIntoView}>
        <button type="button">Card</button>
      </div>
    </main>,
  );

  await userEvent.setup().tab();

  expect(document.activeElement).toBe(screen.getByRole('button'));
  expect(scrolled).toHaveBeenLastCalledWith({ block, inline: 'nearest' });
});
