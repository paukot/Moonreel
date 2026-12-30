// SPDX-License-Identifier: GPL-3.0-or-later
import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../test/axe';
import { WideCard } from './WideCard';

const TITLE = 'The Lighthouse at Low Tide';
const card = () => screen.getByRole('button', { name: TITLE });

it('is one button, named by the title and described by the facts', async () => {
  const onClick = vi.fn();
  const user = userEvent.setup();
  render(<WideCard title={TITLE} facts="Episode 7" image={{ src: '/art.svg' }} progress={0.5} onClick={onClick} />);

  await user.tab();
  await user.keyboard('{Enter}');

  expect(document.activeElement).toBe(card());
  expect(onClick).toHaveBeenCalledOnce();
  expect(document.getElementById(card().getAttribute('aria-describedby') ?? '')?.textContent).toBe('Episode 7');
  expect(document.querySelector('[role="progressbar"]')?.getAttribute('aria-valuenow')).toBe('50');
  await expectAccessible();
});

it('leaves out a poster that fails, and tries a new one', () => {
  const { container, rerender } = render(
    <WideCard title={TITLE} facts="Episode 7" image={{ src: '/gone.jpg' }} onClick={vi.fn()} />,
  );
  fireEvent.error(container.querySelector('img')!);
  expect(container.querySelector('img')).toBeNull();

  rerender(<WideCard title={TITLE} facts="Episode 7" image={{ src: '/art.svg' }} onClick={vi.fn()} />);
  expect(container.querySelector('img')?.getAttribute('src')).toBe('/art.svg');
});

it('marks the title’s language, and not the interface text below it', () => {
  render(<WideCard title={TITLE} lang="ja" facts="Episode 7" onClick={vi.fn()} />);

  expect(card().getAttribute('lang')).toBe('ja');
  expect(screen.getByText('Episode 7').getAttribute('lang')).toBe('en');
});
