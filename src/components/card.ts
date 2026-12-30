// SPDX-License-Identifier: GPL-3.0-or-later
/** The room a card takes in a list that draws only what is near the view. */
export interface CardSize {
  width: number;
  height: number;
  /** At least: a grid spreads what is left of a row over its gaps. */
  gap: number;
}

/** A poster card of the usual size. */
export const CARD: CardSize = { width: 148, height: 294, gap: 16 };
