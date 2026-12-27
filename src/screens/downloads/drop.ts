// SPDX-License-Identifier: GPL-3.0-or-later

/** Where a drawn row is, and which of the whole list it is. */
export interface Box {
  index: number;
  top: number;
  bottom: number;
}

/**
 * The place between the rows that `y` points at: before the first row whose middle is below it,
 * else after the last. `boxes` need not be in order, nor the whole list.
 */
export function dropAt(boxes: readonly Box[], y: number): { insert: number; y: number } {
  const rows = [...boxes].sort((a, b) => a.index - b.index);
  const before = rows.find((row) => y < (row.top + row.bottom) / 2);
  if (before) return { insert: before.index, y: before.top };
  const last = rows.at(-1);
  return last ? { insert: last.index + 1, y: last.bottom } : { insert: 0, y };
}

/** The place a row has once it is taken out at `from` and put back at the gap `insert`. */
export const placeFor = (from: number, insert: number) => (insert > from ? insert - 1 : insert);
