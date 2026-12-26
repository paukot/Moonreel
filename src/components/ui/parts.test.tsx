// SPDX-License-Identifier: GPL-3.0-or-later
// The primitives that only show something.
import { render, screen } from '@testing-library/react';
import { Info } from 'lucide-react';
import { expect, it } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { Badge } from './Badge';
import { Button } from './Button';
import { EmptyState } from './EmptyState';
import { ProgressBar } from './ProgressBar';
import { Skeleton } from './Skeleton';
import { Spinner } from './Spinner';

it('reads out progress as a percentage, under its name', async () => {
  render(<ProgressBar value={0.42} label="Watch progress" />);

  expect(screen.getByRole('progressbar', { name: 'Watch progress' }).getAttribute('aria-valuenow')).toBe('42');
  await expectAccessible();
});

it('keeps skeletons, spinners and marks away from a screen reader', async () => {
  const { container } = render(
    <>
      <Skeleton className="h-4 w-8" />
      <Spinner />
    </>,
  );

  expect([...container.children].map((node) => node.getAttribute('aria-hidden'))).toEqual(['true', 'true']);
  await expectAccessible();
});

it('says a status in words beside its icon', async () => {
  const { container } = render(<Badge icon={<Info />}>Airing</Badge>);

  expect(container.textContent).toBe('Airing');
  expect(container.querySelector('svg')?.getAttribute('aria-hidden')).toBe('true');
  await expectAccessible();
});

it.each(['sm', 'lg'] as const)('gives one sentence and one action when empty: %s', async (size) => {
  render(<EmptyState size={size} message="Shows you save appear here." action={<Button>Search</Button>} />);

  expect(screen.getByText('Shows you save appear here.')).toBeDefined();
  expect(screen.getAllByRole('button')).toHaveLength(1);
  await expectAccessible();
});
