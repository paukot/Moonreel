// SPDX-License-Identifier: GPL-3.0-or-later
import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Info } from 'lucide-react';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../test/axe';
import { PosterCard, PosterCardSkeleton } from './PosterCard';

const TITLE = 'The Lighthouse at Low Tide';
const card = () => screen.getByRole('button', { name: TITLE });

it.each(['default', 'large'] as const)('is one button, named by the title: %s', async (size) => {
  const onClick = vi.fn();
  const user = userEvent.setup();
  render(<PosterCard size={size} title={TITLE} facts="Ep 7" image="/art.svg" onClick={onClick} />);

  await user.tab();
  await user.keyboard('{Enter}');

  expect(document.activeElement).toBe(card());
  expect(onClick).toHaveBeenCalledOnce();
  expect(screen.getByRole('img', { hidden: true }).getAttribute('alt')).toBe(TITLE);
  await expectAccessible();
});

it('describes the badge and the facts, and shows the progress', async () => {
  render(<PosterCard title={TITLE} facts="Ep 7" progress={0.5} badge={{ icon: <Info />, label: 'Airing' }} />);

  const described = (card().getAttribute('aria-describedby') ?? '')
    .split(' ')
    .map((id) => document.getElementById(id)?.textContent);
  expect(described).toEqual(['Airing', 'Ep 7']);
  expect(document.querySelector('[role="progressbar"]')?.getAttribute('aria-valuenow')).toBe('50');
  await expectAccessible();
});

it('shows the title where the art is missing or fails', async () => {
  const { rerender } = render(<PosterCard title={TITLE} />);
  expect(screen.getAllByText(TITLE)).toHaveLength(2);

  rerender(<PosterCard title={TITLE} image="/gone.jpg" />);
  fireEvent.error(screen.getByRole('img', { hidden: true }));

  expect(screen.queryByRole('img', { hidden: true })).toBeNull();
  expect(screen.getAllByText(TITLE)).toHaveLength(2);
  await expectAccessible();
});

it('has a skeleton of its own shape while loading', async () => {
  const { container } = render(<PosterCardSkeleton />);

  expect(container.textContent).toBe('');
  expect(container.querySelectorAll('[aria-hidden="true"]')).toHaveLength(3);
  await expectAccessible();
});

it('marks the title’s language, and not the interface text around it', () => {
  render(<PosterCard title={TITLE} lang="ja" facts="Ep 7" badge={{ icon: <Info />, label: 'Airing' }} />);

  expect(card().getAttribute('lang')).toBe('ja');
  for (const text of ['Ep 7', 'Airing'])
    expect(screen.getByText(text).closest('[lang]')?.getAttribute('lang')).toBe('en');
});

it('makes a mark that does something a button of its own, after the card', async () => {
  const open = vi.fn();
  const check = vi.fn();
  const user = userEvent.setup();
  render(
    <PosterCard
      title={TITLE}
      onClick={open}
      badge={{ icon: <Info />, label: 'Check match', action: { name: `Check match: ${TITLE}`, onClick: check } }}
    />,
  );

  await user.tab();
  expect(document.activeElement).toBe(card());
  await user.tab();
  await user.keyboard('{Enter}');

  expect(check).toHaveBeenCalledOnce();
  expect(open).not.toHaveBeenCalled();
  // The card still says what the mark says.
  expect(document.getElementById(card().getAttribute('aria-describedby')!)?.textContent).toBe('Check match');
  await expectAccessible();
});
