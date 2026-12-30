// SPDX-License-Identifier: GPL-3.0-or-later
import { vi } from 'vitest';

/** Puts every element where its `data-box="left top width height"` says, which jsdom cannot. */
export function layOut(): void {
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
    const [left = 0, top = 0, width = 0, height = 0] = (this.getAttribute('data-box') ?? '').split(' ').map(Number);
    return new DOMRect(left, top, width, height);
  });
}
