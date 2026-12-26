// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { Button } from './Button';

const button = () => screen.getByRole<HTMLButtonElement>('button', { name: 'Play' });

it.each(['primary', 'secondary', 'ghost', 'danger'] as const)('is pressed by keyboard: %s', async (variant) => {
  const onClick = vi.fn();
  const user = userEvent.setup();
  render(
    <Button variant={variant} size="lg" onClick={onClick}>
      Play
    </Button>,
  );

  await user.tab();
  await user.keyboard('{Enter} ');

  expect(onClick).toHaveBeenCalledTimes(2);
  await expectAccessible();
});

it('cannot be reached or pressed while disabled', async () => {
  const onClick = vi.fn();
  const user = userEvent.setup({ pointerEventsCheck: 0 });
  render(
    <Button disabled onClick={onClick}>
      Play
    </Button>,
  );

  await user.tab();
  await user.click(button());

  expect(document.activeElement).toBe(document.body);
  expect(onClick).not.toHaveBeenCalled();
  await expectAccessible();
});

it('keeps its name and the focus while loading, and cannot be pressed', async () => {
  const onClick = vi.fn();
  const user = userEvent.setup();
  const { rerender } = render(<Button onClick={onClick}>Play</Button>);
  await user.tab();

  rerender(
    <Button loading onClick={onClick}>
      Play
    </Button>,
  );
  await user.keyboard('{Enter}');

  expect(document.activeElement).toBe(button());
  expect(button().getAttribute('aria-busy')).toBe('true');
  expect(button().getAttribute('aria-disabled')).toBe('true');
  expect(onClick).not.toHaveBeenCalled();
  await expectAccessible();
});
