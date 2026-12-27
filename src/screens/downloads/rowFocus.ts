// SPDX-License-Identifier: GPL-3.0-or-later
// Where the focus goes after a question about a row of a list (docs/14, Spatial navigation).

const find = (selector: string) => document.querySelector<HTMLElement>(selector);

/** Where the row of what asks stands, to be taken before the question is put. */
export const placeOf = (asker: string) =>
  Number(find(asker)?.closest('[aria-posinset]')?.getAttribute('aria-posinset') ?? 1);

/** What asked, or, once its row has gone, the row that took its place, or else the heading. */
export function focusBack(asker: string, place: number): HTMLElement | null {
  const size = Number(find('[aria-setsize]')?.getAttribute('aria-setsize') ?? 0);
  return find(asker) ?? find(`[aria-posinset="${Math.min(place, size)}"] button`) ?? find('h1');
}
