// SPDX-License-Identifier: GPL-3.0-or-later
/** The room a card takes in a list that draws only what is near the view. */
export interface CardSize {
  width: number;
  height: number;
  /** At least: a grid spreads what is left of a row over its gaps. */
  gap: number;
  /** Where the arrows of a row stand: at the middle of its pictures. */
  arrows: string;
}

/** A poster card of the usual size. */
export const CARD: CardSize = { width: 148, height: 294, gap: 16, arrows: 'top-24' };

/** A card with its poster at the side. */
export const WIDE_CARD: CardSize = { width: 320, height: 120, gap: 16, arrows: 'inset-y-0 my-auto' };
