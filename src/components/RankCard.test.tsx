// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../test/axe';
import { CardPlace } from './cardRoom';
import { RankCard } from './RankCard';

const TITLE = 'The Lighthouse at Low Tide';

it('says its place before the title, once, and is one button', async () => {
  const onClick = vi.fn();
  const user = userEvent.setup();
  render(<RankCard title={TITLE} rank={10} onClick={onClick} />);

  const card = screen.getByRole('button', { name: `Number 10 ${TITLE}` });
  await user.tab();
  expect(document.activeElement).toBe(card);
  await user.keyboard('{Enter}');
  expect(onClick).toHaveBeenCalledOnce();

  const numeral = screen.getByText('10');
  expect(numeral.getAttribute('aria-hidden')).toBe('true');
  // It is a part of the card for the pointer.
  await user.click(numeral);
  expect(onClick).toHaveBeenCalledTimes(2);
  await expectAccessible();
});

it('is a stop for the Tab key only where its place says so', () => {
  render(
    <CardPlace value={{ width: 260, tabIndex: -1 }}>
      <RankCard title={TITLE} rank={1} />
    </CardPlace>,
  );
  expect(screen.getByRole('button').tabIndex).toBe(-1);
});
