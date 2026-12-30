// SPDX-License-Identifier: GPL-3.0-or-later
import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../test/axe';
import { Billboard, type BillboardProps } from './Billboard';

const SHOWS = ['The Lantern Keeper', 'Tide Tables', 'Signal Fire'];
const picture = (name: string) => ({ src: `${name}.webp` });

function draw(more: Partial<BillboardProps> = {}) {
  const onTurn = vi.fn();
  const props: BillboardProps = {
    title: SHOWS[0]!,
    banner: picture('wide'),
    poster: picture('poster'),
    facts: ['TV', '2026'],
    synopsis: 'A keeper stays with the light.',
    action: { label: 'Resume episode 2', plays: true, onClick: vi.fn() },
    onMore: vi.fn(),
    list: <button type="button">List</button>,
    shows: SHOWS,
    at: 0,
    onTurn,
    ...more,
  };
  const { rerender } = render(<Billboard {...props} />);
  return { onTurn, props, again: (next: Partial<BillboardProps>) => rerender(<Billboard {...props} {...next} />) };
}

const button = (name: string) => screen.getByRole('button', { name });
const images = () => [...document.querySelectorAll('img')].map((image) => image.getAttribute('src'));

it('names its show, says what is known of it and offers what can be done', async () => {
  const { props } = draw();
  const user = userEvent.setup();

  const region = screen.getByRole('region', { name: SHOWS[0] });
  expect(region.textContent).toContain('A keeper stays with the light.');
  await user.click(button('Resume episode 2'));
  await user.click(button('More info'));
  expect(props.action.onClick).toHaveBeenCalledTimes(1);
  expect(props.onMore).toHaveBeenCalledTimes(1);
  await expectAccessible();
});

it('turns to the next and the one before, around both ends, and to a show by its mark', async () => {
  const { onTurn, again } = draw();
  const user = userEvent.setup();

  await user.click(button('Next show'));
  await user.click(button('Previous show'));
  again({ at: 2 });
  await user.click(button('Next show'));
  await user.click(button('Tide Tables'));

  expect(onTurn.mock.calls).toEqual([[1], [2], [0], [1]]);
  expect(button('Signal Fire').getAttribute('aria-current')).toBe('true');
});

it('has the marks for the pointer only', async () => {
  draw();
  const user = userEvent.setup();

  button('Previous show').focus();
  await user.tab();

  expect(document.activeElement).toBe(button('Next show'));
});

it('has nothing to turn with for a single show', () => {
  draw({ shows: [SHOWS[0]!] });

  expect(screen.queryByRole('button', { name: 'Next show' })).toBeNull();
});

it('has the poster where there is no wide picture or it fails, and tries the picture of the next show', () => {
  const { again } = draw();
  expect(images()).toEqual(['wide.webp']);

  fireEvent.error(document.querySelector('img')!);
  expect(images()).toEqual(['poster.webp']);
  fireEvent.error(document.querySelector('img')!);
  expect(images()).toEqual([]);

  again({ banner: picture('other') });
  expect(images()).toEqual(['other.webp']);
  again({ banner: undefined, poster: picture('its poster') });
  expect(images()).toEqual(['its poster.webp']);
});
