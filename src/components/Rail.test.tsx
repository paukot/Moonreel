// SPDX-License-Identifier: GPL-3.0-or-later
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createMemoryRouter } from 'react-router';
import { RouterProvider } from 'react-router/dom';
import { afterEach, expect, it, vi } from 'vitest';
import { expectAccessible } from '../test/axe';
import { ListSize } from './listSize';
import { Rail } from './Rail';

const items = Array.from({ length: 30 }, (_, at) => `Show ${at + 1}`);
/** Where the thirty cards end: each is 148 wide, 16 apart, seen through 500. */
const END = 30 * 148 + 29 * 16 - 500;

function draw() {
  const router = createMemoryRouter([
    {
      path: '/',
      element: (
        <ListSize.Provider value={{ width: 500, height: 400 }}>
          <Rail id="shows" title="Shows" items={items} keyOf={(item) => item}>
            {(item) => <button type="button">{item}</button>}
          </Rail>
        </ListSize.Provider>
      ),
    },
    { path: '/other', element: <p>Elsewhere</p> },
  ]);
  render(<RouterProvider router={router} />);
  return router;
}

const list = () => screen.getByRole('list', { name: 'Shows' });
const drawn = () =>
  within(list())
    .getAllByRole('listitem')
    .map((item) => item.getAttribute('aria-posinset'));
const scrollTo = (left: number) =>
  fireEvent.scroll(list().parentElement as HTMLElement, { target: { scrollLeft: left } });
const arrow = (name: string) => screen.queryByRole('button', { name });

// jsdom scrolls nothing and has neither call.
const scrolled = vi.fn();
Element.prototype.scrollIntoView = scrolled;
Element.prototype.scrollBy = () => {};
afterEach(() => scrolled.mockClear());

it('draws what is near the view, and offers an arrow only where there is more', async () => {
  draw();

  expect(drawn().length).toBeLessThan(12);
  expect(arrow('Scroll back')).toBeNull();
  expect(arrow('Scroll forward')).not.toBeNull();
  await expectAccessible();

  scrollTo(1640);
  expect(arrow('Scroll back')).not.toBeNull();
  expect(arrow('Scroll forward')).not.toBeNull();

  scrollTo(END);
  expect(arrow('Scroll back')).not.toBeNull();
  expect(arrow('Scroll forward')).toBeNull();
});

it('keeps the focused card while it is scrolled out of view', () => {
  draw();
  const first = screen.getByRole('button', { name: 'Show 1' });
  act(() => first.focus());

  scrollTo(1640);

  expect(screen.queryByRole('button', { name: 'Show 2' })).toBeNull();
  expect(document.activeElement).toBe(first);
});

it('stands where it was left when it is gone back to', async () => {
  const router = draw();
  scrollTo(1640);

  await act(() => router.navigate('/other'));
  await act(() => router.navigate(-1));

  expect(drawn()).toContain('11');
  expect(drawn()).not.toContain('1');
});

it('takes no focus to an arrow that is pressed, which may be gone a moment later', async () => {
  const user = userEvent.setup();
  draw();
  const first = screen.getByRole('button', { name: 'Show 1' });
  act(() => first.focus());

  await user.click(screen.getByRole('button', { name: 'Scroll forward' }));

  expect(document.activeElement).toBe(first);
});

it('brings the card that takes the focus into view', async () => {
  const user = userEvent.setup();
  draw();

  await user.tab();

  expect(scrolled).toHaveBeenLastCalledWith({ block: 'nearest', inline: 'nearest' });
  expect(scrolled.mock.contexts.at(-1)).toBe(within(list()).getAllByRole('listitem')[0]);
});
