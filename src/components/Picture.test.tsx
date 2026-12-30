// SPDX-License-Identifier: GPL-3.0-or-later
import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { Picture } from './Picture';

const LANTERN = { src: 'lantern/480', srcSet: 'lantern/160 160w, lantern/480 480w' };
const img = () => screen.getByRole('img');

afterEach(() => {
  document.documentElement.style.fontSize = '';
  vi.restoreAllMocks();
});

it('says how wide it stands at each width of the window, the widest first', () => {
  render(<Picture image={LANTERN} width={{ base: 37, xl: 44, wide: 58 }} alt="Lantern" />);

  expect(img().getAttribute('srcset')).toBe(LANTERN.srcSet);
  expect(img().getAttribute('sizes')).toBe('(min-width: 2000px) 14.5rem, (min-width: 80rem) 11rem, 9.25rem');
});

it('grows with the text, as its box does', () => {
  document.documentElement.style.fontSize = '150%';

  render(<Picture image={LANTERN} width={{ base: 40 }} alt="Lantern" />);

  expect(img().getAttribute('sizes')).toBe('15rem');
});

it('fades in once it is there, and so does the next one', () => {
  const { rerender } = render(<Picture image={LANTERN} width="window" alt="Lantern" />);
  expect(img().classList).toContain('opacity-0');

  fireEvent.load(img());
  expect(img().classList).not.toContain('opacity-0');

  rerender(<Picture image={{ src: 'harbour' }} width="window" alt="Harbour" />);
  expect(img().classList).toContain('opacity-0');
});

it('does not fade in again when it is still in memory', () => {
  vi.spyOn(HTMLImageElement.prototype, 'complete', 'get').mockReturnValue(true);
  vi.spyOn(HTMLImageElement.prototype, 'naturalWidth', 'get').mockReturnValue(160);

  render(<Picture image={LANTERN} width="window" alt="Lantern" />);

  expect(img().classList).not.toContain('opacity-0');
});

it('asks early only for the picture that comes first', () => {
  const { rerender } = render(<Picture image={LANTERN} width="window" alt="Lantern" first />);
  expect(img().getAttribute('fetchpriority')).toBe('high');

  rerender(<Picture image={LANTERN} width="window" alt="Lantern" lazy />);
  expect(img().getAttribute('fetchpriority')).toBeNull();
  expect(img().getAttribute('loading')).toBe('lazy');
});
