// SPDX-License-Identifier: GPL-3.0-or-later
// The primitives that only show something.
import { render, screen, waitFor } from '@testing-library/react';
import { Info } from 'lucide-react';
import { afterEach, expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { Avatar } from './Avatar';
import { Badge } from './Badge';
import { Button } from './Button';
import { EmptyState } from './EmptyState';
import { ProgressBar } from './ProgressBar';
import { Skeleton } from './Skeleton';
import { Spinner } from './Spinner';
import { StatBar } from './StatBar';

afterEach(() => vi.unstubAllGlobals());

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

it.each([
  ['ada', 'A'],
  [' e\u0301mile', 'E\u0301'],
  ['灯台守', '灯'],
])('shows the first letter of a name while there is no picture: %s', async (name, letter) => {
  const { container } = render(<Avatar name={name} />);

  expect(container.textContent).toBe(letter);
  expect(container.firstElementChild?.getAttribute('aria-hidden')).toBe('true');
  await expectAccessible();
});

it.each([undefined, ' '])('shows a figure where there is no name', (name) => {
  const { container } = render(<Avatar name={name} />);

  expect(container.textContent).toBe('');
  expect(container.querySelector('svg')).not.toBeNull();
});

it('shows the picture once it has loaded', async () => {
  // jsdom loads no pictures.
  vi.stubGlobal(
    'Image',
    class {
      onload?: () => void;
      set src(_: string) {
        queueMicrotask(() => this.onload?.());
      }
    },
  );
  const { container } = render(<Avatar name="Ada" image="ada.png" />);

  await waitFor(() => expect(container.querySelector('img')?.getAttribute('src')).toBe('ada.png'));
  expect(container.textContent).toBe('');
});

it('reads out an amount with its unit, and why it is set apart', async () => {
  render(
    <>
      <StatBar label="Action" value={12} max={48} text="12 shows" />
      <StatBar label="80" value={48} max={48} text="48 shows" mark="Your score" />
    </>,
  );

  const plain = screen.getByRole('meter', { name: 'Action' });
  expect(plain.getAttribute('aria-valuetext')).toBe('12 shows');
  expect(plain.getAttribute('aria-valuemax')).toBe('48');
  expect(screen.getByRole('meter', { name: '80' }).getAttribute('aria-valuetext')).toBe('48 shows, Your score');
  expect(screen.getByText('Your score')).toBeDefined();
  await expectAccessible();
});

it('is an empty bar where there is nothing to compare with', () => {
  render(<StatBar label="Action" value={0} max={0} text="None" />);

  expect(screen.getByRole('meter').getAttribute('aria-valuemax')).toBe('1');
});
