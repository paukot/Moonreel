// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { SearchField } from './SearchField';

function Field({ suggestions = [], onPick }: { suggestions?: string[]; onPick?: (picked: string) => void }) {
  const [text, setText] = useState('');
  return (
    <SearchField
      id="search"
      label="Search"
      placeholder="Search for a show"
      value={text}
      onValueChange={setText}
      suggestions={suggestions}
      suggestionsLabel="Recent searches"
      onPick={(picked) => onPick?.(picked)}
    />
  );
}

const field = () => screen.getByRole<HTMLInputElement>('combobox', { name: 'Search' });

it('is a field with nothing under it until it is used', async () => {
  render(<Field suggestions={['lantern']} />);

  expect(screen.queryByRole('listbox')).toBeNull();
  await expectAccessible();
});

it('offers what was searched before, and takes one with the keyboard', async () => {
  const onPick = vi.fn();
  const user = userEvent.setup();
  render(<Field suggestions={['lantern', 'paper harbour']} onPick={onPick} />);

  await user.click(field());
  await screen.findByRole('listbox', { name: 'Recent searches' });
  expect(screen.getAllByRole('option')).toHaveLength(2);
  await expectAccessible();

  await user.keyboard('{ArrowDown}');
  expect(field().getAttribute('aria-activedescendant')).toBe(screen.getAllByRole('option')[0].id);
  await expectAccessible();
  await user.keyboard('{Enter}');

  expect(onPick).toHaveBeenCalledWith('lantern');
});

it('has no list to open where nothing was searched', async () => {
  const user = userEvent.setup();
  render(<Field />);

  await user.type(field(), 'tide');

  expect(screen.queryByRole('listbox')).toBeNull();
  await expectAccessible();
});

it('keeps its text through every Escape', async () => {
  const user = userEvent.setup();
  render(<Field suggestions={['lantern']} />);

  await user.type(field(), 'tide');
  await screen.findByRole('listbox');
  await user.keyboard('{Escape}');
  expect(screen.queryByRole('listbox')).toBeNull();
  await user.keyboard('{Escape}');

  expect(field().value).toBe('tide');
});
