// SPDX-License-Identifier: GPL-3.0-or-later
import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import { SCREENS } from './screens';
import { useScreenPreload } from './useScreenPreload';

const history = SCREENS.find(({ path }) => path === '/history')!;
const load = vi.spyOn(history, 'load');
beforeEach(() => load.mockClear());

function Links() {
  useScreenPreload();
  return (
    <>
      <a href="#/history?day=1">
        <span>History</span>
      </a>
      <a href="#/">Home</a>
      <a href="https://example.org/history">Elsewhere</a>
    </>
  );
}

it('loads the screen of a link that is pointed at or has the focus, and no other', () => {
  render(<Links />);

  fireEvent.pointerOver(screen.getByText('Home'));
  fireEvent.pointerOver(screen.getByText('Elsewhere'));
  expect(load).not.toHaveBeenCalled();

  fireEvent.pointerOver(screen.getByText('History'));
  expect(load).toHaveBeenCalledTimes(1);
  screen.getByRole('link', { name: 'History' }).focus();
  expect(load).toHaveBeenCalledTimes(2);
});
