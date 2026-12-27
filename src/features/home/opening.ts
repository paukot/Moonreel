// SPDX-License-Identifier: GPL-3.0-or-later
/** About two lines of the text column, in characters. */
const ROOM = 140;

/**
 * The first sentences of a synopsis that fit in two lines, so that it does not stop in the
 * middle of one. A first sentence that is too long is left whole, for the page to cut.
 */
export function opening(synopsis: string): string {
  const text = synopsis.replace(/\s+/g, ' ').trim();
  let kept = '';
  // AniList writes it in English.
  for (const { segment } of new Intl.Segmenter('en', { granularity: 'sentence' }).segment(text)) {
    if ((kept + segment).trimEnd().length > ROOM) break;
    kept += segment;
  }
  return kept.trimEnd() || text;
}
