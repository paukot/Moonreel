// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { Pagination } from './Pagination';

const read = () =>
  [
    ...within(screen.getByRole('navigation', { name: 'Pages' })).getByRole('button', { current: 'page' }).parentElement!
      .children,
  ]
    .slice(1, -1)
    .map((one) => one.textContent);

it.each([
  [1, 3, ['1', '2', '3']],
  [4, 7, ['1', '2', '3', '4', '5', '6', '7']],
  [1, 12, ['1', '2', '3', '4', '5', '…', '12']],
  [4, 12, ['1', '2', '3', '4', '5', '…', '12']],
  [5, 12, ['1', '…', '4', '5', '6', '…', '12']],
  [8, 12, ['1', '…', '7', '8', '9', '…', '12']],
  [9, 12, ['1', '…', '8', '9', '10', '11', '12']],
  [12, 12, ['1', '…', '8', '9', '10', '11', '12']],
])('keeps its places at page %i of %i', (page, pages, places) => {
  render(<Pagination label="Pages" page={page} pages={pages} onPage={() => {}} />);
  expect(read()).toEqual(places);
  expect(screen.getByRole('button', { current: 'page' }).textContent).toBe(String(page));
});

it('turns to the next, the previous and a named page, and ends at both ends', async () => {
  const turn = vi.fn();
  const { rerender } = render(<Pagination label="Pages" page={1} pages={3} onPage={turn} />);
  expect(screen.getByRole<HTMLButtonElement>('button', { name: 'Previous page' }).disabled).toBe(true);
  await userEvent.click(screen.getByRole('button', { name: 'Next page' }));
  await userEvent.click(screen.getByRole('button', { name: 'Page 3' }));
  expect(turn.mock.calls).toEqual([[2], [3]]);
  await expectAccessible();

  rerender(<Pagination label="Pages" page={3} pages={3} onPage={turn} />);
  expect(screen.getByRole<HTMLButtonElement>('button', { name: 'Next page' }).disabled).toBe(true);
  await userEvent.click(screen.getByRole('button', { name: 'Previous page' }));
  expect(turn).toHaveBeenLastCalledWith(2);
});

it('is not there for one page', () => {
  render(<Pagination label="Pages" page={1} pages={1} onPage={() => {}} />);
  expect(screen.queryByRole('navigation')).toBeNull();
});
