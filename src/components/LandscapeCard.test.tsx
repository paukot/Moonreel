// SPDX-License-Identifier: GPL-3.0-or-later
import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../test/axe';
import { LandscapeCard, LandscapeCardSkeleton } from './LandscapeCard';

const TITLE = 'The Lighthouse at Low Tide';
const card = () => screen.getByRole('button', { name: TITLE });
const image = () => document.querySelector('img');

it('is one button, named by the show and described by the episode and what is left of it', async () => {
  const onClick = vi.fn();
  const user = userEvent.setup();
  render(
    <LandscapeCard
      title={TITLE}
      number="7"
      episode="Episode 7"
      left="12 min left"
      image={{ src: '/frame.webp' }}
      progress={0.5}
      onClick={onClick}
    />,
  );

  await user.tab();
  await user.keyboard('{Enter}');

  expect(document.activeElement).toBe(card());
  expect(onClick).toHaveBeenCalledOnce();
  const described = card().getAttribute('aria-describedby')!.split(' ');
  expect(described.map((id) => document.getElementById(id)?.textContent)).toEqual(['Episode 7', '12 min left']);
  expect(document.querySelector('[role="progressbar"]')?.getAttribute('aria-valuenow')).toBe('50');
  await expectAccessible();
});

it('has the number of the episode where there is no frame, or it fails', async () => {
  const { rerender } = render(<LandscapeCard title={TITLE} number="7.5" episode="Episode 7.5" />);
  expect(screen.getByText('7.5')).toBeTruthy();

  rerender(<LandscapeCard title={TITLE} number="7.5" episode="Episode 7.5" image={{ src: '/gone.webp' }} />);
  expect(screen.queryByText('7.5')).toBeNull();
  fireEvent.error(image()!);

  expect(image()).toBeNull();
  expect(screen.getByText('7.5')).toBeTruthy();
  await expectAccessible();
});

it('marks the title’s language, and not the words of the interface', () => {
  render(<LandscapeCard title={TITLE} lang="ja" number="7" episode="Episode 7" left="12 min left" />);

  expect(card().getAttribute('lang')).toBe('ja');
  for (const text of ['Episode 7', '12 min left'])
    expect(screen.getByText(text).closest('[lang]')?.getAttribute('lang')).toBe('en');
});

it('has a skeleton of its own shape while loading', async () => {
  const { container } = render(<LandscapeCardSkeleton />);

  expect(container.textContent).toBe('');
  expect(container.querySelectorAll('[aria-hidden="true"]')).toHaveLength(3);
  await expectAccessible();
});
