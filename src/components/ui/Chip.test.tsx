// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { ChipGroup, RemovableChip } from './Chip';

const OPTIONS = [
  { value: 'action', label: 'Action' },
  { value: 'drama', label: 'Drama' },
  { value: 'sports', label: 'Sports', disabled: true },
  { value: 'mystery', label: 'Mystery' },
] as const;
type Genre = (typeof OPTIONS)[number]['value'];

function Genres({ multiple }: { multiple?: boolean }) {
  const [value, setValue] = useState<Genre[]>([]);
  return <ChipGroup label="Genres" options={OPTIONS} value={value} onChange={setValue} multiple={multiple} />;
}

const pressed = () => screen.queryAllByRole('button', { pressed: true }).map((chip) => chip.textContent);
const press = (name: string) => userEvent.click(screen.getByRole('button', { name }));

it('selects one at a time, and none again', async () => {
  render(<Genres />);
  expect(screen.getByRole('group', { name: 'Genres' })).toBeDefined();

  await press('Action');
  expect(pressed()).toEqual(['Action']);
  await press('Drama');
  expect(pressed()).toEqual(['Drama']);
  await expectAccessible();
  await press('Drama');
  expect(pressed()).toEqual([]);
});

it('selects several where that is allowed', async () => {
  render(<Genres multiple />);

  await press('Mystery');
  await press('Action');
  expect(pressed()).toEqual(['Action', 'Mystery']);
  await press('Mystery');
  expect(pressed()).toEqual(['Action']);
});

it('is one stop for the Tab key, with the arrow keys inside it', async () => {
  const user = userEvent.setup();
  render(
    <>
      <Genres multiple />
      <button type="button">After</button>
    </>,
  );

  await user.tab();
  expect(document.activeElement?.textContent).toBe('Action');
  await user.keyboard('{ArrowRight} ');
  expect(pressed()).toEqual(['Drama']);
  await user.tab();
  expect(document.activeElement?.textContent).toBe('After');
});

it('does not take a press on a choice that is off', () => {
  render(<Genres multiple />);

  expect(screen.getByRole<HTMLButtonElement>('button', { name: 'Sports' }).disabled).toBe(true);
});

it('is taken away by a press, and says what that does', async () => {
  const onRemove = vi.fn();
  render(
    <RemovableChip removeLabel="Remove the filter Action" onRemove={onRemove}>
      Action
    </RemovableChip>,
  );
  await expectAccessible();

  await press('Remove the filter Action');

  expect(onRemove).toHaveBeenCalledOnce();
});
