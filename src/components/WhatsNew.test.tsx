// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import type { ChangelogEntry } from '../../scripts/changelog.mjs';
import { expectAccessible } from '../test/axe';
import { WhatsNew } from './WhatsNew';

const entry = (version: string | undefined, date: string, point: string): ChangelogEntry => ({
  ...(version !== undefined && { version }),
  date,
  intro: [],
  sections: [{ kind: 'fixed', points: [point] }],
});

it('shows the newest entry, and each older one when asked', async () => {
  const user = userEvent.setup();
  render(<WhatsNew entries={[entry('0.2.0', '2027-04-01', 'Newest'), entry(undefined, '2027-03-01', 'Older')]} />);

  screen.getByRole('heading', { level: 3, name: '0.2.0 April 1, 2027' });
  screen.getByText('Newest');
  expect(screen.queryByText('Older')).toBeNull();
  const older = screen.getByRole('button', { name: 'March 1, 2027' });
  expect(older.getAttribute('aria-expanded')).toBe('false');

  await user.click(older);

  expect(older.getAttribute('aria-expanded')).toBe('true');
  screen.getByText('Older');
  await expectAccessible();
});

it('sets what changed apart from what is said about it', () => {
  render(<WhatsNew entries={[entry('0.2.0', '2027-04-01', 'A queue. Play next adds to it, as does 1.5 more. So.')]} />);

  screen.getByText('A queue.');
  screen.getByText('Play next adds to it, as does 1.5 more. So.');
});

it('offers nothing older where there is one entry', () => {
  render(<WhatsNew entries={[entry(undefined, '2027-03-01', 'Only')]} />);

  screen.getByText('Only');
  expect(screen.queryByRole('list', { name: 'Earlier changes' })).toBeNull();
});

it('says when nothing is listed', () => {
  render(<WhatsNew entries={[]} />);

  screen.getByText('No changes are listed yet.');
});

it('holds many entries with long words', () => {
  const long = 'Donaudampfschifffahrtsgesellschaftskapitänsmützenhalter '.repeat(20);
  render(<WhatsNew entries={Array.from({ length: 40 }, (_, at) => entry(`0.${40 - at}.0`, '2027-03-01', long))} />);

  expect(screen.getAllByRole('button')).toHaveLength(39);
});
