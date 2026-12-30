// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import { opening } from './opening';

const long =
  'The keeper counts the ships and writes each of them down before the night is over and the light goes out, as it has in every winter since the first of them was built, and nobody has ever asked what the numbers are for or who reads them. ';

it('keeps the whole sentences that fit', () => {
  expect(opening(`One light.\n\nOne keeper, who stays all winter. ${long}`)).toBe(
    'One light. One keeper, who stays all winter.',
  );
  expect(opening('One light.')).toBe('One light.');
});

it('leaves a first sentence that is too long as it is, with what follows', () => {
  const sentence = `${long.trimEnd().slice(0, -1)}, and nobody on the mainland knows of it.`;
  expect(opening(`${sentence} Then day comes.`)).toBe(`${sentence} Then day comes.`);
  expect(opening('  ')).toBe('');
});

it.each([
  'Mr. Tanaka',
  'A quiet student moves in with his strange uncle, Dr. Tanaka',
  'Monkey D. Luffy',
  'In 2050 A.D. Tokyo',
])('does not end a sentence at the point of "%s"', (start) => {
  const sentence = `${start} counts the ships, and ${long.trimEnd()}`;
  expect(opening(sentence)).toBe(sentence);
  expect(opening(`One light. ${sentence}`)).toBe('One light.');
});

it('keeps a text that ends in an abbreviation', () => {
  expect(opening('One light. Kept by Tanaka Jr.')).toBe('One light. Kept by Tanaka Jr.');
});
