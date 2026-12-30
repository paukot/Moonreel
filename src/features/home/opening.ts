// SPDX-License-Identifier: GPL-3.0-or-later
/** About three lines of the text column, in characters. */
const ROOM = 210;

/** A point that ends no sentence, though a capital follows: "Dr. Tanaka", "Monkey D. Luffy". */
const ABBREVIATED = /(?:^|\P{L})(?:Mrs?|Ms|Dr|St|Prof|Jr|Sr|vs|No|\p{L})\.\s*$/u;

function sentences(text: string): string[] {
  const found: string[] = [];
  let begun = '';
  // AniList writes it in English.
  for (const { segment } of new Intl.Segmenter('en', { granularity: 'sentence' }).segment(text)) {
    begun += segment;
    if (ABBREVIATED.test(begun)) continue;
    found.push(begun);
    begun = '';
  }
  return begun ? [...found, begun] : found;
}

/**
 * The first sentences of a synopsis that fit in three lines, so that it does not stop in the
 * middle of one. A first sentence that is too long is left whole, for the page to cut.
 */
export function opening(synopsis: string): string {
  const text = synopsis.replace(/\s+/g, ' ').trim();
  let kept = '';
  for (const sentence of sentences(text)) {
    if ((kept + sentence).trimEnd().length > ROOM) break;
    kept += sentence;
  }
  return kept.trimEnd() || text;
}
