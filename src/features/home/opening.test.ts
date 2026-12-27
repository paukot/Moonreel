// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import { opening } from './opening';

const long =
  'The keeper counts the ships and writes each of them down before the night is over and the light goes out. ';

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
